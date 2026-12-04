# small_range

A half-open range packed into one integer, with a configurable split between
the start and length fields and a zero-cost `Option`.

```rust
use small_range::SmallRange;
use core::mem::size_of;

// 24 bits of start, 8 bits of length, in 4 bytes.
type HopRange = SmallRange<u32, 8>;

let r = HopRange::new(10, 20);
assert_eq!(r.start(), 10);
assert_eq!(r.end(), 20);
assert_eq!(r.len(), 10);

// The Option costs nothing.
assert_eq!(size_of::<Option<HopRange>>(), 4);

// It indexes slices directly.
let data = [0u8; 32];
assert_eq!(data[r].len(), 10);
```

## Why

`Range<usize>` is 16 bytes and `Option<Range<usize>>` is 24. Code that
stores many ranges usually stores them in `usize` because that is what
slicing wants, even when the values are small. `core::ops::Range` is also not
`Copy`. Since Rust 1.96 `core::range::Range` is, but it is the same size: 16
bytes, and 24 in an `Option`.

`SmallRange<S, LEN_BITS>` stores `start` and `len` in one word of type `S`.
The low `LEN_BITS` bits hold `len + 1`, so the word is never zero and
`Option<SmallRange<..>>` is the same size as the range itself. The API side
stays `usize`, so nothing needs casting to index a slice.

The split is yours to choose. Ranges that index a large table but are
themselves short, such as source spans or adjacency lists, can spend most of
the word on `start`:

| type | bytes | max start | max len |
|------|-------|-----------|---------|
| `SmallRange<u16, 8>`  | 2 | 255 | 254 |
| `SmallRange<u32, 8>`  | 4 | 16,777,215 | 254 |
| `SmallRange<u32, 10>` | 4 | 4,194,303 | 1,022 |
| `SmallRange<u32, 16>` | 4 | 65,535 | 65,534 |
| `SmallRange<u64, 16>` | 8 | 2<sup>48</sup> − 1 | 65,534 |
| `SmallRange<u64, 24>` | 8 | 2<sup>40</sup> − 1 | 2<sup>24</sup> − 2 |
| `SmallRange<u64, 32>` | 8 | 2<sup>32</sup> − 1 | 2<sup>32</sup> − 2 |

**The largest length is 2<sup>`LEN_BITS`</sup> − 2, not
2<sup>`LEN_BITS`</sup> − 1**: one value of the length field is the niche that
makes `Option` free. `SmallRange<u32, 8>` holds lengths up to 254, so lengths
that come from a `u8` need `LEN_BITS = 9`, and lengths that come from a `u16`
need 17.

`LEN_BITS` must be at least 1 and less than the storage width; anything else
fails to build. `MAX_START`, `MAX_LEN`, `START_BITS` and `LEN_BITS` are
associated constants.

```rust
use small_range::SmallRange;

assert_eq!(SmallRange::<u32, 8>::MAX_START, 16_777_215);
assert_eq!(SmallRange::<u32, 8>::MAX_LEN, 254);
assert_eq!(SmallRange::<u64, 32>::MAX_START, u32::MAX as usize);
```

## Construction

`new` panics when the range does not fit, in release builds too. `try_new`
returns `None` instead; its checks are combined without branching. Both check
`start <= end`, `start <= MAX_START` and `end - start <= MAX_LEN`.

```rust
use small_range::SmallRange;
type R = SmallRange<u32, 8>;

assert_eq!(R::try_new(3, 7), Some(R::new(3, 7)));
assert_eq!(R::try_new(7, 3), None);          // start > end
assert_eq!(R::try_new(0, 255), None);        // length 255 > MAX_LEN
assert_eq!(R::from_start_len(3, 4), R::new(3, 7));
assert_eq!(R::try_from(3..7), Ok(R::new(3, 7)));
assert!(R::try_from(0..1000).is_err());

// `EMPTY` is `0..0`, the same as `default()`.
assert_eq!(R::EMPTY, R::new(0, 0));

// Open a range at a position and close it once the end is known.
let open = R::new(5, 5);
assert_eq!(open.with_end(9), R::new(5, 9));
```

The panic message names the type and the limits:

```text
SmallRange<u32, 8>: range 0..300 does not fit: max start is 16777215, max length is 254
```

Every constructor and accessor is a `const fn`, so ranges can be built and
read in `const` and `static` items:

```rust
use small_range::SmallRange;
type R = SmallRange<u32, 8>;

const HEADER: R = R::new(0, 16);
static BODY: R = R::from_start_len(16, 200);
const TOTAL: usize = HEADER.len() + BODY.len();
const TOO_LONG: Option<R> = R::try_new(0, 300);

assert_eq!(TOTAL, 216);
assert_eq!(TOO_LONG, None);
```

A constant built with `new` that does not fit is a compile error, with the
same message:

```rust,compile_fail
use small_range::SmallRange;
const TOO_LONG: SmallRange<u32, 8> = SmallRange::new(0, 300);
```

`unsafe fn new_unchecked` skips the checks for callers that have already
proven the bounds.

## Using a range

```rust
use small_range::SmallRange;
type R = SmallRange<u64, 32>;

let r = R::new(5, 8);

// Accessors.
assert_eq!((r.start(), r.end(), r.len(), r.is_empty()), (5, 8, 3, false));
assert!(r.contains(6));
assert!(r.overlaps(R::new(7, 20)));

// Iteration yields usize.
let items: Vec<usize> = r.iter().collect();
assert_eq!(items, vec![5, 6, 7]);
for i in &r {
    assert!(r.contains(i));
}

// Indexing works on slices, arrays and str, and with the default `alloc`
// feature on Vec and String.
let v = [0, 1, 2, 3, 4, 5, 6, 7, 8, 9];
assert_eq!(&v[r], &[5, 6, 7]);
assert_eq!(&"abcdefghij"[r], "fgh");

// Conversions to and from std, and comparison both ways.
let std: core::ops::Range<usize> = r.into();
assert_eq!(std, 5..8);
assert_eq!(r.to_range(), 5..8);
assert!(r == (5..8) && (5..8) == r);

// Debug prints like a std range, format flags included.
assert_eq!(format!("{r:?}"), "5..8");
assert_eq!(format!("{r:#x?}"), "0x5..0x8");

// Ord sorts by start, then by length.
let mut v = [R::new(3, 9), R::new(1, 2), R::new(3, 4)];
v.sort();
assert_eq!(v, [R::new(1, 2), R::new(3, 4), R::new(3, 9)]);
```

`Option<SmallRange<..>>` gives three distinguishable states in one word:
`None`, an empty `Some`, and a populated `Some`. Memo tables use this to tell
"not computed" from "computed, nothing there".

## Encoding

The packed word is public API, reachable through `to_bits` and `from_bits`:

```text
SmallRange<u32, 8>
+--------------------------+----------+
|          start           |  len + 1 |   NonZero<u32>
|         24 bits          |  8 bits  |
+--------------------------+----------+
```

```rust
use small_range::SmallRange;
type R = SmallRange<u32, 8>;

assert_eq!(R::new(2, 5).to_bits(), (2 << 8) | 4);
assert_eq!(R::from_bits((2 << 8) | 4), Some(R::new(2, 5)));
assert_eq!(R::from_bits(0), None);        // the niche
assert_eq!(R::from_bits(2 << 8), None);   // zero length field
```

Because only the length field is biased, `start` decodes with a single shift,
and for byte-aligned splits the compiler reads it with a narrow load.

## Limitations

- **No `RangeBounds`.** The trait returns references to stored bounds, and
  this type stores none. Use `to_range()` or `.into()` where a `RangeBounds`
  is required, such as `Vec::drain` or `BTreeMap::range`.
- **Capacity is real.** A `SmallRange<u32, 8>` cannot hold a length of 255.
  `new` panics and `try_new` returns `None`; pick the split from your data.
- **`usize` storage is platform-sized.** `SmallRange<usize, N>` has 32-bit
  halves on 32-bit targets. Prefer `u32` or `u64` for a portable layout.
- **Other containers need `to_range()`.** `Index` is implemented for slices,
  arrays, `str`, `Vec` and `String`. A container with its own `Index` impl,
  such as `SmallVec`, needs `v[r.to_range()]`.
- **No `slice.get(r)`.** `get` takes a `SliceIndex`, which std seals against
  outside impls. Use `slice.get(r.to_range())`.
- **An invalid split fails at build time, not at `cargo check`.** The check
  runs when the type is instantiated, which `cargo check` does not do.
- **The byte order of the word is the platform's.** Serialize through the
  `serde` feature, which writes the same as `Range<usize>`, rather than
  through the raw bits.

## Features

- `alloc` (default): `Index` impls for `Vec<T>` and `String`. Slices, arrays
  and `str` work without it.
- `serde`: serializes exactly like `Range<usize>`, so the wire format is the
  same in every serde format (`{"start":3,"end":7}` in JSON), and a
  `Range<usize>` written earlier reads back as a `SmallRange`. Deserializing
  applies the same checks as `try_new`. Depends on `serde` without
  `serde_derive`.
- `new_range`: `From<SmallRange<..>>` for `core::range::Range<usize>` and
  `TryFrom<core::range::Range<usize>>`. Needs Rust 1.96.

The crate is `no_std` and has no required dependencies. Minimum supported
Rust version is 1.85, or 1.96 with `new_range`.

## When not to use it

If ranges are not stored in bulk, the size does not matter and
`Range<usize>` needs no capacity planning. If 8 bytes per range is fine and
`Option` does not need to be free, `Range<u32>` is simpler: no split to
choose and no lengths to bound, at the cost of casting to `usize` to index
and 12 bytes for `Option<Range<u32>>`. `SmallRange<u64, 32>` holds the same
values in 8 bytes with or without the `Option`.

## Migrating from 1.x

- `SmallRange<T>` is now `SmallRange<S, LEN_BITS>`. The 1.x layouts are
  `SmallRange<u16, 8>`, `SmallRange<u32, 16>`, `SmallRange<u64, 32>` and
  `SmallRange<usize, 32>` on 64-bit targets.
- All bounds are `usize` on the API side, whatever the storage type.
- `new` now checks its arguments in release builds. In 1.x an invalid range
  could produce a zero word and undefined behavior; 1.x should not be used.
- `start` is no longer biased, so `MAX_START` grew by one and the packed word
  of a given range changed. Nothing that persisted raw bits is compatible.
- `contains` and `overlaps` take their arguments by value.
- `Debug` prints `10..20` instead of a struct.
- Constructors and accessors are `const fn`.
- `Ord`, `From<SmallRange> for Range<usize>`, `TryFrom<Range<usize>>`,
  comparison with `Range<usize>`, `from_start_len`, `with_end`, `iter`,
  `EMPTY`, `to_bits`, `from_bits`, slice indexing and the `serde` feature are
  new.

## Benchmarks

See [BENCHMARKS.md](BENCHMARKS.md) for bulk scans and for the usual
patterns: slicing, iterating, walking an adjacency list, memo lookups, random
access and sorting, each against `Range<usize>`, `Range<u32>` and a
hand-rolled `{u32, NonZeroU32}` struct. The short version: a graph walk over
2M nodes runs 1.7x faster with 8-byte nodes than with 32-byte ones,
three-state memo lookups gain 2x to 3x, sorting by the derived `Ord` is 1.8x
faster than a key extraction, and slicing or iterating through the range costs
the same as through `Range`. The benches draw their results as terminal
charts with `malevich`, and
`cargo bench -p small_range_benches --bench charts -- --write` regenerates the charts and tables in BENCHMARKS.md from the recorded runs.

## License

MIT

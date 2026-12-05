# Changelog

## 2.0.0

Breaking redesign around a configurable start/length split.

### Added
- `SmallRange<S, const LEN_BITS: u32>`: the low `LEN_BITS` bits hold
  `len + 1`, the rest hold `start`. Invalid splits fail to build.
- `MAX_START`, `MAX_LEN`, `START_BITS` and `LEN_BITS` associated constants,
  and `EMPTY` for `0..0`.
- Every constructor and accessor is a `const fn`, so ranges can be built in
  `const` and `static` items; one that does not fit is a compile error.
- `from_start_len`, `try_from_start_len`, `unsafe new_unchecked`.
- `with_end`, which keeps the start and sets a new end, and `iter`.
- `PartialEq<Range<usize>>` in both directions, so `r == (3..7)` and
  `(3..7) == r` work. A right-hand side whose type is inferred, such as
  `r == x.into()`, now needs a type annotation.
- `to_bits` and `from_bits`; the encoding is now documented public API.
- `Ord` and `PartialOrd`, ordering by start and then by length.
- `Index` and `IndexMut` on `[T]` and `str`, and behind the default `alloc`
  feature on `Vec<T>` and `String`, so `&v[range]` works everywhere.
- `From<SmallRange<..>> for Range<usize>` and
  `TryFrom<Range<usize>> for SmallRange<..>` with a `#[non_exhaustive]`
  `OutOfRange` error.
- Optional `serde` feature. It serializes through `Range<usize>`, so the wire
  format is exactly that of the std range in every format, and validates on
  deserialize. It does not depend on `serde_derive`.
- Optional `new_range` feature: `From` and `TryFrom` with
  `core::range::Range<usize>`. Needs Rust 1.96.
- `#[must_use]` on constructors and accessors.

### Changed
- All bounds are `usize` on the API side regardless of storage type.
- `new` validates in release builds and panics with a message naming the
  type and its limits, such as `SmallRange<u32, 8>: range 0..300 does not
  fit: max start is 16777215, max length is 254`. The message is the same in
  const evaluation.
- `try_new` and `try_from_start_len` combine their checks without
  branching. `from_start_len` checks the start and length fields directly.
- Only the length field is biased. `start` decodes with a single shift and
  `MAX_START` is one larger than in 1.x. Raw words are not compatible with
  1.x.
- `len` is computed as `(word - 1) & mask`, which lets loops over
  `Option<SmallRange<..>>` auto-vectorize; the 1.x `start` and `len` loops
  often did not.
- `contains` and `overlaps` take arguments by value.
- `Debug` prints `10..20` and formats through the std range, so flags such
  as `{:#x?}` and `{:5?}` apply to each bound.
- Dropped the `num-traits` dependency and the `usize: AsPrimitive<T>` bound.
- Minimum supported Rust version is 1.85, or 1.96 with `new_range`.

### Fixed
- **Soundness.** In 1.0.0, `new` only checked its arguments with
  `debug_assert!`. In release builds `start > end` could wrap to a zero word
  and reach `NonZero::new_unchecked`, which is undefined behavior. Miri
  confirms it with `SmallRange::<u16>::new(255, 254)`. 1.0.0 should be
  yanked.

### Internal
- The benchmarks moved to a `small_range_benches` workspace package, so the
  library's dev-dependencies are only `proptest` and `serde_json`. The tests
  now run on the 1.85 MSRV and under Miri on 32-bit (i686) and big-endian
  (s390x) targets.

## 1.0.0

Initial release: `SmallRange<T>` with a fixed half-and-half split.

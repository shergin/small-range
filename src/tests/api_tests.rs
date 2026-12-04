//! Constants, `const fn` use, `iter`, `with_end`, comparison with
//! `Range<usize>`, `Debug` flags and exact panic messages.

extern crate alloc;
extern crate std;

use alloc::format;
use alloc::vec::Vec;
use core::ops::Range;

use super::panic_message;
use crate::SmallRange;

type Hop = SmallRange<u32, 8>;
type R64 = SmallRange<u64, 32>;

// =============================================================================
// const
// =============================================================================

const A: Hop = Hop::new(3, 7);
static B: Hop = Hop::from_start_len(3, 4);
const C: Option<Hop> = Hop::try_new(3, 7);
const D: Option<Hop> = Hop::try_from_start_len(3, 4);
const E: Option<Hop> = Hop::from_bits((3 << 8) | 5);
const EMPTY: Hop = Hop::EMPTY;
const TOO_LONG: Option<Hop> = Hop::try_new(0, 255);
const BAD_BITS: Option<Hop> = Hop::from_bits(3 << 8);
// SAFETY: 1..2 is within capacity.
const UNCHECKED: Hop = unsafe { Hop::new_unchecked(1, 2) };

const START: usize = A.start();
const END: usize = A.end();
const LEN: usize = A.len();
const IS_EMPTY: bool = A.is_empty();
const RANGE: Range<usize> = A.to_range();
const ITER: Range<usize> = A.iter();
const CONTAINS: bool = A.contains(5);
const OVERLAPS: bool = A.overlaps(Hop::new(6, 9));
const BITS: u32 = A.to_bits();
const WIDER: Hop = A.with_end(20);
const TABLE: [Option<Hop>; 3] = [None, Some(Hop::EMPTY), Some(Hop::new(1, 4))];
static TABLE_LEN: usize = {
    let mut total = 0;
    let mut i = 0;
    while i < TABLE.len() {
        if let Some(r) = TABLE[i] {
            total += r.len();
        }
        i += 1;
    }
    total
};

#[test]
fn constants_built_in_const_context() {
    assert_eq!(A, Hop::new(3, 7));
    assert_eq!(B, A);
    assert_eq!(C, Some(A));
    assert_eq!(D, Some(A));
    assert_eq!(E, Some(A));
    assert_eq!(EMPTY, Hop::default());
    assert_eq!(EMPTY.to_range(), 0..0);
    assert_eq!(TOO_LONG, None);
    assert_eq!(BAD_BITS, None);
    assert_eq!(UNCHECKED, Hop::new(1, 2));
    assert_eq!((START, END, LEN, IS_EMPTY), (3, 7, 4, false));
    assert_eq!(RANGE, 3..7);
    assert_eq!(ITER, 3..7);
    assert_eq!((CONTAINS, OVERLAPS), (true, true));
    assert_eq!(BITS, (3 << 8) | 5);
    assert_eq!(WIDER, Hop::new(3, 20));
    assert_eq!(TABLE_LEN, 3);
}

#[test]
fn const_assertions_on_capacity() {
    const _: () = assert!(Hop::MAX_LEN == 254);
    const _: () = assert!(Hop::try_new(0, 254).is_some());
    const _: () = assert!(Hop::try_new(0, 255).is_none());
    const _: () = assert!(SmallRange::<u16, 8>::EMPTY.to_bits() == 1);
}

#[test]
fn len_bits_constant() {
    assert_eq!(Hop::LEN_BITS, 8);
    assert_eq!(R64::LEN_BITS, 32);
    assert_eq!(SmallRange::<u16, 3>::LEN_BITS, 3);
    assert_eq!(Hop::START_BITS + Hop::LEN_BITS, u32::BITS);
    assert_eq!(R64::START_BITS + R64::LEN_BITS, u64::BITS);
}

#[test]
fn empty_constant() {
    assert_eq!(Hop::EMPTY, Hop::new(0, 0));
    assert_eq!(Hop::EMPTY.to_bits(), 1);
    assert_eq!(R64::EMPTY.to_bits(), 1);
    assert_eq!(SmallRange::<usize, 8>::EMPTY.to_bits(), 1);
    assert!(Hop::EMPTY.is_empty());
}

// =============================================================================
// iter, with_end
// =============================================================================

#[test]
fn iter_yields_the_indices() {
    let r = Hop::new(5, 8);
    assert_eq!(r.iter().collect::<Vec<_>>(), [5, 6, 7]);
    assert_eq!(r.iter(), r.to_range());
    assert_eq!(r.iter().len(), r.len());
    assert_eq!(r.iter().rev().collect::<Vec<_>>(), [7, 6, 5]);
    assert_eq!(Hop::new(4, 4).iter().next(), None);
    // `r` is `Copy`, so it is still usable.
    assert_eq!(r.iter().sum::<usize>(), 18);
}

#[test]
fn with_end_keeps_the_start() {
    let open = Hop::new(4, 4);
    assert_eq!(open.with_end(9), Hop::new(4, 9));
    assert_eq!(open.with_end(4), open);
    assert_eq!(Hop::new(4, 9).with_end(5), Hop::new(4, 5));
    assert_eq!(open.with_end(4 + Hop::MAX_LEN).len(), Hop::MAX_LEN);
}

#[test]
fn with_end_panics_like_new() {
    assert_eq!(
        panic_message(|| Hop::new(4, 9).with_end(3)),
        "SmallRange<u32, 8>: invalid range 4..3: start exceeds end"
    );
    assert_eq!(
        panic_message(|| Hop::new(4, 4).with_end(300)),
        "SmallRange<u32, 8>: range 4..300 does not fit: max start is 16777215, max length is 254"
    );
}

// =============================================================================
// Comparison with Range<usize>
// =============================================================================

#[test]
#[allow(clippy::reversed_empty_ranges)]
fn compares_with_std_range_both_ways() {
    let r = Hop::new(3, 7);
    assert!(r == (3..7));
    assert!((3..7) == r);
    assert!(r != (3..8));
    assert!((2..7) != r);
    assert_eq!(r, 3..7);
    assert_eq!(3..7, r);
    // Empty ranges compare by their bounds, as std ranges do.
    assert!(Hop::new(5, 5) == (5..5));
    assert!(Hop::new(5, 5) != (6..6));
    assert!(Hop::new(5, 5) != (5..4));
    let big = R64::new(u32::MAX as usize, u32::MAX as usize);
    assert!(big == (u32::MAX as usize..u32::MAX as usize));
}

// =============================================================================
// Debug
// =============================================================================

macro_rules! assert_debug_like_std {
    ($r:expr, $($fmt:literal),*) => {{
        let r = $r;
        let std = r.to_range();
        $(
            assert_eq!(format!($fmt, r), format!($fmt, std), "format {}", $fmt);
            assert_eq!(format!($fmt, Some(r)), format!($fmt, Some(std.clone())), "format {} of Some", $fmt);
        )*
    }};
}

#[test]
fn debug_flags_match_std_range() {
    for r in [
        Hop::new(10, 20),
        Hop::EMPTY,
        Hop::new(Hop::MAX_START, Hop::MAX_START),
    ] {
        assert_debug_like_std!(
            r, "{:?}", "{:#?}", "{:x?}", "{:#x?}", "{:X?}", "{:5?}", "{:05?}", "{:<5?}", "{:>8?}"
        );
    }
    assert_eq!(format!("{:x?}", Hop::new(10, 20)), "a..14");
    assert_eq!(format!("{:#x?}", Hop::new(10, 20)), "0xa..0x14");
    assert_eq!(format!("{:5?}", Hop::new(1, 2)), "    1..    2");
    assert_eq!(format!("{:05?}", Hop::new(1, 2)), "00001..00002");
}

// =============================================================================
// Panic messages
// =============================================================================

#[test]
fn new_panic_messages() {
    assert_eq!(
        panic_message(|| Hop::new(0, 300)),
        "SmallRange<u32, 8>: range 0..300 does not fit: max start is 16777215, max length is 254"
    );
    assert_eq!(
        panic_message(|| Hop::new(20, 10)),
        "SmallRange<u32, 8>: invalid range 20..10: start exceeds end"
    );
    assert_eq!(
        panic_message(|| SmallRange::<u16, 8>::new(256, 256)),
        "SmallRange<u16, 8>: range 256..256 does not fit: max start is 255, max length is 254"
    );
    assert_eq!(
        panic_message(|| SmallRange::<usize, 8>::new(5, 3)),
        "SmallRange<usize, 8>: invalid range 5..3: start exceeds end"
    );
}

#[test]
fn new_panic_message_is_not_truncated() {
    type R = SmallRange<u64, 1>;
    let (start, end) = (usize::MAX - 1, usize::MAX);
    assert_eq!(
        panic_message(|| R::new(start, end)),
        format!(
            "SmallRange<u64, 1>: range {start}..{end} does not fit: max start is {}, max length is 0",
            R::MAX_START
        )
    );
}

#[test]
fn from_start_len_panic_messages() {
    assert_eq!(
        panic_message(|| R64::from_start_len(usize::MAX, 1)),
        format!(
            "SmallRange<u64, 32>: start {} + len 1 overflows usize",
            usize::MAX
        )
    );
    assert_eq!(
        panic_message(|| Hop::from_start_len(0, 255)),
        "SmallRange<u32, 8>: range 0..255 does not fit: max start is 16777215, max length is 254"
    );
    assert_eq!(
        panic_message(|| Hop::from_start_len(1 << 24, 0)),
        "SmallRange<u32, 8>: range 16777216..16777216 does not fit: max start is 16777215, max length is 254"
    );
}

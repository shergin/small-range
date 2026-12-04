//! Conversions with `core::range::Range<usize>` behind `new_range`.

#![allow(clippy::incompatible_msrv)]

use crate::{OutOfRange, SmallRange};

type Hop = SmallRange<u32, 8>;

#[test]
fn into_new_range() {
    let r: core::range::Range<usize> = Hop::new(3, 7).into();
    assert_eq!(r, core::range::Range { start: 3, end: 7 });
    let empty: core::range::Range<usize> = Hop::EMPTY.into();
    assert_eq!(empty, core::range::Range { start: 0, end: 0 });
}

#[test]
fn try_from_new_range() {
    let r = core::range::Range { start: 3, end: 7 };
    assert_eq!(Hop::try_from(r), Ok(Hop::new(3, 7)));
    let r = core::range::Range { start: 0, end: 300 };
    assert_eq!(
        Hop::try_from(r),
        Err(OutOfRange {
            start: 0,
            end: 300,
            max_start: Hop::MAX_START,
            max_len: Hop::MAX_LEN,
        })
    );
    let r = core::range::Range { start: 9, end: 3 };
    assert!(Hop::try_from(r).is_err());
}

#[test]
fn new_range_is_copy_and_roundtrips() {
    let small = Hop::new(10, 20);
    let r: core::range::Range<usize> = small.into();
    let copy = r;
    assert_eq!(Hop::try_from(r), Ok(small));
    assert_eq!(Hop::try_from(copy), Ok(small));
}

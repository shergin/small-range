//! `u64` storage on a `usize` narrower than 64 bits. Every assertion holds
//! on both widths; the expected value is spelled in terms of `usize::BITS`.

extern crate alloc;
extern crate std;

use super::{clamp, panic_message};
use crate::SmallRange;

type Wide = SmallRange<u64, 16>;
type R64 = SmallRange<u64, 32>;
type LongLen = SmallRange<u64, 40>;

const WIDE_USIZE: bool = usize::BITS >= 64;

#[test]
fn capacities_clamp_to_usize() {
    assert_eq!(Wide::MAX_START, clamp((1 << 48) - 1));
    assert_eq!(Wide::MAX_START == usize::MAX, !WIDE_USIZE);
    assert_eq!(LongLen::MAX_LEN, clamp((1 << 40) - 2));
    assert_eq!(LongLen::MAX_LEN == usize::MAX, !WIDE_USIZE);
    assert_eq!(SmallRange::<u64, 8>::MAX_START, clamp((1 << 56) - 1));
    assert_eq!(SmallRange::<u64, 63>::MAX_LEN, clamp((1 << 63) - 2));
    // A 32-bit field fits a 32-bit usize: no clamping.
    assert_eq!(R64::MAX_START, u32::MAX as usize);
    assert_eq!(R64::MAX_LEN, u32::MAX as usize - 1);
}

#[test]
fn usize_storage_follows_the_target() {
    type R = SmallRange<usize, 8>;
    assert_eq!(R::START_BITS, usize::BITS - 8);
    assert_eq!(R::MAX_START, (1 << (usize::BITS - 8)) - 1);
    assert_eq!(R::MAX_LEN, 254);
    let r = R::new(R::MAX_START, R::MAX_START + R::MAX_LEN);
    assert_eq!(r.to_bits(), usize::MAX);
    assert_eq!(R::from_bits(usize::MAX), Some(r));
}

#[test]
fn from_bits_rejects_a_start_beyond_usize() {
    let word = ((1u64 << 32) << 16) | 1; // start 2^32, len 0
    let r = Wide::from_bits(word);
    assert_eq!(r.is_some(), WIDE_USIZE);
    if let Some(r) = r {
        assert_eq!(r.to_bits(), word);
        assert_eq!(r.start() as u64, 1 << 32);
    }
    // The highest start that fits a 32-bit usize is accepted everywhere.
    let word = ((u32::MAX as u64) << 16) | 1;
    assert!(Wide::from_bits(word).is_some());
}

#[test]
fn from_bits_rejects_an_end_beyond_usize() {
    // start u32::MAX, len 1: end is 2^32.
    let word = ((u32::MAX as u64) << 16) | 2;
    assert_eq!(Wide::from_bits(word).is_some(), WIDE_USIZE);
    let word = ((u32::MAX as u64) << 32) | 2;
    assert_eq!(R64::from_bits(word).is_some(), WIDE_USIZE);
    // start 1, len u32::MAX - 1: end is u32::MAX, which fits.
    let word = (1 << 32) | u32::MAX as u64;
    assert_eq!(
        R64::from_bits(word).map(|r| r.end()),
        Some(u32::MAX as usize)
    );
}

#[test]
fn from_bits_rejects_a_length_beyond_usize() {
    let word = (1u64 << 33) + 1; // start 0, len 2^33
    assert_eq!(LongLen::from_bits(word).is_some(), WIDE_USIZE);
}

#[test]
fn try_from_start_len_rejects_an_overflowing_end() {
    let start = u32::MAX as usize;
    assert_eq!(Wide::try_from_start_len(start, 1).is_some(), WIDE_USIZE);
    assert_eq!(R64::try_from_start_len(start, 1).is_some(), WIDE_USIZE);
    assert!(Wide::try_from_start_len(start, 0).is_some());
    assert!(R64::try_from_start_len(usize::MAX, 1).is_none());
    assert!(R64::try_from_start_len(1, usize::MAX).is_none());
}

#[test]
fn from_start_len_panics_on_an_overflowing_end() {
    let start = u32::MAX as usize;
    let built = std::panic::catch_unwind(|| Wide::from_start_len(start, 1));
    assert_eq!(built.is_ok(), WIDE_USIZE);
    if !WIDE_USIZE {
        assert_eq!(
            panic_message(|| Wide::from_start_len(start, 1)),
            alloc::format!("SmallRange<u64, 16>: start {start} + len 1 overflows usize")
        );
    }
}

#[test]
fn try_new_at_the_top_of_usize() {
    // `end` cannot overflow through `try_new`, but the start can be out of
    // capacity on 64-bit targets and in capacity on 32-bit ones.
    let r = Wide::try_new(usize::MAX, usize::MAX);
    assert_eq!(r.is_some(), !WIDE_USIZE);
    if let Some(r) = r {
        assert_eq!(r.to_range(), usize::MAX..usize::MAX);
        assert_eq!(Wide::from_bits(r.to_bits()), Some(r));
    }
}

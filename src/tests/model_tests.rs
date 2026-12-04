//! Exhaustive check of `SmallRange<u16, L>` against a plain model of the
//! encoding, for every split and every 16-bit word. Under Miri only a few
//! splits run, over a strided subset of the words and pairs.

use crate::SmallRange;

/// Stride over words and over `(start, len)` pairs: everything natively, a
/// sample under Miri.
const STRIDE: usize = if cfg!(miri) { 251 } else { 1 };

/// Splits that run under Miri.
const fn runs(len_bits: u32) -> bool {
    !cfg!(miri) || matches!(len_bits, 1 | 7 | 15)
}

/// `0..=max + 2` stepped by `STRIDE`, plus the values around `max`.
fn sweep(max: usize) -> impl Iterator<Item = usize> {
    (0..=max + 2)
        .step_by(STRIDE)
        .chain([max.saturating_sub(1), max, max + 1, max + 2])
}

macro_rules! model {
    ($($name:ident: $l:literal),* $(,)?) => {$(
        #[test]
        fn $name() {
            type R = SmallRange<u16, $l>;
            const L: u32 = $l;
            if !runs(L) {
                return;
            }
            let mask: u16 = (1 << L) - 1;

            assert_eq!(R::LEN_BITS, L);
            assert_eq!(R::START_BITS, 16 - L);
            assert_eq!(R::MAX_START, (1 << (16 - L)) - 1);
            assert_eq!(R::MAX_LEN, (1 << L) - 2);
            assert_eq!(R::EMPTY.to_bits(), 1);

            // Every word.
            for w in (0..=u16::MAX).step_by(STRIDE).chain([u16::MAX]) {
                let r = R::from_bits(w);
                assert_eq!(r.is_some(), w & mask != 0, "from_bits({w:#06x})");
                let Some(r) = r else { continue };
                let start = (w >> L) as usize;
                let len = ((w & mask) - 1) as usize;
                let end = start + len;
                assert_eq!(r.to_bits(), w);
                assert_eq!(r.start(), start, "start of {w:#06x}");
                assert_eq!(r.len(), len, "len of {w:#06x}");
                assert_eq!(r.end(), end, "end of {w:#06x}");
                assert_eq!(r.is_empty(), len == 0);
                assert_eq!(r.to_range(), start..end);
                assert_eq!(R::new(start, end), r);
                assert_eq!(R::try_new(start, end), Some(r));
                assert_eq!(R::from_start_len(start, len), r);
                assert_eq!(R::try_from_start_len(start, len), Some(r));
            }

            // Every pair up to two past each capacity.
            for start in sweep(R::MAX_START) {
                for len in sweep(R::MAX_LEN) {
                    let fits = start <= R::MAX_START && len <= R::MAX_LEN;
                    let end = start + len;
                    let by_len = R::try_from_start_len(start, len);
                    let by_end = R::try_new(start, end);
                    assert_eq!(by_len.is_some(), fits, "try_from_start_len({start}, {len})");
                    assert_eq!(by_end, by_len, "try_new({start}, {end})");
                    if let Some(r) = by_len {
                        assert_eq!(r.to_bits() as usize, (start << L) | (len + 1));
                    }
                    if len > 0 {
                        assert_eq!(R::try_new(end, start), None, "try_new({end}, {start})");
                    }
                }
            }
        }
    )*};
}

model! {
    model_u16_1: 1,
    model_u16_2: 2,
    model_u16_3: 3,
    model_u16_4: 4,
    model_u16_5: 5,
    model_u16_6: 6,
    model_u16_7: 7,
    model_u16_8: 8,
    model_u16_9: 9,
    model_u16_10: 10,
    model_u16_11: 11,
    model_u16_12: 12,
    model_u16_13: 13,
    model_u16_14: 14,
    model_u16_15: 15,
}

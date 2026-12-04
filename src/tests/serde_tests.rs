//! The `serde` feature writes and reads exactly what `Range<usize>` does.

extern crate alloc;

use alloc::format;
use alloc::string::String;
use alloc::vec;
use alloc::vec::Vec;
use core::ops::Range;

use crate::SmallRange;

type Hop = SmallRange<u32, 8>;
type R64 = SmallRange<u64, 32>;

#[test]
fn serializes_as_start_and_end() {
    let json = serde_json::to_string(&Hop::new(3, 7)).unwrap();
    assert_eq!(json, r#"{"start":3,"end":7}"#);
    let back: Hop = serde_json::from_str(&json).unwrap();
    assert_eq!(back, Hop::new(3, 7));
}

#[test]
fn wire_format_matches_std_range() {
    for r in [
        Hop::new(3, 7),
        Hop::EMPTY,
        Hop::new(Hop::MAX_START, Hop::MAX_START + 1),
    ] {
        let std = r.to_range();
        let ours = serde_json::to_string(&r).unwrap();
        let theirs = serde_json::to_string(&std).unwrap();
        assert_eq!(ours, theirs);
        assert_eq!(serde_json::from_str::<Range<usize>>(&ours).unwrap(), std);
        assert_eq!(serde_json::from_str::<Hop>(&theirs).unwrap(), r);
        assert_eq!(
            serde_json::to_value(r).unwrap(),
            serde_json::to_value(std).unwrap()
        );
    }
}

#[test]
fn accepts_every_form_std_range_accepts() {
    // Field order and the sequence form, as for `Range<usize>`.
    for json in [r#"{"start":3,"end":7}"#, r#"{"end":7,"start":3}"#, "[3,7]"] {
        assert_eq!(serde_json::from_str::<Hop>(json).unwrap(), Hop::new(3, 7));
        assert_eq!(serde_json::from_str::<Range<usize>>(json).unwrap(), 3..7);
    }
    // What std rejects is rejected too.
    for json in [
        r#"{"start":3}"#,
        "[3]",
        "[3,7,9]",
        r#"{"start":-1,"end":7}"#,
    ] {
        assert!(
            serde_json::from_str::<Range<usize>>(json).is_err(),
            "{json}"
        );
        assert!(serde_json::from_str::<Hop>(json).is_err(), "{json}");
    }
}

#[test]
fn deserialize_validates() {
    let err = serde_json::from_str::<Hop>(r#"{"start":9,"end":3}"#).unwrap_err();
    assert!(format!("{err}").contains("start exceeds end"), "{err}");
    let err = serde_json::from_str::<Hop>(r#"{"start":0,"end":1000}"#).unwrap_err();
    assert!(format!("{err}").contains("does not fit"), "{err}");
    let err = serde_json::from_str::<Hop>("[0,255]").unwrap_err();
    assert!(format!("{err}").contains("does not fit"), "{err}");
    // A start that fits `usize` but not the start field.
    let json = format!(r#"{{"start":{},"end":{}}}"#, 1u64 << 32, 1u64 << 32);
    assert!(serde_json::from_str::<R64>(&json).is_err(), "{json}");
}

#[test]
fn option_roundtrip() {
    let v: Vec<Option<Hop>> = vec![None, Some(Hop::default()), Some(Hop::new(1, 2))];
    let json = serde_json::to_string(&v).unwrap();
    let std: Vec<Option<Range<usize>>> = v.iter().map(|r| r.map(Hop::to_range)).collect();
    assert_eq!(json, serde_json::to_string(&std).unwrap());
    let back: Vec<Option<Hop>> = serde_json::from_str(&json).unwrap();
    assert_eq!(back, v);
}

#[test]
fn nested_in_a_struct() {
    let json: String = serde_json::to_string(&[(1u8, R64::new(2, 5))]).unwrap();
    assert_eq!(json, r#"[[1,{"start":2,"end":5}]]"#);
    let back: Vec<(u8, R64)> = serde_json::from_str(&json).unwrap();
    assert_eq!(back, vec![(1, R64::new(2, 5))]);
}

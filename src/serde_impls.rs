use core::ops::Range;

use serde::de::Error as _;
use serde::{Deserialize, Deserializer, Serialize, Serializer};

use crate::{SmallRange, SmallRangeStorage};

impl<S: SmallRangeStorage, const LEN_BITS: u32> Serialize for SmallRange<S, LEN_BITS> {
    fn serialize<Z: Serializer>(&self, serializer: Z) -> Result<Z::Ok, Z::Error> {
        self.to_range().serialize(serializer)
    }
}

impl<'de, S: SmallRangeStorage, const LEN_BITS: u32> Deserialize<'de> for SmallRange<S, LEN_BITS> {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        Self::try_from(Range::<usize>::deserialize(deserializer)?).map_err(D::Error::custom)
    }
}

use core::fmt;
use core::hash::Hash;
use core::mem;
use core::num::NonZero;
use core::ops::{Index, IndexMut, Range};

mod sealed {
    pub trait Sealed {}
}

/// Storage word of a [`SmallRange`].
///
/// This trait is sealed and implemented for `u16`, `u32`, `u64` and `usize`.
pub trait SmallRangeStorage: sealed::Sealed + Copy + Eq + Ord + Hash + 'static {
    /// Width of the storage word in bits.
    const BITS: u32;

    #[doc(hidden)]
    type NonZeroWord: Copy + Eq + Ord + Hash;
    #[doc(hidden)]
    const NAME: &'static str;
}

macro_rules! impl_storage {
    ($($S:ty),* $(,)?) => {$(
        impl sealed::Sealed for $S {}

        impl SmallRangeStorage for $S {
            const BITS: u32 = <$S>::BITS;
            type NonZeroWord = NonZero<$S>;
            const NAME: &'static str = stringify!($S);
        }
    )*};
}
impl_storage!(u16, u32, u64, usize);

/// Reinterprets a value as another type of the same layout.
///
/// # Safety
///
/// `A` and `B` must have the same size, and every valid `A` must be a valid
/// `B`. Here they are always the same integer type under two names: the
/// storage trait is sealed, so `S` is the unsigned integer of `S::BITS` bits
/// and `S::NonZeroWord` is its `NonZero`.
#[inline(always)]
const unsafe fn same<A: Copy, B: Copy>(a: A) -> B {
    assert!(size_of::<A>() == size_of::<B>());
    // SAFETY: forwarded to the caller.
    unsafe { mem::transmute_copy(&a) }
}

/// Fixed-capacity message buffer, so that panics carry the offending values
/// in `const` evaluation as well as at run time.
struct Message {
    buf: [u8; 192],
    len: usize,
}

impl Message {
    const fn new() -> Self {
        Self {
            buf: [0; 192],
            len: 0,
        }
    }

    const fn text(mut self, s: &str) -> Self {
        let bytes = s.as_bytes();
        let mut i = 0;
        while i < bytes.len() && self.len < self.buf.len() {
            self.buf[self.len] = bytes[i];
            self.len += 1;
            i += 1;
        }
        self
    }

    const fn number(mut self, mut n: u64) -> Self {
        let mut digits = [0u8; 20];
        let mut i = digits.len();
        loop {
            i -= 1;
            digits[i] = b'0' + (n % 10) as u8;
            n /= 10;
            if n == 0 {
                break;
            }
        }
        while i < digits.len() && self.len < self.buf.len() {
            self.buf[self.len] = digits[i];
            self.len += 1;
            i += 1;
        }
        self
    }

    #[track_caller]
    const fn panic(&self) -> ! {
        let (head, _) = self.buf.split_at(self.len);
        match core::str::from_utf8(head) {
            Ok(message) => panic!("{}", message),
            Err(_) => panic!("SmallRange: range does not fit"),
        }
    }
}

/// A half-open range `start..end` packed into a single storage word.
///
/// The low `LEN_BITS` bits hold `len + 1`; the remaining high bits hold
/// `start`. Because the length field is never zero, the whole word is never
/// zero, and `Option<SmallRange<..>>` is the same size as `SmallRange<..>`.
///
/// Bounds are `usize` on the API side regardless of the storage type, so the
/// range can index slices directly.
///
/// # Choosing a split
///
/// | type | bytes | max start | max len |
/// |------|-------|-----------|---------|
/// | `SmallRange<u32, 8>`  | 4 | 16,777,215 | 254 |
/// | `SmallRange<u32, 16>` | 4 | 65,535 | 65,534 |
/// | `SmallRange<u64, 16>` | 8 | 2<sup>48</sup> − 1 | 65,534 |
/// | `SmallRange<u64, 32>` | 8 | 2<sup>32</sup> − 1 | 2<sup>32</sup> − 2 |
///
/// The largest length is one less than the field could count: `LEN_BITS = 8`
/// holds lengths up to 254, not 255. If the lengths come from a `u8` or a
/// `u16`, give the field one more bit than that type has.
///
/// `LEN_BITS` must be at least 1 and less than the storage width. Any other
/// split is rejected when the code is built (`cargo check` does not
/// instantiate the check and accepts it):
///
/// ```compile_fail
/// let r = small_range::SmallRange::<u32, 32>::new(0, 1);
/// ```
///
/// # Constants
///
/// Every constructor and accessor is a `const fn`. A range that does not fit
/// is a compile error when it is built in a constant:
///
/// ```compile_fail
/// use small_range::SmallRange;
/// const TOO_LONG: SmallRange<u32, 8> = SmallRange::new(0, 300);
/// ```
///
/// # Layout
///
/// A `SmallRange<S, LEN_BITS>` has the size and alignment of `S`, and
/// `Option<SmallRange<S, LEN_BITS>>` has them too, with `None` stored as the
/// zero word. The encoding of the word, described under
/// [`to_bits`](Self::to_bits), does not change within a major version.
///
/// # Ordering
///
/// The derived `Ord` compares the packed word, which orders ranges by start
/// and then by length.
#[repr(transparent)]
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct SmallRange<S: SmallRangeStorage, const LEN_BITS: u32> {
    bits: S::NonZeroWord,
}

/// Error returned when a range does not fit a [`SmallRange`].
#[non_exhaustive]
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct OutOfRange {
    /// Requested start.
    pub start: usize,
    /// Requested end.
    pub end: usize,
    /// Largest start the target type can hold.
    pub max_start: usize,
    /// Largest length the target type can hold.
    pub max_len: usize,
}

impl fmt::Display for OutOfRange {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        if self.start > self.end {
            write!(
                f,
                "invalid range {}..{}: start exceeds end",
                self.start, self.end
            )
        } else {
            write!(
                f,
                "range {}..{} does not fit: max start is {}, max length is {}",
                self.start, self.end, self.max_start, self.max_len
            )
        }
    }
}

impl core::error::Error for OutOfRange {}

impl<S: SmallRangeStorage, const LEN_BITS: u32> SmallRange<S, LEN_BITS> {
    const VALID: () = {
        assert!(
            LEN_BITS >= 1 && LEN_BITS < S::BITS,
            "SmallRange: LEN_BITS must be at least 1 and less than the storage width"
        );
        assert!(S::BITS == 16 || S::BITS == 32 || S::BITS == 64);
        assert!(size_of::<S>() * 8 == S::BITS as usize);
        assert!(size_of::<S::NonZeroWord>() == size_of::<S>());
    };

    /// Whether `start + len` can exceed `usize::MAX` within capacity. Only
    /// true when the storage is wider than `usize`.
    const END_CAN_OVERFLOW: bool = Self::MAX_START.checked_add(Self::MAX_LEN).is_none();

    /// The empty range `0..0`.
    pub const EMPTY: Self = Self::new(0, 0);

    /// Number of bits holding the length, the second type parameter.
    pub const LEN_BITS: u32 = LEN_BITS;

    /// Number of bits holding the start.
    pub const START_BITS: u32 = {
        let () = Self::VALID;
        S::BITS - LEN_BITS
    };

    const LEN_MASK: u64 = {
        let () = Self::VALID;
        (1u64 << LEN_BITS) - 1
    };

    /// Largest start this type can hold.
    pub const MAX_START: usize = {
        let raw = (1u64 << Self::START_BITS) - 1;
        if raw > usize::MAX as u64 {
            usize::MAX
        } else {
            raw as usize
        }
    };

    /// Largest length this type can hold. One value of the length field is
    /// spent on the niche.
    pub const MAX_LEN: usize = {
        let raw = Self::LEN_MASK - 1;
        if raw > usize::MAX as u64 {
            usize::MAX
        } else {
            raw as usize
        }
    };

    /// Packs a start and a length that are within capacity.
    #[inline(always)]
    const fn pack(start: usize, len: usize) -> Option<Self> {
        Self::from_word(((start as u64) << LEN_BITS) | (len as u64 + 1))
    }

    /// Packs `start` and `len` when `fits` holds and gives `None` otherwise,
    /// without branching on `fits`: a range out of capacity becomes the zero
    /// word, which is the `None` of the result.
    #[inline(always)]
    const fn pack_if(fits: bool, start: usize, len: usize) -> Option<Self> {
        let word = ((start as u64) << LEN_BITS) | (len as u64).wrapping_add(1);
        Self::from_word(word & (fits as u64).wrapping_neg())
    }

    /// Whether `start..start + len` is within capacity. The two field checks
    /// already bound the end unless the storage is wider than `usize`.
    #[inline(always)]
    const fn fits_start_len(start: usize, len: usize) -> bool {
        (start <= Self::MAX_START)
            & (len <= Self::MAX_LEN)
            & (!Self::END_CAN_OVERFLOW || start.checked_add(len).is_some())
    }

    /// Narrows a word that fits the storage. Zero gives `None`.
    #[inline(always)]
    const fn from_word(word: u64) -> Option<Self> {
        let () = Self::VALID;
        // SAFETY: in each arm both types are the same `NonZero` integer.
        let bits = unsafe {
            match S::BITS {
                16 => match NonZero::new(word as u16) {
                    Some(nz) => same::<NonZero<u16>, S::NonZeroWord>(nz),
                    None => return None,
                },
                32 => match NonZero::new(word as u32) {
                    Some(nz) => same::<NonZero<u32>, S::NonZeroWord>(nz),
                    None => return None,
                },
                _ => match NonZero::new(word) {
                    Some(nz) => same::<NonZero<u64>, S::NonZeroWord>(nz),
                    None => return None,
                },
            }
        };
        Some(Self { bits })
    }

    #[inline(always)]
    const fn word(self) -> u64 {
        let () = Self::VALID;
        // SAFETY: in each arm both types are the same `NonZero` integer.
        unsafe {
            match S::BITS {
                16 => same::<S::NonZeroWord, NonZero<u16>>(self.bits).get() as u64,
                32 => same::<S::NonZeroWord, NonZero<u32>>(self.bits).get() as u64,
                _ => same::<S::NonZeroWord, NonZero<u64>>(self.bits).get(),
            }
        }
    }

    /// Creates the range `start..end`, or `None` if it does not fit.
    ///
    /// Returns `None` when `start > end`, when `start > MAX_START`, or when
    /// `end - start > MAX_LEN`. The checks are combined without branching, so
    /// a mispredicted failure costs nothing extra.
    ///
    /// ```
    /// use small_range::SmallRange;
    /// type R = SmallRange<u32, 8>;
    ///
    /// assert!(R::try_new(10, 20).is_some());
    /// assert!(R::try_new(20, 10).is_none());      // start > end
    /// assert!(R::try_new(0, 255).is_none());      // len 255 > MAX_LEN 254
    /// assert!(R::try_new(1 << 24, 1 << 24).is_none()); // start > MAX_START
    /// ```
    #[inline]
    #[must_use]
    pub const fn try_new(start: usize, end: usize) -> Option<Self> {
        let len = end.wrapping_sub(start);
        let fits = (start <= end) & (start <= Self::MAX_START) & (len <= Self::MAX_LEN);
        Self::pack_if(fits, start, len)
    }

    /// Creates the range `start..end`.
    ///
    /// # Panics
    ///
    /// Panics if `start > end` or if either value exceeds the capacity of the
    /// split, in debug and release builds alike.
    ///
    /// ```
    /// use small_range::SmallRange;
    /// let r = SmallRange::<u64, 32>::new(10, 20);
    /// assert_eq!(r.to_range(), 10..20);
    /// ```
    #[inline]
    #[must_use]
    #[track_caller]
    pub const fn new(start: usize, end: usize) -> Self {
        // Short-circuit checks here: three predictable branches to a cold
        // path beat the branch-free form when the caller is going to panic
        // on failure anyway.
        if start <= end && start <= Self::MAX_START && end - start <= Self::MAX_LEN {
            if let Some(range) = Self::pack(start, end - start) {
                return range;
            }
        }
        Self::out_of_range(start, end)
    }

    /// Creates the range `start..start + len`, or `None` if it does not fit.
    #[inline]
    #[must_use]
    pub const fn try_from_start_len(start: usize, len: usize) -> Option<Self> {
        Self::pack_if(Self::fits_start_len(start, len), start, len)
    }

    /// Creates the range `start..start + len`.
    ///
    /// # Panics
    ///
    /// Panics if the range does not fit, or if `start + len` overflows.
    #[inline]
    #[must_use]
    #[track_caller]
    pub const fn from_start_len(start: usize, len: usize) -> Self {
        if Self::fits_start_len(start, len) {
            if let Some(range) = Self::pack(start, len) {
                return range;
            }
        }
        Self::start_len_out_of_range(start, len)
    }

    #[cold]
    #[inline(never)]
    #[track_caller]
    const fn start_len_out_of_range(start: usize, len: usize) -> ! {
        match start.checked_add(len) {
            Some(end) => Self::out_of_range(start, end),
            None => Self::name()
                .text(": start ")
                .number(start as u64)
                .text(" + len ")
                .number(len as u64)
                .text(" overflows usize")
                .panic(),
        }
    }

    /// Creates the range `start..end` without checking that it fits.
    ///
    /// # Safety
    ///
    /// `start <= end`, `start <= MAX_START` and `end - start <= MAX_LEN` must
    /// all hold. Violating them produces a zero word, which is undefined
    /// behavior for the `NonZero` inside. Prefer [`new`](Self::new); its
    /// checks compile to three predictable branches.
    #[inline]
    #[must_use]
    pub const unsafe fn new_unchecked(start: usize, end: usize) -> Self {
        debug_assert!(
            start <= end && start <= Self::MAX_START && end - start <= Self::MAX_LEN,
            "SmallRange::new_unchecked called with an out-of-range value"
        );
        match Self::pack(start, end - start) {
            Some(range) => range,
            // SAFETY: the caller guarantees the bounds, so the length field
            // is at least 1 and the packed word is nonzero.
            None => unsafe { core::hint::unreachable_unchecked() },
        }
    }

    #[cold]
    #[inline(never)]
    #[track_caller]
    const fn out_of_range(start: usize, end: usize) -> ! {
        let message = Self::name();
        let message = if start > end {
            message
                .text(": invalid range ")
                .number(start as u64)
                .text("..")
                .number(end as u64)
                .text(": start exceeds end")
        } else {
            message
                .text(": range ")
                .number(start as u64)
                .text("..")
                .number(end as u64)
                .text(" does not fit: max start is ")
                .number(Self::MAX_START as u64)
                .text(", max length is ")
                .number(Self::MAX_LEN as u64)
        };
        message.panic()
    }

    const fn name() -> Message {
        Message::new()
            .text("SmallRange<")
            .text(S::NAME)
            .text(", ")
            .number(LEN_BITS as u64)
            .text(">")
    }

    /// Start of the range, inclusive.
    #[inline]
    #[must_use]
    pub const fn start(self) -> usize {
        (self.word() >> LEN_BITS) as usize
    }

    /// End of the range, exclusive.
    #[inline]
    #[must_use]
    pub const fn end(self) -> usize {
        self.start() + self.len()
    }

    /// Number of elements in the range.
    #[inline]
    #[must_use]
    pub const fn len(self) -> usize {
        // The length field is at least 1, so subtracting before masking never
        // borrows out of the field. Doing it in this order lets loops over
        // `Option<SmallRange>` auto-vectorize.
        ((self.word() - 1) & Self::LEN_MASK) as usize
    }

    /// Whether the range contains no elements.
    #[inline]
    #[must_use]
    pub const fn is_empty(self) -> bool {
        self.word() & Self::LEN_MASK == 1
    }

    /// The equivalent standard range.
    #[inline]
    #[must_use]
    pub const fn to_range(self) -> Range<usize> {
        let start = self.start();
        start..start + self.len()
    }

    /// The indices of the range, in order. Same as iterating the range.
    #[inline]
    #[must_use]
    pub const fn iter(self) -> Range<usize> {
        self.to_range()
    }

    /// The range with the same start and a new end.
    ///
    /// This is the usual way to close a range that was opened as
    /// `new(position, position)` while filling a buffer.
    ///
    /// # Panics
    ///
    /// Panics if `start..end` does not fit, like [`new`](Self::new).
    ///
    /// ```
    /// use small_range::SmallRange;
    /// type R = SmallRange<u32, 8>;
    /// assert_eq!(R::new(4, 4).with_end(9), R::new(4, 9));
    /// ```
    #[inline]
    #[must_use]
    #[track_caller]
    pub const fn with_end(self, end: usize) -> Self {
        Self::new(self.start(), end)
    }

    /// Whether `start <= value < end`.
    ///
    /// ```
    /// use small_range::SmallRange;
    /// let r = SmallRange::<u32, 8>::new(5, 10);
    /// assert!(r.contains(5));
    /// assert!(r.contains(9));
    /// assert!(!r.contains(10));
    /// assert!(!r.contains(4));
    /// ```
    #[inline]
    #[must_use]
    pub const fn contains(self, value: usize) -> bool {
        value.wrapping_sub(self.start()) < self.len()
    }

    /// Whether the two ranges share at least one element.
    ///
    /// Empty ranges never overlap anything, including themselves.
    ///
    /// ```
    /// use small_range::SmallRange;
    /// type R = SmallRange<u32, 8>;
    /// assert!(R::new(0, 10).overlaps(R::new(5, 15)));
    /// assert!(!R::new(0, 10).overlaps(R::new(10, 20)));
    /// assert!(!R::new(5, 5).overlaps(R::new(0, 10)));
    /// ```
    #[inline]
    #[must_use]
    pub const fn overlaps(self, other: Self) -> bool {
        !self.is_empty()
            && !other.is_empty()
            && self.start() < other.end()
            && other.start() < self.end()
    }

    /// The packed word. The encoding is part of the public API: the low
    /// `LEN_BITS` bits hold `len + 1`, the high bits hold `start`.
    ///
    /// ```
    /// use small_range::SmallRange;
    /// assert_eq!(SmallRange::<u32, 8>::new(0, 0).to_bits(), 1);
    /// assert_eq!(SmallRange::<u32, 8>::new(2, 5).to_bits(), (2 << 8) | 4);
    /// ```
    #[inline]
    #[must_use]
    pub const fn to_bits(self) -> S {
        // SAFETY: `S::NonZeroWord` is `NonZero<S>`, which has the layout of `S`.
        unsafe { same::<S::NonZeroWord, S>(self.bits) }
    }

    /// Rebuilds a range from a packed word, or `None` if the word is not a
    /// valid encoding.
    ///
    /// When the storage is wider than `usize`, a word whose start or end does
    /// not fit `usize` is also `None`.
    ///
    /// ```
    /// use small_range::SmallRange;
    /// type R = SmallRange<u32, 8>;
    /// let r = R::new(7, 9);
    /// assert_eq!(R::from_bits(r.to_bits()), Some(r));
    /// assert_eq!(R::from_bits(0), None);           // the niche
    /// assert_eq!(R::from_bits(7 << 8), None);      // zero length field
    /// ```
    #[inline]
    #[must_use]
    pub const fn from_bits(bits: S) -> Option<Self> {
        let () = Self::VALID;
        // SAFETY: in each arm both types are the same integer.
        let word = unsafe {
            match S::BITS {
                16 => same::<S, u16>(bits) as u64,
                32 => same::<S, u32>(bits) as u64,
                _ => same::<S, u64>(bits),
            }
        };
        let len_field = word & Self::LEN_MASK;
        if len_field == 0 {
            return None;
        }
        let start = word >> LEN_BITS;
        let len = len_field - 1;
        if start > Self::MAX_START as u64 || len > Self::MAX_LEN as u64 {
            return None;
        }
        if (start as usize).checked_add(len as usize).is_none() {
            return None;
        }
        Self::from_word(word)
    }
}

impl<S: SmallRangeStorage, const LEN_BITS: u32> Default for SmallRange<S, LEN_BITS> {
    /// The empty range `0..0`.
    #[inline]
    fn default() -> Self {
        Self::EMPTY
    }
}

impl<S: SmallRangeStorage, const LEN_BITS: u32> fmt::Debug for SmallRange<S, LEN_BITS> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        // Through the std range, so that width, padding and hex flags apply
        // to each bound the way they do there.
        fmt::Debug::fmt(&self.to_range(), f)
    }
}

impl<S: SmallRangeStorage, const LEN_BITS: u32> PartialEq<Range<usize>>
    for SmallRange<S, LEN_BITS>
{
    #[inline]
    fn eq(&self, other: &Range<usize>) -> bool {
        self.start() == other.start && self.end() == other.end
    }
}

impl<S: SmallRangeStorage, const LEN_BITS: u32> PartialEq<SmallRange<S, LEN_BITS>>
    for Range<usize>
{
    #[inline]
    fn eq(&self, other: &SmallRange<S, LEN_BITS>) -> bool {
        other == self
    }
}

impl<S: SmallRangeStorage, const LEN_BITS: u32> IntoIterator for SmallRange<S, LEN_BITS> {
    type Item = usize;
    type IntoIter = Range<usize>;

    #[inline]
    fn into_iter(self) -> Range<usize> {
        self.to_range()
    }
}

impl<S: SmallRangeStorage, const LEN_BITS: u32> IntoIterator for &SmallRange<S, LEN_BITS> {
    type Item = usize;
    type IntoIter = Range<usize>;

    #[inline]
    fn into_iter(self) -> Range<usize> {
        self.to_range()
    }
}

impl<S: SmallRangeStorage, const LEN_BITS: u32> From<SmallRange<S, LEN_BITS>> for Range<usize> {
    #[inline]
    fn from(range: SmallRange<S, LEN_BITS>) -> Range<usize> {
        range.to_range()
    }
}

impl<S: SmallRangeStorage, const LEN_BITS: u32> TryFrom<Range<usize>> for SmallRange<S, LEN_BITS> {
    type Error = OutOfRange;

    #[inline]
    fn try_from(range: Range<usize>) -> Result<Self, OutOfRange> {
        Self::try_new(range.start, range.end).ok_or(OutOfRange {
            start: range.start,
            end: range.end,
            max_start: Self::MAX_START,
            max_len: Self::MAX_LEN,
        })
    }
}

impl<T, S: SmallRangeStorage, const LEN_BITS: u32> Index<SmallRange<S, LEN_BITS>> for [T] {
    type Output = [T];

    #[inline]
    fn index(&self, range: SmallRange<S, LEN_BITS>) -> &[T] {
        &self[range.to_range()]
    }
}

impl<T, S: SmallRangeStorage, const LEN_BITS: u32> IndexMut<SmallRange<S, LEN_BITS>> for [T] {
    #[inline]
    fn index_mut(&mut self, range: SmallRange<S, LEN_BITS>) -> &mut [T] {
        &mut self[range.to_range()]
    }
}

impl<S: SmallRangeStorage, const LEN_BITS: u32> Index<SmallRange<S, LEN_BITS>> for str {
    type Output = str;

    #[inline]
    fn index(&self, range: SmallRange<S, LEN_BITS>) -> &str {
        &self[range.to_range()]
    }
}

impl<S: SmallRangeStorage, const LEN_BITS: u32> IndexMut<SmallRange<S, LEN_BITS>> for str {
    #[inline]
    fn index_mut(&mut self, range: SmallRange<S, LEN_BITS>) -> &mut str {
        &mut self[range.to_range()]
    }
}

#[cfg(feature = "alloc")]
mod alloc_impls {
    use super::{SmallRange, SmallRangeStorage};
    use alloc::string::String;
    use alloc::vec::Vec;
    use core::ops::{Index, IndexMut};

    impl<T, S: SmallRangeStorage, const LEN_BITS: u32> Index<SmallRange<S, LEN_BITS>> for Vec<T> {
        type Output = [T];

        #[inline]
        fn index(&self, range: SmallRange<S, LEN_BITS>) -> &[T] {
            &self[range.to_range()]
        }
    }

    impl<T, S: SmallRangeStorage, const LEN_BITS: u32> IndexMut<SmallRange<S, LEN_BITS>> for Vec<T> {
        #[inline]
        fn index_mut(&mut self, range: SmallRange<S, LEN_BITS>) -> &mut [T] {
            &mut self[range.to_range()]
        }
    }

    impl<S: SmallRangeStorage, const LEN_BITS: u32> Index<SmallRange<S, LEN_BITS>> for String {
        type Output = str;

        #[inline]
        fn index(&self, range: SmallRange<S, LEN_BITS>) -> &str {
            &self[range.to_range()]
        }
    }

    impl<S: SmallRangeStorage, const LEN_BITS: u32> IndexMut<SmallRange<S, LEN_BITS>> for String {
        #[inline]
        fn index_mut(&mut self, range: SmallRange<S, LEN_BITS>) -> &mut str {
            &mut self[range.to_range()]
        }
    }
}

// The feature raises the required Rust version to 1.96 for those who enable it.
#[cfg(feature = "new_range")]
#[allow(clippy::incompatible_msrv)]
mod new_range_impls {
    use super::{OutOfRange, SmallRange, SmallRangeStorage};
    use core::range::Range;

    impl<S: SmallRangeStorage, const LEN_BITS: u32> From<SmallRange<S, LEN_BITS>> for Range<usize> {
        #[inline]
        fn from(range: SmallRange<S, LEN_BITS>) -> Range<usize> {
            Range {
                start: range.start(),
                end: range.end(),
            }
        }
    }

    impl<S: SmallRangeStorage, const LEN_BITS: u32> TryFrom<Range<usize>> for SmallRange<S, LEN_BITS> {
        type Error = OutOfRange;

        #[inline]
        fn try_from(range: Range<usize>) -> Result<Self, OutOfRange> {
            Self::try_from(range.start..range.end)
        }
    }
}

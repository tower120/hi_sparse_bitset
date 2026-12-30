use core::fmt::Debug;
use core::mem;
use core::ops::{BitAnd, BitAndAssign, BitOr, BitOrAssign, BitXor, BitXorAssign, ControlFlow};
use crate::bit_utils;
use crate::bit_queue::*;
use crate::primitive_array::PrimitiveArray;

#[cfg(feature = "serde")]
mod maybe_serde{
    pub use serde::Serialize as MaybeSerialize;
    pub use serde::Deserialize as MaybeDeserialize;
}

#[cfg(not(feature = "serde"))]
mod maybe_serde{
    pub trait MaybeSerialize {}
    impl<T> MaybeSerialize for T {}

    pub trait MaybeDeserialize<'de> {}
    impl<'de, T> MaybeDeserialize<'de> for T {}
}

use maybe_serde::*;

/// Bit block.
///
/// Used in [Config], to define bit blocks [BitSet] is built from.
///
/// [Config]: crate::config::Config
/// [BitSet]: crate::BitSet
pub trait BitBlock
    : BitAnd<Output = Self>
    + BitAndAssign
    + BitOr<Output = Self>
    + BitOrAssign
    + BitXor<Output = Self>
    + BitXorAssign
    + Eq + PartialEq
    + MaybeSerialize + for<'de> MaybeDeserialize<'de>
    + Debug
    + Sized + Copy + Clone
    + 'static
{
    /// 2^N bits
    const SIZE_POT_EXPONENT: usize;

    /// Size in bits
    #[inline]
    /*const*/ fn size() -> usize {
        1 << Self::SIZE_POT_EXPONENT
    }

    fn zero() -> Self;

    #[inline]
    fn is_zero(&self) -> bool {
        self == &Self::zero()
    }

    /// Returns previous bit
    ///
    /// # Safety
    ///
    /// `bit_index` must be < SIZE
    #[inline]
    unsafe fn set_bit_unchecked<const BIT: bool>(&mut self, bit_index: usize) -> bool {
        let array = self.as_array_mut().as_mut();
        bit_utils::set_array_bit_unchecked::<BIT, _>(array, bit_index)
    }

    /// # Safety
    ///
    /// `bit_index` must be < SIZE
    #[inline]
    unsafe fn get_bit_unchecked(&self, bit_index: usize) -> bool{
        let array = self.as_array().as_ref();
        bit_utils::get_array_bit_unchecked(array, bit_index)
    }

    /// Returns [Break] if traverse was interrupted (`f` returns [Break]).
    ///
    /// [Break]: ControlFlow::Break
    #[inline]
    fn try_for_each_bit<F, B>(&self, mut f: F) -> ControlFlow<B>
    where
        F: FnMut(usize) -> ControlFlow<B>
    {
        self.try_fold_bits((), |_, i| f(i))   
    }

    #[inline]
    fn try_fold_bits<F, Acc, Break>(&self, init: Acc, f: F) -> ControlFlow<Break, Acc>
    where
        F: FnMut(Acc, usize) -> ControlFlow<Break, Acc>
    {
        let array = self.as_array().as_ref();
        bit_utils::try_fold_array_one_bits(array, init, f)
    }

    #[inline]
    fn for_each_bit<F>(&self, mut f: F)
    where
        F: FnMut(usize)
    {
        let _ = self.try_for_each_bit(move |i| -> ControlFlow<()> {
            f(i);
            ControlFlow::Continue(())
        });
    }

    type BitsIter: BitQueue;
    fn into_bits_iter(self) -> Self::BitsIter;

    fn as_array(&self) -> &[u64];
    fn as_array_mut(&mut self) -> &mut [u64];

    type BytesArray: PrimitiveArray<Item=u8>;
    fn to_ne_bytes(self) -> Self::BytesArray;
    fn to_le_bytes(self) -> Self::BytesArray;
    fn from_ne_bytes(bytes: Self::BytesArray) -> Self;
    fn from_le_bytes(bytes: Self::BytesArray) -> Self;

    #[inline]
    fn to_le(self) -> Self {
        #[cfg(target_endian = "little")]
        { self }
        #[cfg(target_endian = "big")]
        {
            // We hope that compiler will replace this with hardware
            // byte_swap intrinsic.
            Self::from_ne_bytes(self.to_le_bytes())
        }
    }

    #[inline]
    fn from_le(this: Self) -> Self {
        #[cfg(target_endian = "little")]
        { this }
        #[cfg(target_endian = "big")]
        {
            // We hope that compiler will replace this with hardware
            // byte_swap intrinsic.
            Self::from_le_bytes(this.to_ne_bytes())
        }
    }

    #[inline]
    fn count_ones(&self) -> usize {
        let mut sum = 0;
        // will be unrolled at compile time
        for &i in self.as_array(){
            sum += u64::count_ones(i);
        }
        sum as usize
    }
}

impl BitBlock for u64{
    const SIZE_POT_EXPONENT: usize = 6;

    #[inline]
    fn zero() -> Self{
        0
    }

    #[inline]
    unsafe fn set_bit_unchecked<const BIT: bool>(&mut self, bit_index: usize) -> bool {
        bit_utils::set_bit_unchecked::<BIT, _>(self, bit_index)
    }

    #[inline]
    unsafe fn get_bit_unchecked(&self, bit_index: usize) -> bool {
        bit_utils::get_bit_unchecked(*self, bit_index)
    }

    #[inline]
    fn try_fold_bits<F, Acc, Break>(&self, init: Acc, f: F) -> ControlFlow<Break, Acc>
    where
        F: FnMut(Acc, usize) -> ControlFlow<Break, Acc>
    {
        bit_utils::try_fold_one_bits(*self, init, f)
    }    

    type BitsIter = PrimitiveBitQueue<u64>;
    #[inline]
    fn into_bits_iter(self) -> Self::BitsIter {
        PrimitiveBitQueue::new(self)
    }

    #[inline]
    fn as_array(&self) -> &[u64] {
        unsafe {
            mem::transmute::<&u64, &[u64; 1]>(self)
        }
    }

    #[inline]
    fn as_array_mut(&mut self) -> &mut [u64] {
        unsafe {
            mem::transmute::<&mut u64, &mut [u64; 1]>(self)
        }
    }

    type BytesArray = [u8;8];
    #[inline]
    fn to_ne_bytes(self) -> Self::BytesArray {
        u64::to_ne_bytes(self)
    }
    #[inline]
    fn to_le_bytes(self) -> Self::BytesArray {
        u64::to_le_bytes(self)
    }
    #[inline]
    fn from_ne_bytes(bytes: Self::BytesArray) -> Self {
        u64::from_ne_bytes(bytes)
    }
    #[inline]
    fn from_le_bytes(bytes: Self::BytesArray) -> Self {
        u64::from_le_bytes(bytes)
    }
}

#[cfg(feature = "simd")]
#[cfg_attr(docsrs, doc(cfg(feature = "simd")))]
impl BitBlock for wide::u64x2{
    const SIZE_POT_EXPONENT: usize = 7;

    #[inline]
    fn zero() -> Self {
        wide::u64x2::ZERO
    }

    #[inline]
    fn is_zero(&self) -> bool {
        // this should be faster then loading from memory into simd register,
        // and testz(if supported).
        let array = self.as_array();
        (array[0] | array[1]) == 0
    }

    type BitsIter = ArrayBitQueue<u64, 2>;
    #[inline]
    fn into_bits_iter(self) -> Self::BitsIter {
        Self::BitsIter::new(self.to_array())
    }

    #[inline]
    fn as_array(&self) -> &[u64] {
        self.as_array()
    }

    #[inline]
    fn as_array_mut(&mut self) -> &mut [u64] {
        self.as_mut_array()
    }

    type BytesArray = [u8;16];
    #[inline]
    fn to_ne_bytes(self) -> Self::BytesArray {
        unsafe{ mem::transmute(self.to_array()) }
    }

    #[inline]
    fn to_le_bytes(self) -> Self::BytesArray {
        #[cfg(target_endian = "little")]
        { self.to_ne_bytes() }
        #[cfg(target_endian = "big")]
        { unsafe{ mem::transmute(self.to_array().map(u64::to_le)) } }
    }

    #[inline]
    fn from_ne_bytes(bytes: Self::BytesArray) -> Self {
        Self::from_array(unsafe{ mem::transmute(bytes) })
    }

    #[inline]
    fn from_le_bytes(bytes: Self::BytesArray) -> Self {
        #[cfg(target_endian = "little")]
        { Self::from_ne_bytes(bytes) }
        #[cfg(target_endian = "big")]
        { Self::from_array(unsafe{ mem::transmute::<_, [u64; 2]>(bytes) }.map(u64::from_le)) }
    }
}

#[cfg(feature = "simd")]
#[cfg_attr(docsrs, doc(cfg(feature = "simd")))]
impl BitBlock for wide::u64x4{
    const SIZE_POT_EXPONENT: usize = 8;

    #[inline]
    fn zero() -> Self {
        wide::u64x4::ZERO
    }

    type BitsIter = ArrayBitQueue<u64, 4>;
    #[inline]
    fn into_bits_iter(self) -> Self::BitsIter {
        Self::BitsIter::new(self.to_array())
    }

    #[inline]
    fn as_array(&self) -> &[u64] {
        self.as_array()
    }

    #[inline]
    fn as_array_mut(&mut self) -> &mut [u64] {
        self.as_mut_array()
    }

    type BytesArray = [u8;32];
    #[inline]
    fn to_ne_bytes(self) -> Self::BytesArray {
        unsafe{ mem::transmute(self.to_array()) }
    }

    #[inline]
    fn to_le_bytes(self) -> Self::BytesArray {
        #[cfg(target_endian = "little")]
        { self.to_ne_bytes() }
        #[cfg(target_endian = "big")]
        { unsafe{ mem::transmute(self.to_array().map(u64::to_le)) } }
    }

    #[inline]
    fn from_ne_bytes(bytes: Self::BytesArray) -> Self {
        Self::from_array(unsafe{ mem::transmute(bytes) })
    }

    #[inline]
    fn from_le_bytes(bytes: Self::BytesArray) -> Self {
        #[cfg(target_endian = "little")]
        { Self::from_ne_bytes(bytes) }
        #[cfg(target_endian = "big")]
        { Self::from_array(unsafe{ mem::transmute::<_, [u64; 4]>(bytes) }.map(u64::from_le)) }
    }
}

#[cfg(feature = "simd")]
#[cfg_attr(docsrs, doc(cfg(feature = "simd")))]
impl BitBlock for wide::u64x8{
    const SIZE_POT_EXPONENT: usize = 9;

    #[inline]
    fn zero() -> Self {
        wide::u64x8::ZERO
    }

    type BitsIter = ArrayBitQueue<u64, 8>;

    #[inline]
    fn into_bits_iter(self) -> Self::BitsIter {
        Self::BitsIter::new(self.to_array())
    }

    #[inline]
    fn as_array(&self) -> &[u64] {
        self.as_array()
    }

    #[inline]
    fn as_array_mut(&mut self) -> &mut [u64] {
        self.as_mut_array()
    }

    type BytesArray = [u8;64];

    #[inline]
    fn to_ne_bytes(self) -> Self::BytesArray {
        unsafe{ mem::transmute(self.to_array()) }
    }

    #[inline]
    fn to_le_bytes(self) -> Self::BytesArray {
        #[cfg(target_endian = "little")]
        { self.to_ne_bytes() }
        #[cfg(target_endian = "big")]
        { unsafe{ mem::transmute(self.to_array().map(u64::to_le)) } }
    }

    #[inline]
    fn from_ne_bytes(bytes: Self::BytesArray) -> Self {
        Self::from_array(unsafe{ mem::transmute(bytes) })
    }

    #[inline]
    fn from_le_bytes(bytes: Self::BytesArray) -> Self {
        #[cfg(target_endian = "little")]
        { Self::from_ne_bytes(bytes) }
        #[cfg(target_endian = "big")]
        { Self::from_array(unsafe{ mem::transmute::<_, [u64; 8]>(bytes) }.map(u64::from_le)) }
    }
}

use core::mem;
use core::mem::{ManuallyDrop, size_of};
use core::ops::ControlFlow;

use crate::bit_utils::{one_bits_iter, OneBitsIter, self};
use crate::Primitive;

/// Return 0 if n > BITS
#[inline]
fn saturating_shl<P: Primitive>(p: P, n: usize) -> P {
    let bits = size_of::<P>() * 8;
    if n >= bits{
        P::ZERO
    } else {
        p << n
    }
}

#[inline]
fn trailing_zeroes<P: Primitive>(bit_block_iter: &OneBitsIter<P>) -> usize{
    let block: &P = unsafe{
        mem::transmute(bit_block_iter)
    };
    block.trailing_zeros() as usize
}

/*#[inline]
fn is_empty<P: Primitive>(bit_block_iter: &OneBitsIter<P>) -> bool{
    let block: &P = unsafe{
        mem::transmute(bit_block_iter)
    };
    block.is_zero()
}*/

/// Queue of 1 bits.
/// 
/// Pop first set bit on iteration. "Consumed" bit replaced with zero.
#[allow(dead_code)]     // not a public interface, not everything in use.
pub trait BitQueue: Iterator<Item = usize> + Clone {
    /// All bits 0. Iterator returns None.
    fn empty() -> Self;

    /// All bits 1.
    fn filled() -> Self;

    /* /// Remove first n bits. (Set 0)
    /// 
    /// # Safety
    /// 
    /// n is not checked.
    unsafe fn zero_first_n_unchecked(&mut self, n: usize); */

    /// Remove first n bits. (Set 0)
    /// 
    /// If n >= BitQueue len - make it empty.
    fn zero_first_n(&mut self, n: usize);

    /// Current index. Equals len - if iteration finished.
    fn current(&self) -> usize;

    fn traverse<F, B>(self, f: F) -> ControlFlow<B>
    where
        F: FnMut(usize) -> ControlFlow<B>;
    
/*    // TODO: remove ?
    fn is_empty(&self) -> bool;*/
}

/// [BitQueue] for [Primitive].
#[derive(Clone)]
pub struct PrimitiveBitQueue<P>{
    bit_block_iter: OneBitsIter<P>
}

impl<P> PrimitiveBitQueue<P>{
    #[inline]
    pub fn new(value: P) -> Self {
        Self{
            bit_block_iter: one_bits_iter(value)
        }
    }
}

impl<P> BitQueue for PrimitiveBitQueue<P>
where
    P: Primitive
{
    #[inline]
    fn empty() -> Self {
        Self::new(P::ZERO)
    }

    #[inline]
    fn filled() -> Self {
        Self::new(P::MAX)
    }

    /* #[inline]
    unsafe fn zero_first_n_unchecked(&mut self, n: usize) {
        zero_first_n(&mut self.bit_block_iter, n);
    } */

    #[inline]
    fn zero_first_n(&mut self, n: usize) {
        let block: &mut P = unsafe{
            mem::transmute(&mut self.bit_block_iter)
        };
        let mask = saturating_shl(P::MAX, n);
        *block &= mask;
    }

    #[inline]
    fn current(&self) -> usize {
        trailing_zeroes(&self.bit_block_iter)
    }

    #[inline]
    fn traverse<F, B>(self, f: F) -> ControlFlow<B> 
    where
        F: FnMut(usize) -> ControlFlow<B> 
    {
        let block: P = unsafe{
            mem::transmute_copy(&self.bit_block_iter)
        };
        bit_utils::traverse_one_bits(block, f)
    }

    /*fn is_empty(&self) -> bool {
        is_empty(&self.bit_block_iter)
    }*/
}


impl<P> Iterator for PrimitiveBitQueue<P>
where
    P: Primitive
{
    type Item = usize;

    #[inline]
    fn next(&mut self) -> Option<Self::Item> {
        self.bit_block_iter.next()
    }

    #[inline]
    fn count(self) -> usize {
        self.bit_block_iter.len()
    }

    #[inline]
    fn fold<B, F>(self, init: B, mut f: F) -> B
    where
        F: FnMut(B, Self::Item) -> B,
    {
        let mut acc = Some(init);
        let _ = self.traverse(|i| -> ControlFlow<()> {
            if let Some(v) = acc.take() {
                acc = Some(f(v, i));
            }
            ControlFlow::Continue(())
        });
        acc.unwrap()
    }
}

/// [BitQueue] for array of [Primitive]s.
#[derive(Clone)]
pub struct ArrayBitQueue<P, const N: usize>{
    /// first element - always active one. 
    /// (copy of bit_block_iters[bit_block_index]).
    bit_block_iters: [OneBitsIter<P>; N],
    bit_block_index: usize,
}

impl<P, const N: usize> ArrayBitQueue<P, N>
where
    P: Primitive
{
    #[inline]
    pub fn new(array: [P;N]) -> Self{
        Self{
            bit_block_iters: unsafe{
                // transmute is safe since OneBitsIter<P> transparent to P.
                // Should be just mem::transmute(array).
                mem::transmute_copy(&ManuallyDrop::new(array))
            },
            bit_block_index: 0,
        }
    }
}

impl<P, const N: usize> BitQueue for ArrayBitQueue<P, N>
where
    P: Primitive
{
    #[inline]
    fn empty() -> Self {
        Self{
            bit_block_iters: [one_bits_iter(P::ZERO); N],
            bit_block_index: N-1,
        }
    }

    #[inline]
    fn filled() -> Self {
        Self::new([P::MAX; N])
    }

/*     #[inline]
    unsafe fn zero_first_n_unchecked(&mut self, n: usize) {
        let element_index = n / (size_of::<P>() * 8); // compile-time math optimization
        let bit_index     = n % (size_of::<P>() * 8); // compile-time math optimization

        // Fill all first elements with 0
        for i in 0..element_index{
            *self.bit_block_iters.get_unchecked_mut(i) = one_bits_iter(P::zero());
        }
        
        // Mask out last one
        zero_first_n(&mut self.bit_block_iters.get_unchecked_mut(element_index), bit_index);
    } */

    #[inline]
    fn zero_first_n(&mut self, n: usize) {
        let element_index = n / (size_of::<P>() * 8); // compile-time math optimization
        
        // clamp to empty
        if element_index >= N {
            //*self = Self::empty(); 
            self.bit_block_iters[0] = one_bits_iter(P::ZERO);
            self.bit_block_index = N-1;
            return;
        }
        
        // are we ahead of n block-wise? 
        if element_index < self.bit_block_index {
            return;
        }



/*        // 2.0
        unsafe {
            self.bit_block_index = element_index;
            
            let active_block_iter = unsafe {
                self.bit_block_iters.get_unchecked_mut(element_index)
            };
            
            // Mask out block                        
            let bit_index = n % (size_of::<P>() * 8); // compile-time math optimization
            unsafe /* zero_first_n */ {
                let block: &mut P = mem::transmute(active_block_iter);
                *block &= P::max_value() << bit_index;            
            }
            
            // copy to active
            self.bit_block_iters[0] = *active_block_iter;
            
            return;
        }*/
        
        
        // update active block
        if element_index != self.bit_block_index {
            self.bit_block_index = element_index;
            self.bit_block_iters[0] = unsafe {
                *self.bit_block_iters.get_unchecked_mut(element_index)
            };
        }

        // Mask out active block                        
        let bit_index = n % (size_of::<P>() * 8); // compile-time math optimization
        unsafe /* zero_first_n */ {
            let active_block_iter = &mut self.bit_block_iters[0];
            let block: &mut P = mem::transmute(active_block_iter);
            *block &= P::MAX << bit_index;            
        }
    }

    #[inline]
    fn current(&self) -> usize {
        let active_block_iter = &self.bit_block_iters[0];
        self.bit_block_index * size_of::<P>() * 8 + trailing_zeroes(active_block_iter)
    }

    #[inline]
    fn traverse<F, B>(mut self, mut f: F) -> ControlFlow<B>
    where
        F: FnMut(usize) -> ControlFlow<B>
    {
        // This is faster, then iterating active value, then the rest ones
        unsafe{
            // copy active back to its place.
            // compiler should optimize away this for newly constructed BitQueue.
            *self.bit_block_iters.get_unchecked_mut(self.bit_block_index) = self.bit_block_iters[0];
            
            let slice: &[P] = core::slice::from_raw_parts(
                // cast is safe because OneBitsIter<P> transmutable to P.
                self.bit_block_iters.as_ptr().add(self.bit_block_index).cast(),
                N - self.bit_block_index
            );
            
            let start_index = self.bit_block_index*size_of::<P>()*8;
            bit_utils::traverse_array_one_bits( slice, |i|f(start_index + i))
        }
    }


/*    #[inline]
    fn is_empty(&self) -> bool {
        let active_block_iter = &self.bit_block_iters[0];
        is_empty(active_block_iter)
    }*/
}

impl<P, const N: usize> Iterator for ArrayBitQueue<P, N>
where
    P: Primitive
{
    type Item = usize;

    #[inline]
    fn next(&mut self) -> Option<Self::Item> {
        loop {
            if let Some(index) = self.bit_block_iters[0].next() {
                return Some(self.bit_block_index * size_of::<P>() * 8 + index);
            }
            if self.bit_block_index == N-1 {
                return None;
            }
            self.bit_block_index += 1;

            self.bit_block_iters[0] = unsafe {
                *self.bit_block_iters.get_unchecked_mut(self.bit_block_index)
            };
        }
    }

    #[inline]
    fn for_each<F>(self, mut f: F)
    where
        F: FnMut(usize)
    {
        let _  = self.traverse(|i| -> ControlFlow<()> {
            f(i);
            ControlFlow::Continue(())
        });
    }

    #[inline]
    fn count(self) -> usize {
        // Do not skip passed bit_blocks - they are nullated.
        // Just go in one unrolled loop unconditionally - bitcount is super cheap.
        let mut sum = self.bit_block_iters[0].len();
        for i in 1..N {
            sum += 
                // # SAFETY: get_unchecked - just to make sure compiler will not have any second thoughts.
                unsafe{ self.bit_block_iters.get_unchecked(i) }
                .len();
        }
        sum
    }

    #[inline]
    fn fold<B, F>(self, init: B, mut f: F) -> B
    where
        F: FnMut(B, Self::Item) -> B,
    {
        let mut acc = Some(init);
        let _ = self.traverse(|i| -> ControlFlow<()> {
            if let Some(v) = acc.take() {
                acc = Some(f(v, i));
            }
            ControlFlow::Continue(())
        });
        acc.unwrap()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use alloc::vec::Vec;

    fn assert_queue_fold_matches<Q: BitQueue>(q: &Q) {
        let mut drained = Vec::new();
        for i in q.clone() {
            drained.push(i);
        }

        let folded_vec = q.clone().fold(Vec::new(), |mut acc, i| {
            acc.push(i);
            acc
        });
        assert_eq!(folded_vec, drained);

        let expected_hash = drained
            .iter()
            .fold(0usize, |acc, &i| acc.wrapping_mul(131).wrapping_add(i + 1));
        let folded_hash = q
            .clone()
            .fold(0usize, |acc, i| acc.wrapping_mul(131).wrapping_add(i + 1));
        assert_eq!(folded_hash, expected_hash);

        let mut for_each_vec = Vec::new();
        q.clone().for_each(|i| for_each_vec.push(i));
        assert_eq!(for_each_vec, drained);
    }

    #[test]
    fn primitive_bit_queue_fold_partial_and_mixed_iteration() {
        let masks: &[u64] = &[
            0,
            1,
            1 << 63,
            (1 << 0) | (1 << 31) | (1 << 63),
            0x0123_4567_89ab_cdef,
            u64::MAX,
        ];

        for &mask in masks {
            let mut q = PrimitiveBitQueue::new(mask);
            assert_queue_fold_matches(&q);
            for _ in 0..=66 {
                let _ = q.next();
                assert_queue_fold_matches(&q);
            }

            // Mixed next() and zero_first_n()
            for skip in [0usize, 1, 7, 31, 32, 63, 64, 65, 128] {
                let mut q = PrimitiveBitQueue::new(mask);
                let _ = q.next();
                q.zero_first_n(skip);
                assert_queue_fold_matches(&q);
                let _ = q.next();
                q.zero_first_n(skip / 2);
                assert_queue_fold_matches(&q);
                let _ = q.next();
                assert_queue_fold_matches(&q);
            }
        }

        assert_queue_fold_matches(&PrimitiveBitQueue::<u64>::empty());
        assert_queue_fold_matches(&PrimitiveBitQueue::<u64>::filled());
    }

    fn check_array_bit_queue_fold<const N: usize>(arrays: &[[u64; N]]) {
        assert_queue_fold_matches(&ArrayBitQueue::<u64, N>::empty());

        let mut filled = ArrayBitQueue::<u64, N>::filled();
        assert_queue_fold_matches(&filled);
        filled.zero_first_n(N * 64 - 3);
        assert_queue_fold_matches(&filled);
        while filled.next().is_some() {
            assert_queue_fold_matches(&filled);
        }
        assert_eq!(filled.next(), None);
        assert_queue_fold_matches(&filled);

        for array in arrays {
            let mut q = ArrayBitQueue::new(*array);
            assert_queue_fold_matches(&q);

            // Step through every single element and past the end
            loop {
                let item = q.next();
                assert_queue_fold_matches(&q);
                if item.is_none() {
                    break;
                }
            }
            // Extra next() after exhaustion must keep range valid
            assert_eq!(q.next(), None);
            assert_queue_fold_matches(&q);

            // Mixed next() + zero_first_n() across word boundaries, behind current word,
            // within current word, at last word, and past end.
            let total_bits = N * 64;
            let mut cut_points = Vec::new();
            for w in 0..=N {
                let base = w * 64;
                if base > 0 {
                    cut_points.push(base - 1);
                }
                cut_points.push(base);
                cut_points.push(base + 1);
                cut_points.push(base + 37);
            }
            cut_points.push(total_bits + 128);

            for &cut1 in &cut_points {
                let mut q = ArrayBitQueue::new(*array);
                let _ = q.next();
                let _ = q.next();
                q.zero_first_n(cut1);
                assert_queue_fold_matches(&q);

                let _ = q.next();
                assert_queue_fold_matches(&q);

                // Calling zero_first_n with an earlier index must not corrupt active state
                q.zero_first_n(0);
                assert_queue_fold_matches(&q);
                q.zero_first_n(cut1);
                assert_queue_fold_matches(&q);

                // Advance to near/past end
                q.zero_first_n(cut1.saturating_add(65));
                assert_queue_fold_matches(&q);
                let _ = q.next();
                assert_queue_fold_matches(&q);
            }
        }
    }

    #[test]
    fn array_bit_queue_fold_partial_and_mixed_iteration() {
        check_array_bit_queue_fold::<2>(&[
            [0, 0],
            [1, 0],
            [0, 1 << 63],
            [(1 << 0) | (1 << 63), (1 << 0) | (1 << 63)],
            [0x0f0f_0001_8000_0003, 0x8000_0010_0000_00f0],
        ]);
        check_array_bit_queue_fold::<4>(&[
            [0, 0, 0, 0],
            [1, 0, 0, 0],
            [0, 0, 0, 1 << 63],
            [0, 0x5500_0000_0000_0001, 0, 0x8000_0000_0000_0003],
            [0x101, 0x8000_0000_0000_0001, 0x00ff, 0xf000_0000_0000_0000],
        ]);
        check_array_bit_queue_fold::<8>(&[
            [0; 8],
            [1, 0, 0, 0, 0, 0, 0, 1 << 63],
            [0, 0, 0x3, 0, 0x8000_0000_0000_0001, 0, 0, 0x5],
            [
                0x11,
                0x22,
                0x44,
                0x88,
                0x100,
                0x200,
                0x400,
                0x8000_0000_0000_0000,
            ],
        ]);
    }
}
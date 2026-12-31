// BAE patch: this file is new.

use std::convert::TryInto;

use half::f16;

/// A value for each of the half floats, by its bits.
pub(crate) type HalfTable = [u16; 1 << 16];

/// `of` every half float. On the heap: as a static of its own a table that is
/// filled later is 128 KiB of nothing in the program.
pub(crate) fn half_table(of: impl Fn(f16) -> f16) -> Box<HalfTable> {
    let values: Box<[u16]> = (0..=u16::MAX)
        .map(|bits| of(f16::from_bits(bits)).to_bits())
        .collect();
    values.try_into().expect("one value for each")
}

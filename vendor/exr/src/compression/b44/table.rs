// BAE patch: upstream keeps both tables as constants, 128 KiB each. Here each is
// computed when the first block needs it; `the_tables_are_openexrs` compares
// them with OpenEXR's:
// https://github.com/AcademySoftwareFoundation/openexr/blob/main/src/lib/OpenEXR/b44ExpLogTable.h

use std::sync::OnceLock;

use half::f16;

use crate::compression::half_table::{half_table, HalfTable};

/// exp(x / 8) for every half float: what a perceptually linear channel is
/// stored by.
#[inline]
pub(super) fn exp_table() -> &'static HalfTable {
    static TABLE: OnceLock<Box<HalfTable>> = OnceLock::new();
    TABLE.get_or_init(|| half_table(exp))
}

/// 8 * ln(x) for every half float, the way back.
#[inline]
pub(super) fn log_table() -> &'static HalfTable {
    static TABLE: OnceLock<Box<HalfTable>> = OnceLock::new();
    TABLE.get_or_init(|| half_table(log))
}

fn exp(x: f16) -> f16 {
    let x = x.to_f64();
    if !x.is_finite() {
        f16::ZERO
    } else if x >= 8.0 * f16::MAX.to_f64().ln() {
        f16::MAX
    } else {
        // (By way of a 32-bit float, as OpenEXR made them.)
        f16::from_f32((x / 8.0).exp() as f32)
    }
}

fn log(x: f16) -> f16 {
    let x = x.to_f64();
    if !x.is_finite() || x < 0.0 {
        f16::ZERO
    } else {
        f16::from_f32((8.0 * x.ln()) as f32)
    }
}

#[cfg(test)]
mod test {
    use super::*;

    /// FNV-1a of the values, low byte first.
    fn fingerprint(table: &HalfTable) -> u64 {
        let bytes = table.iter().flat_map(|value| value.to_le_bytes());
        bytes.fold(0xcbf2_9ce4_8422_2325, |hash, byte| {
            (hash ^ u64::from(byte)).wrapping_mul(0x0100_0000_01b3)
        })
    }

    #[test]
    fn the_tables_are_openexrs() {
        assert_eq!(fingerprint(exp_table()), 0x5858_8450_1083_edaa);
        assert_eq!(fingerprint(log_table()), 0xaac7_f809_1c32_c25f);
    }

    #[test]
    fn a_table_is_made_once_whoever_asks() {
        let start = std::sync::Barrier::new(16);
        let seen: Vec<_> = std::thread::scope(|scope| {
            let ask = || {
                start.wait();
                let (exp, log) = (exp_table(), log_table());
                (exp.as_ptr() as usize, log.as_ptr() as usize, fingerprint(exp), fingerprint(log))
            };
            let threads: Vec<_> = (0..16).map(|_| scope.spawn(ask)).collect();
            threads.into_iter().map(|t| t.join().unwrap()).collect()
        });
        assert!(seen.iter().all(|one| *one == seen[0]));
        assert_eq!((seen[0].2, seen[0].3), (0x5858_8450_1083_edaa, 0xaac7_f809_1c32_c25f));
    }
}

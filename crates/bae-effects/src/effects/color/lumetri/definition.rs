use crate::catalog::DefBuilder;
use bae_model::EffectDef;

const SHOWN_BLANK: [u32; 4] = [17, 18, 75, 77];

pub(super) fn definition() -> (EffectDef, Vec<(u32, String)>) {
    let (mut def, names) = DefBuilder::stored("ADBE Lumetri").build();
    for p in &mut def.params {
        if p.id >= 1000 {
            // Values the custom controls edit (no rows of their own).
            p.match_name = None;
            p.flags.hidden = true;
            continue;
        }
        p.flags.cannot_animate = !matches!(p.id,7..=8 | 11..=16 | 20 | 26 | 28..=33 |
            47 | 51..=54 | 63..=66 | 73 | 81..=82 | 85..=90 | 97 | 121 | 123);
        p.flags.cannot_time_vary = p.flags.cannot_animate;
        // What AE 26's panel shows: the HDR controls, the duplicate LUT and
        // Look indices, the color space and the backing payloads stay
        // addressable for import but have no row. Split Toning, Wheels, HSL
        // Sliders and the correction Color Wheels are drawn by their own
        // controls; the reset buttons have captions.
        p.flags.hidden = matches!(
            p.id,
            1 | 4 | 24 | 56..=66 | 93 | 95..=103 | 119..=130
        ) || p.name.trim().is_empty() && !SHOWN_BLANK.contains(&p.id);
        // AE's six sections, the HSL sub-sections, HSL Sliders and the
        // correction Color Wheels start collapsed.
        p.flags.collapsed = matches!(p.id, 2 | 22 | 36 | 45 | 67 | 49 | 69 | 73 | 80 | 84 | 85);
    }
    (def, names)
}

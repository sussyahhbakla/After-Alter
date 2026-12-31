//! The rule for what others write (`bae_plugin`'s `loops`) holds for the effects BAE has in the same
//! form: each of their loops has a limit that is found. One that is too strict for those is too
//! strict for everybody.

use bae_effects::{Implementation, builtins};

/// They end, and nobody else's may be like them.
const OTHERWISE: &[(&str, &str)] = &[
    (
        "ADBE Fractal",
        "a million rounds for a pixel: its `cost` has it drawn in parts",
    ),
    (
        "ADBE Median",
        "from `p - r` to `p + r`, and halves the way to the middle value",
    ),
    ("ADBE PS Median", "the same"),
    ("ADBE Dust & Scratches", "the same"),
    ("CS LineSweep", "the lines a pixel touches, wherever it is"),
    (
        "ADBE Lens Flare",
        "a round takes one of 64 bits away until there is none",
    ),
];

#[test]
fn every_loop_has_a_limit_that_is_found() {
    let (mut effects, mut faults) = (0, String::new());
    for builtin in builtins() {
        if let Implementation::Declarative(effect) = &builtin.implementation {
            effects += 1;
            let found = effect.check_loops();
            let otherwise = OTHERWISE
                .iter()
                .any(|(id, _)| *id == builtin.info.match_name);
            assert!(
                !otherwise || !found.is_empty(),
                "it is like the others by now"
            );
            for fault in found.iter().filter(|_| !otherwise) {
                faults += &format!("{}: {fault}\n", builtin.info.match_name);
            }
        }
    }
    assert!(effects > 30, "{effects}");
    assert!(faults.is_empty(), "of {effects} effects:\n{faults}");
}

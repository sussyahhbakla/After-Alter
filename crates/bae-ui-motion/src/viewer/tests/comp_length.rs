//! The window with a comp that gets shorter.

use super::*;
use bae_model::Time;

/// The playhead goes to the last frame, stays there when the comp is longer again, and the comp
/// around it stays where it is (AE 26.2.1).
#[test]
fn the_playhead_stays_inside_a_comp_that_gets_shorter() {
    let mut h = H::new();
    let long = |h: &mut H, seconds: f64| {
        let duration = Time::from_seconds(seconds);
        let params = json!({"comp": h.comp, "duration": duration});
        h.run("comp.set_settings", params);
        h.frame(Vec::new(), Modifiers::NONE);
        h.session().lock().time(&h.comp)
    };
    let info = query::comp_info(&h.stage, &h.comp).unwrap();
    h.session().lock().set_time(&info, Time::from_seconds(4.0));
    assert_eq!(long(&mut h, 5.0), Time::from_seconds(4.0));
    let last = Time::from_seconds(2.0) - info.frame_duration();
    assert_eq!(long(&mut h, 2.0), last);
    assert_eq!(long(&mut h, 5.0), last);
}

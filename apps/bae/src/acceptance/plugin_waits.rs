//! A plug-in that waits for the user is said over Home, too: that is what shows after the start,
//! when the plug-ins are read.

use super::*;
use crate::plugin_waits::{DISMISS, Dismissed, SHOW, notice, notice_with_dismiss};

#[test]
fn a_plugin_that_waits_is_said_over_home() {
    let waiting = bae_aex::windows::Waiting {
        plugin: "folder/Some Glow.aex".into(),
        says: "Enter your licence".into(),
        asks: true,
    };
    for home in [true, false] {
        let mut h = gui();
        if home {
            h.state_mut().workspace.start_without_project();
        }
        settle(&mut h);
        assert_eq!(find_text(&h, "Welcome to BAE").is_some(), home);
        let (text, action) = notice(&waiting);
        let (link, status) = (action.label.clone(), &mut h.state_mut().status);
        status.say(text.clone());
        (status.notice_action, status.notice_stays) = (Some(action), true);
        settle(&mut h);
        assert_eq!(find_texts(&h, |t| t == text).len(), 1, "home {home}");
        h.state_mut().dispatched.clear();
        let at = find_text(&h, &link).expect("the link").center();
        click_at(&mut h, at);
        settle(&mut h);
        let dispatched = &h.state().dispatched;
        assert_eq!(dispatched.len(), 1, "home {home}: {dispatched:?}");
        assert_eq!(dispatched[0].id, SHOW);
        assert_eq!(dispatched[0].params["plugin"], "folder/Some Glow.aex");
        assert_eq!(find_text(&h, "Welcome to BAE").is_some(), home);
    }
}

#[test]
fn a_plugin_waiting_notice_can_be_dismissed() {
    let waiting = bae_aex::windows::Waiting {
        plugin: "folder/Some Glow.aex".into(),
        says: "Enter your licence".into(),
        asks: true,
    };
    for home in [true, false] {
        let mut h = gui();
        if home {
            h.state_mut().workspace.start_without_project();
        }
        settle(&mut h);
        let (text, action, dismiss) = notice_with_dismiss(&waiting);
        let close_label = dismiss.label.clone();
        assert!(
            !h.state_mut()
                .status
                .say_waiting(Some((text.clone(), action, dismiss)))
        );
        settle(&mut h);
        assert_eq!(find_texts(&h, |t| t == text).len(), 1, "home {home}");
        h.state_mut().dispatched.clear();
        let at = find_text(&h, &close_label).expect("close link").center();
        click_at(&mut h, at);
        settle(&mut h);
        let dispatched = &h.state().dispatched;
        assert_eq!(dispatched.len(), 1, "home {home}: {dispatched:?}");
        assert_eq!(dispatched[0].id, DISMISS);
        assert_eq!(dispatched[0].params["plugin"], "folder/Some Glow.aex");
        assert_eq!(dispatched[0].params["says"], "Enter your licence");

        // Simulating Shell handling DISMISS clears the corner and keeps it closed on re-poll.
        let mut dismissed = Dismissed::default();
        dismissed.dismiss(waiting.plugin.clone(), waiting.says.clone());
        let next = dismissed
            .first(std::slice::from_ref(&waiting))
            .map(notice_with_dismiss);
        assert!(!h.state_mut().status.say_waiting(next));
        settle(&mut h);
        assert!(
            find_texts(&h, |t| t == text).is_empty(),
            "dismissed waiting notice must stay hidden (home {home})"
        );
    }
}

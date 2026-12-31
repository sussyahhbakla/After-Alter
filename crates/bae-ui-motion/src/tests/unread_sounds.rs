//! A movie whose sound cannot be read: the user hears of it when it comes and when it is
//! used, not each time it plays.

use super::Harness;
use crate::footage_status::FootageStatus;
use crate::import::Decoder;
use bae_media::UnreadSound;
use bae_model::PrimType;
use serde_json::json;

/// What is said in the corner.
fn said(decoder: &mut Decoder, h: &Harness) -> Vec<String> {
    let id = bae_ui::PanelId::new("dialog");
    let mut requests = bae_ui::PanelRequests::default();
    let (stage, author, resources) = (&h.stage, &h.author, &h.resources);
    let mut cx = bae_ui::PanelContext::new(&id, "", stage, author, resources, &mut requests);
    decoder.tell(&h.ctx, &mut cx);
    let notices = requests.invocations.iter();
    notices.map(|i| i.params["text"].to_string()).collect()
}

/// Once when it is there, in the window that offers the decoder where that helps, else in
/// the corner; once more when a comp has it.
#[test]
fn a_sound_that_cannot_be_read_is_said_when_it_comes_and_when_it_is_used() {
    for needs_component in [true, false] {
        if needs_component && bae_media::component::installed() {
            continue;
        }
        let mut h = Harness::new();
        let folder = tempfile::tempdir().unwrap();
        let film = folder.path().join("film.mp4");
        std::fs::write(&film, b"a movie").unwrap();
        h.run("item.import", json!({"files": [{"path": film}]}));
        let item = h.stage.prims_of(&PrimType::ASSET)[0].clone();
        let sound = UnreadSound {
            kind: "Dolby Digital (AC-3)",
            needs_component,
        };
        let status = FootageStatus::shared(&h.ctx);
        status.pretend_silent(item.clone(), film, sound);
        assert_eq!(status.latest().unread_sound(&item), Some(&sound));

        let mut decoder = Decoder::default();
        let dialog = decoder.next(&h.ctx);
        let line = "film.mp4: Dolby Digital (AC-3)".to_owned();
        let expected = needs_component.then(|| vec![line]);
        assert_eq!(dialog.map(|d| d.lines().to_vec()), expected);
        assert!(decoder.next(&h.ctx).is_none());

        let first = said(&mut decoder, &h);
        assert_eq!(first.len(), usize::from(!needs_component), "{first:?}");
        assert!(said(&mut decoder, &h).is_empty());
        let comp = h.run("comp.create", json!({"name": "A"}))["path"].clone();
        let layer = json!({"comp": comp, "kind": "footage", "source": item});
        h.run("layer.create", layer);
        let used = said(&mut decoder, &h);
        assert_eq!(used.len(), 1, "{used:?}");
        assert!(used[0].contains("(AC-3)"), "{used:?}");
        h.run("comp.create", json!({"name": "B"}));
        assert!(said(&mut decoder, &h).is_empty());
    }
}

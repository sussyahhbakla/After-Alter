//! Files have other names on Linux and in Wine: `/home/me/a.aex` is `Z:\home\me\a.aex` there.
//! A runner in Wine changes every path in a message as soon as it has read it, so that
//! plug-ins only see those of Windows, and gives its own back as BAE has them (`wine.rs` of
//! the runner). Where the paths are in the messages is here, beside the protocol.

use std::path::PathBuf;

use crate::general::{Answer, Question};
use crate::ipc::{CompInfo, CompLayer, FrameContext, Request};

/// Tells a runner in Wine that BAE is a program of Linux: what the drives are there, as JSON
/// (`{"c": "/home/me/.local/share/bae/wine/drive_c", "z": "/"}`).
pub const DRIVES_ENV: &str = "BAE_AEX_DRIVES";

/// Another name for a file; `None`: it keeps the one it has.
pub type Rename<'a> = &'a dyn Fn(&str) -> Option<String>;

/// Every path in `request`, by `to`.
pub fn of_request(request: &mut Request, to: Rename<'_>) {
    match request {
        Request::Describe { plugin }
        | Request::Load { plugin, .. }
        | Request::Stay { plugin, .. } => file(plugin, to),
        Request::Dialog { plugin, dialog, .. } => {
            file(plugin, to);
            of_layers(&mut dialog.comp, to);
            of_context(&mut dialog.context, to);
        }
        Request::Render { comp, context, .. } | Request::Bounds { comp, context, .. } => {
            of_layers(comp.layers.iter_mut().flatten(), to);
            of_context(context, to);
        }
        Request::Idle { active_comp, .. } => of_comp(active_comp.as_mut(), to),
        Request::Now(now) => of_comp(now.active_comp.as_mut(), to),
        Request::Answer(Answer::Plugin(Some(plugin))) => file(plugin, to),
        Request::Answer(_)
        | Request::DialogPixels { .. }
        | Request::Command(_)
        | Request::ScriptDone { .. }
        | Request::Picked(_)
        | Request::SoundIs(_)
        | Request::Forget { .. }
        | Request::Unmap => {}
    }
}

/// Every path in what a plug-in asks, by `to`.
pub fn of_question(question: &mut Question, to: Rename<'_>) {
    match question {
        Question::WhoOffers { from, not, .. } => {
            file(from, to);
            not.iter_mut().for_each(|not| file(not, to));
        }
        Question::Offered | Question::Effects { .. } => {}
    }
}

fn of_context(context: &mut FrameContext, to: Rename<'_>) {
    of_comp(context.comp.as_mut(), to);
    let beside = context.beside.iter_mut();
    for (plugin, _) in beside.filter_map(|effect| effect.plugin.as_mut()) {
        file(plugin, to);
    }
    if let Some(ocio) = &mut context.ocio {
        text(&mut ocio.configuration, to);
        ocio.file.iter_mut().for_each(|of| file(of, to));
    }
    for moment in &mut context.moments {
        of_layers(&mut moment.layers, to);
    }
}

fn of_comp(comp: Option<&mut CompInfo>, to: Rename<'_>) {
    if let Some(project) = comp.and_then(|comp| comp.project.as_mut()) {
        text(project, to);
    }
}

fn of_layers<'a>(layers: impl IntoIterator<Item = &'a mut CompLayer>, to: Rename<'_>) {
    for layer in layers {
        let source = layer.facts.as_mut().and_then(|facts| facts.source.as_mut());
        if let Some(footage) = source.and_then(|source| source.footage.as_mut()) {
            text(&mut footage.file, to);
        }
        if let Some(nested) = &mut layer.nested {
            of_comp(Some(&mut nested.info), to);
            of_layers(&mut nested.layers, to);
        }
    }
}

fn text(path: &mut String, to: Rename<'_>) {
    if let Some(name) = to(path) {
        *path = name;
    }
}

fn file(path: &mut PathBuf, to: Rename<'_>) {
    if let Some(name) = path.to_str().and_then(to) {
        *path = name.into();
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ipc::*;
    use crate::layers::ListTold;

    const HERE: &str = "/home/me/";

    fn a_file(name: &str) -> String {
        format!("{HERE}{name}")
    }

    fn comp() -> CompInfo {
        CompInfo {
            project: Some(a_file("p.bae")),
            ..Default::default()
        }
    }

    fn layer(nested: Option<NestedComp>) -> CompLayer {
        let plain = serde_json::json!({
            "id": 1, "start": 0.0, "in_point": 0.0, "out_point": 1.0, "stretch": 1.0,
            "adjustment": false, "three_d": false, "kind": "Av", "to_world": null, "effects": [],
        });
        CompLayer {
            facts: Some(LayerFacts {
                source: Some(SourceItem {
                    footage: Some(Footage {
                        file: a_file("f.mov"),
                        ..Default::default()
                    }),
                    ..Default::default()
                }),
                ..Default::default()
            }),
            nested,
            ..serde_json::from_value(plain).unwrap()
        }
    }

    fn layers() -> Vec<CompLayer> {
        let nested = NestedComp {
            info: comp(),
            time: 0.0,
            layers: vec![layer(None)],
        };
        vec![layer(Some(nested))]
    }

    fn context() -> FrameContext {
        FrameContext {
            comp: Some(comp()),
            beside: vec![BesideEffect {
                plugin: Some((a_file("b.aex").into(), 0)),
                ..Default::default()
            }],
            ocio: Some(OcioNames {
                configuration: a_file("c.ocio"),
                file: Some(a_file("c.ocio").into()),
                ..Default::default()
            }),
            moments: vec![Moment {
                time: 1.0,
                layers: layers(),
                masks: Vec::new(),
            }],
            ..Default::default()
        }
    }

    /// `request` as the runner reads it.
    fn changed(mut request: Request) -> String {
        let before = serde_json::to_string(&request).unwrap();
        assert!(before.contains(HERE), "{before}");
        of_request(&mut request, &|path| {
            let name = path.strip_prefix(HERE)?;
            Some(format!(r"Z:\home\me\{name}"))
        });
        serde_json::to_string(&request).unwrap()
    }

    /// No message has a path of Linux left in it.
    #[test]
    fn every_path_in_a_message_is_changed() {
        let plugin = || PathBuf::from(a_file("a.aex"));
        let list = || ListTold {
            id: 1,
            layers: Some(layers()),
        };
        let at = FrameTime {
            time: 0,
            step: 1,
            scale: 25,
        };
        let layer = LayerInfo {
            start: 0.0,
            in_point: 0.0,
            out_point: 1.0,
            stretch: 1.0,
            draft: false,
            pixel_aspect: 1.0,
            duration: 1.0,
            adjustment: false,
            three_d: false,
            solid: false,
            bounds: [0.0; 4],
            comp_background: [0.0; 3],
            to_world: None,
            kind: LayerKind::Av,
            id: 1,
        };
        let frame = Frame {
            width: 1,
            height: 1,
            origin: [0, 0],
            depth: Depth::Eight,
            scale: 1.0,
            output: Rect::sized(1, 1),
            asked: None,
            layer,
            linear: false,
        };
        let dialog = Dialog {
            action: DialogAction::Update,
            instance: 1,
            owner: 0,
            at,
            layer,
            values: Vec::new(),
            controls: Default::default(),
            comp: layers(),
            context: context(),
        };
        let all = [
            Request::Describe { plugin: plugin() },
            Request::Load {
                plugin: plugin(),
                effect: 0,
            },
            Request::Stay {
                plugin: plugin(),
                owner: 0,
            },
            Request::Dialog {
                plugin: plugin(),
                effect: 0,
                dialog: Box::new(dialog),
            },
            Request::Render {
                instance: 1,
                at,
                values: Vec::new(),
                frame,
                others: Vec::new(),
                shm: None,
                comp: list(),
                context: context(),
            },
            Request::Bounds {
                instance: 1,
                at,
                values: Vec::new(),
                frame,
                comp: list(),
                context: context(),
            },
            Request::Idle {
                active_comp: Some(comp()),
                stamp: 0,
            },
            Request::Now(crate::stay::Now {
                active_comp: Some(comp()),
                ..Default::default()
            }),
            Request::Answer(Answer::Plugin(Some(plugin()))),
        ];
        for request in all {
            let after = changed(request);
            assert!(!after.contains(HERE), "{after}");
            assert!(after.contains(r"Z:\\home\\me\\"), "{after}");
        }
    }

    #[test]
    fn a_question_gets_the_paths_bae_has() {
        let of = |from: &str, not: &str| Question::WhoOffers {
            from: from.into(),
            suite: r"C:\is no path".into(),
            not: Some(not.into()),
        };
        let mut asked = of(r"Z:\a.aex", r"Z:\b.aex");
        of_question(&mut asked, &|path| {
            Some(format!("/{}", path.strip_prefix(r"Z:\")?))
        });
        assert_eq!(asked, of("/a.aex", "/b.aex"));
    }
}

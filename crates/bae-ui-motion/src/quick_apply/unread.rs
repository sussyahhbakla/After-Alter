//! Effects of plug-ins that BAE is still reading. After Effects has read all before its window is
//! there; BAE's is there at once and reads them meanwhile, at the first start for a minute and more.
//! They are found like the others from the beginning, and one that is used is read there and then.

use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, Instant};

use bae_app::{InstalledEffect, InstalledEffects};
use bae_model::PrimPath;

use super::*;
use crate::why;

/// Said when one that is used takes longer than this to read.
const LONG: Duration = Duration::from_millis(600);
/// How often what is new is looked for while plug-ins are read.
const EVERY: Duration = Duration::from_millis(200);

const READING: &str = "Reading the plug-in of {name}...";
const NOT_READ: &str = "The plug-in of this effect could not be loaded. Preferences > Plug-in & Script Folders says why.";

pub(super) const ZH: &[(&str, &str)] = &[
    (READING, "正在读取“{name}”的插件..."),
    (
        NOT_READ,
        "这个效果的插件没能载入。原因在“首选项 > 插件和脚本文件夹”里。",
    ),
];

/// The effects that are still to be read, by what their files say.
pub(super) fn waiting(resources: &Resources) -> Vec<InstalledEffect> {
    let all = resources.get::<InstalledEffects>();
    all.map_or_else(Vec::new, InstalledEffects::waiting)
}

/// Another one when there may be something new to find.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(super) struct Version {
    effects: (u64, u64),
    presets: (usize, usize),
}

impl Version {
    pub fn now(resources: &Resources) -> Self {
        let defs = effects::registries(resources).map_or(0, |r| r.defs.generation());
        let pending = resources.get::<InstalledEffects>();
        let pending = pending.and_then(InstalledEffects::pending);
        // (Each listing makes new lists.)
        let presets = resources.get::<Arc<PresetIndex>>().map(|index| {
            let (users, ae) = (index.entries(), index.ae());
            (Arc::as_ptr(&users).addr(), Arc::as_ptr(&ae).addr())
        });
        Version {
            effects: (defs, pending.map_or(0, |p| p.version())),
            presets: presets.unwrap_or_default(),
        }
    }
}

/// Whether all there is to find is known: the plug-ins' effects, read or not, and the presets.
pub(super) fn all_known(resources: &Resources) -> bool {
    let pending = resources.get::<InstalledEffects>();
    let pending = pending.and_then(InstalledEffects::pending);
    let presets = resources.get::<Arc<PresetIndex>>();
    pending.is_none_or(|p| p.are_known()) && presets.is_none_or(|index| index.is_listed())
}

/// Where an effect goes once its plug-in is read.
struct Reading {
    match_name: String,
    way: Way,
    to: To,
    comp: Option<PrimPath>,
    layers: Vec<PrimPath>,
    begun: Instant,
    /// The user was told that it takes a while.
    said: bool,
    read: Arc<AtomicBool>,
}

/// Those that are used and not there yet.
#[derive(Default)]
pub(super) struct Readings(Mutex<Vec<Reading>>);

impl Readings {
    /// Reads the plug-in of `match_name` before the others, and has the effect put on `layers` then;
    /// `false`: it is not one that waits to be read.
    pub fn begin(
        &self,
        cx: &PanelContext<'_>,
        match_name: &str,
        way: Way,
        to: To,
        layers: &[PrimPath],
    ) -> bool {
        let there = effects::registries(cx.resources).is_some_and(|r| r.def(match_name).is_some());
        let Some(all) = cx.resources.get::<InstalledEffects>().filter(|_| !there) else {
            return false;
        };
        if !all.waiting().iter().any(|e| e.match_name == match_name) {
            return false;
        }
        let read = Arc::new(AtomicBool::new(false));
        let (all, name, done) = (all.clone(), match_name.to_owned(), read.clone());
        let begun = std::thread::Builder::new()
            .name("bae-read-plug-in".into())
            .spawn(move || {
                all.read(&name);
                done.store(true, Ordering::Release);
                bae_gpu::warm_up::request_redraw();
            });
        if begun.is_err() {
            return false;
        }
        self.0.lock().unwrap().push(Reading {
            match_name: match_name.to_owned(),
            way,
            to,
            comp: active_comp(cx),
            layers: layers.to_vec(),
            begun: Instant::now(),
            said: false,
            read,
        });
        true
    }

    #[cfg(test)]
    pub fn is_waited_for(&self, match_name: &str) -> bool {
        let all = self.0.lock().unwrap();
        all.iter().any(|r| r.match_name == match_name)
    }

    /// Those that were read since the last time; whoever waits longer is told.
    fn done(&self, ctx: &egui::Context, cx: &mut PanelContext<'_>) -> Vec<Reading> {
        let mut all = self.0.lock().unwrap();
        if all.is_empty() {
            return Vec::new();
        }
        ctx.request_repaint_after(EVERY);
        let is_read = |r: &mut Reading| r.read.load(Ordering::Acquire);
        let done = all.extract_if(.., is_read).collect();
        for reading in all.iter_mut() {
            if !reading.said && reading.begun.elapsed() > LONG {
                reading.said = true;
                let name = waiting(cx.resources).into_iter();
                let mut name = name.filter(|e| e.match_name == reading.match_name);
                let name = name.next().map_or_else(String::new, |e| e.name);
                let text = tr(READING).replace("{name}", &name);
                cx.invoke_with(bae_ui::action::ids::NOTICE, json!({ "text": text }));
            }
        }
        done
    }
}

fn active_comp(cx: &PanelContext<'_>) -> Option<PrimPath> {
    common::active_comp(cx.stage, &common::session(cx.resources)).map(|c| c.path)
}

impl QuickApply {
    /// Puts on what was used before its plug-in was read, or says why it is not there.
    pub(super) fn put_what_was_read(&self, ctx: &egui::Context, cx: &mut PanelContext<'_>) {
        for reading in self.readings.done(ctx, cx) {
            let name = &reading.match_name;
            if effects::registries(cx.resources).is_none_or(|r| r.def(name).is_none()) {
                let again = cx.resources.get::<bae_aex::Again>();
                if !again.is_some_and(|again| again.say_why(name)) {
                    why::say(cx, effects::APPLY, NOT_READ);
                }
                continue;
            }
            // (Only where it was meant to go: another project may be open by now.)
            let mut layers = reading.layers;
            let had = !layers.is_empty();
            layers.retain(|l| cx.stage.has_prim(l));
            if active_comp(cx) == reading.comp && (!had || !layers.is_empty()) {
                let what = What::Effect(name.clone());
                self.put(cx, &what, reading.way, reading.to, &layers);
            }
        }
    }

    /// While it is open: finds what has been read or listed since, and leaves what is typed and
    /// what is chosen as they are.
    pub(super) fn follow(&self, ctx: &egui::Context, cx: &PanelContext<'_>, open: &mut Open) {
        if !all_known(cx.resources) || !waiting(cx.resources).is_empty() {
            ctx.request_repaint_after(EVERY);
        }
        let now = Version::now(cx.resources);
        if open.version == now || open.looked.elapsed() < EVERY {
            return;
        }
        let entries = entries(&self.menus, cx, Some(cx.panel.kind()), open.way);
        self.take_over(cx.resources, &entries);
        (open.version, open.looked) = (now, Instant::now());
        open.renew(entries, &self.kept.lock().unwrap());
    }
}

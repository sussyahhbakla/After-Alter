//! The project in idle time: comps and layers as AE's handles, what they
//! are read and what they change done through BAE's scripting (a plug-in's
//! idle hooks run on BAE's main thread, as AE's do).
//!
//! Comp handles in idle time are item handles ([`item_handle`]). Layer
//! handles are [`IdleLayer`]s: a `When` first, so the Layer suite reads
//! them as it reads the layers of a frame, the comp's current time as the
//! frame's.

use std::collections::hash_map::Entry;
use std::collections::{HashMap, HashSet};
use std::sync::{LazyLock, Mutex};

use after_effects_sys as ae;
use bae_aex_host::ipc::{
    CompInfo, FrameTime, LayerFacts, LayerInfo, LayerKind, Marker, TimeDisplay,
};
use serde_json::Value as Json;

use super::script::{idle_comp, idle_stamp, item_handle, moved_on, run_script};
use super::{bad, fresh, locked, ok};
use crate::host::{When, running};

/// A layer handle given out in idle time.
#[repr(C)]
pub(super) struct IdleLayer {
    /// Its timing and what it is, at its comp's current time.
    pub when: When,
    /// Its comp's item id.
    pub comp: u32,
    /// Its index in the comp, 0 the top layer.
    pub index: i32,
    /// AE's layer flags.
    pub flags: ae::AEGP_LayerFlags,
    /// Its label colour, 0 none.
    pub label: i32,
}

/// Every idle layer handle given out: handles stay where they are, and as long as the process;
/// their facts are read again each time one is handed out or changed.
#[derive(Default)]
struct Layers {
    /// By the layer's id and its comp's.
    all: HashMap<(u32, u32), Box<IdleLayer>>,
    /// Their addresses, which are the handles.
    handles: HashSet<usize>,
}

impl Layers {
    /// The handle of the layer that is as `fresh` says now.
    fn keep(&mut self, fresh: IdleLayer) -> ae::AEGP_LayerH {
        let layer = match self.all.entry((fresh.when.layer.id, fresh.comp)) {
            Entry::Occupied(there) => {
                let there = there.into_mut();
                **there = fresh;
                there
            }
            Entry::Vacant(free) => free.insert(Box::new(fresh)),
        };
        let handle = &raw mut **layer;
        self.handles.insert(handle as usize);
        handle.cast()
    }
}

static LAYERS: LazyLock<Mutex<Layers>> = LazyLock::new(Mutex::default);

/// The layers of a comp a plug-in goes through by their places, for as long as what it was
/// called for and the project are the same: BAE says some of the next ones with each.
#[derive(Default)]
struct Row {
    of: Option<(u64, u64, u32)>,
    /// By their places, from 0.
    handles: HashMap<i32, usize>,
    /// How many it is asked for the next time.
    next: i32,
}

static ROW: LazyLock<Mutex<Row>> = LazyLock::new(Mutex::default);

/// Comps read through scripts, with the project's timestamp they were read
/// at.
static COMPS: Mutex<Vec<(u64, CompInfo)>> = Mutex::new(Vec::new());

/// Runs `source` in BAE: its result, or (logged) why it failed. `None`
/// outside idle time.
pub(super) fn run(source: &str) -> Result<String, ae::A_Err> {
    match run_script(source) {
        Some(Ok(out)) => Ok(out),
        Some(Err(e)) => {
            eprintln!("bae-aex-runner: a script BAE ran for the plug-in failed: {e}");
            Err(crate::gaps::refused(ae::A_Err_GENERIC as ae::A_Err))
        }
        None => Err(bad()),
    }
}

/// `text` as a JavaScript string literal.
pub(super) fn quoted(text: &str) -> String {
    Json::String(text.to_owned()).to_string()
}

/// The file `path` in a script, by the name it has for BAE.
pub(super) fn file(path: &str) -> String {
    quoted(&crate::wine::there(path))
}

/// ExtendScript declaring `j(value)`: numbers, booleans, strings and
/// arrays of them as JSON. Scripts in BAE, as in AE, are ES3: no `JSON`.
pub(super) const TO_JSON: &str = r#"function j(v) {
    if (v instanceof Array) { var o = []; for (var i = 0; i < v.length; i++) o.push(j(v[i]));
        return '[' + o.join(',') + ']'; }
    if (typeof v === 'string') return '"' + v.replace(/[\u0000-\u001f"\\]/g, function (ch) {
        return '\\u' + ('000' + ch.charCodeAt(0).toString(16)).slice(-4); }) + '"';
    if (typeof v === 'number') return isFinite(v) ? String(v) : 'null';
    if (typeof v === 'boolean') return String(v);
    return 'null'; }"#;

/// The ExtendScript expression for comp `id`.
pub(super) fn comp_expr(id: u32) -> String {
    format!("app.project.itemByID({id})")
}

/// Frames per second as AE's units of time: how many are a second, how many a frame. As
/// BAE says of a frame's comp (29.97 is just that, and as fine as fits 15 bits).
pub(super) fn ratio(fps: f64) -> [u32; 2] {
    let (mut second, mut frame) = ((fps * 1000.0).round().max(1.0) as u32, 1000);
    let (mut a, mut b) = (second, frame);
    while b != 0 {
        (a, b) = (b, a % b);
    }
    (second, frame) = (second / a, frame / a);
    while second * 2 <= i16::MAX as u32 {
        (second, frame) = (second * 2, frame * 2);
    }
    [second, frame]
}

/// What comp `id` is: the active comp as BAE said while the project is as
/// it was then, otherwise read through a script.
pub(super) fn comp(id: u32) -> Option<CompInfo> {
    let stamp = idle_stamp()?;
    if let Some(c) = idle_comp().filter(|c| c.id == id && stamp.given == stamp.now) {
        return Some(c);
    }
    let comps = || COMPS.lock().unwrap_or_else(|e| e.into_inner());
    {
        let mut cache = comps();
        cache.retain(|(at, _)| *at == stamp.now);
        if let Some((_, c)) = cache.iter().find(|(_, c)| c.id == id) {
            return Some(c.clone());
        }
    }
    // (Without the lock: while BAE is waited for a window of the plug-in's may ask in here.)
    let source = format!(
        "(function () {{ {TO_JSON} var c = {}; if (!(c instanceof CompItem)) return ''; \
         return j([c.name, c.width, c.height, c.pixelAspect, c.frameRate, \
         c.duration, c.bgColor, c.workAreaStart, c.workAreaDuration, c.displayStartTime, \
         c.shutterAngle, c.shutterPhase, c.motionBlur, c.motionBlurSamplesPerFrame, \
         c.motionBlurAdaptiveSampleLimit, c.frameBlending, c.draft3d, c.hideShyLayers, \
         c.preserveNestedResolution, c.resolutionFactor[0], c.preserveNestedFrameRate, c.label, c.comment, \
         c.dropFrame, app.project.timeDisplayType === TimeDisplayType.FRAMES]); }})()",
        comp_expr(id)
    );
    let facts: Vec<Json> = serde_json::from_str(&run(&source).ok()?).ok()?;
    let f = |i: usize| facts.get(i).and_then(Json::as_f64).unwrap_or(0.0);
    let on = |i: usize| facts.get(i).and_then(Json::as_bool).unwrap_or(false);
    let bg = facts.get(6).and_then(Json::as_array);
    let channel = |i: usize| bg.and_then(|b| b.get(i)).and_then(Json::as_f64);
    let info = CompInfo {
        id,
        name: facts.first().and_then(Json::as_str)?.to_owned(),
        width: f(1) as u32,
        height: f(2) as u32,
        pixel_aspect: f(3),
        frame_rate: ratio(f(4)),
        duration: f(5),
        background: [0, 1, 2].map(|i| channel(i).unwrap_or(0.0)),
        work_area: [f(7), f(8)],
        display_start: f(9),
        shutter: [f(10), f(11)],
        motion_blur: on(12),
        motion_blur_samples: f(13) as u32,
        motion_blur_adaptive_limit: f(14) as u32,
        frame_blending: on(15),
        draft_3d: on(16),
        hide_shy_layers: on(17),
        preserve_resolution: on(18),
        downsample: f(19).max(1.0) as u32,
        preserve_frame_rate: on(20),
        label: f(21) as i32,
        comment: facts
            .get(22)
            .and_then(Json::as_str)
            .unwrap_or("")
            .to_owned(),
        display: TimeDisplay {
            drop_frame: on(23),
            frames: on(24),
        },
        // (They are asked for on their own: [`markers`].)
        markers: Vec::new(),
        colors: idle_comp().and_then(|c| c.colors),
        project: None,
        // (A script cannot tell; BAE says that of the comp the user works in.)
        default_camera: idle_comp()
            .filter(|c| c.id == id)
            .and_then(|c| c.default_camera),
    };
    comps().push((stamp.now, info.clone()));
    Some(info)
}

/// The markers of what the ExtendScript expression `of` gives, a comp's or a layer's marker
/// property.
pub(super) fn markers(of: &str) -> Result<Vec<Marker>, ae::A_Err> {
    let source = format!(
        "(function () {{ {TO_JSON} var p = {of}, all = [], i, k, m, n, q; if (!p) return '[]'; \
         for (i = 1; i <= p.numKeys; i++) {{ m = p.keyValue(i); q = m.getParameters(); n = []; \
         for (k in q) if (q.hasOwnProperty(k)) n.push([k, String(q[k])]); \
         all.push([p.keyTime(i), m.duration, m.comment, m.chapter, m.url, m.frameTarget, m.cuePointName, \
         m.label || 0, !!m.eventCuePoint, !!m.protectedRegion, n]); }} return j(all); }})()"
    );
    let odd = |_| crate::gaps::refused(ae::A_Err_GENERIC as ae::A_Err);
    let all: Vec<Vec<Json>> = serde_json::from_str(&run(&source)?).map_err(odd)?;
    let read = |f: Vec<Json>| {
        let seconds = |i: usize| f.get(i).and_then(Json::as_f64).unwrap_or(0.0);
        let text = |i: usize| {
            f.get(i)
                .and_then(Json::as_str)
                .unwrap_or_default()
                .to_owned()
        };
        let on = |i: usize| f.get(i).and_then(Json::as_bool).unwrap_or(false);
        let named = f.get(10).and_then(Json::as_array).into_iter().flatten();
        let named = named.filter_map(|p| {
            Some((
                p.get(0)?.as_str()?.to_owned(),
                p.get(1)?.as_str()?.to_owned(),
            ))
        });
        let time = bae_model::Time::from_seconds;
        Marker {
            time: time(seconds(0)),
            duration: [
                time(seconds(1)).flicks(),
                bae_model::Time::FLICKS_PER_SECOND,
            ],
            texts: [2, 3, 4, 5, 6].map(text),
            parameters: named.collect(),
            label: seconds(7) as i32,
            navigation: !on(8),
            protected: on(9),
        }
    };
    Ok(all.into_iter().map(read).collect())
}

/// The script function reading a layer's facts (`l`) as JSON (with
/// [`TO_JSON`] declared).
const FACTS: &str = "function (l) { if (!l) return ''; var c = l.containingComp; \
    var kind = l instanceof CameraLayer ? 'camera' : (l instanceof LightLayer ? 'light' : \
    (l instanceof TextLayer ? 'text' : (l instanceof ShapeLayer ? 'shape' : 'av'))); \
    return j([l.id, c.id, l.index, l.startTime, l.inPoint, l.outPoint, \
    l.stretch, !!l.adjustmentLayer, !!l.threeDLayer, l.width || 0, l.height || 0, kind, \
    c.time, c.frameRate, c.bgColor, l.enabled, l.solo, l.shy, l.locked, !!l.motionBlur, \
    l.nullLayer, l.autoOrient, l.label, l.__switches ? l.__switches() : []]); }";

/// A handle to the layer the ExtendScript expression `layer` gives (`c`
/// is comp `comp` in it, `None` for none); null if it gives no layer. One of the frame that is
/// open while the user works with the plug-in keeps the handle it has: plug-ins compare them.
pub(super) fn layer_handle(comp: Option<u32>, layer: &str) -> Result<ae::AEGP_LayerH, ae::A_Err> {
    let made = idle_handle(comp, layer)?;
    // SAFETY: called while the plug-in runs a command or an idle hook.
    let frame = unsafe { running() }.and_then(|c| c.frame.as_mut());
    let of_frame = known(made).and_then(|l| frame?.layer_handle(l.when.layer.id));
    Ok(of_frame.unwrap_or(made))
}

/// [`layer_handle`], of idle time whatever is open.
fn idle_handle(comp: Option<u32>, layer: &str) -> Result<ae::AEGP_LayerH, ae::A_Err> {
    let c = comp.map_or(String::new(), |id| format!("var c = {};", comp_expr(id)));
    let source = format!("(function () {{ {TO_JSON} {c} return ({FACTS})({layer}); }})()");
    let text = run(&source)?;
    if text.is_empty() {
        return Ok(std::ptr::null_mut());
    }
    let facts: Vec<Json> = serde_json::from_str(&text).map_err(|e| {
        eprintln!("bae-aex-runner: BAE described a layer as {text:?}: {e}");
        crate::gaps::refused(ae::A_Err_GENERIC as ae::A_Err)
    })?;
    let fresh = read(&facts).ok_or_else(|| {
        eprintln!("bae-aex-runner: BAE described a layer as {text:?}");
        crate::gaps::refused(ae::A_Err_GENERIC as ae::A_Err)
    })?;
    let mut layers = LAYERS.lock().unwrap_or_else(|e| e.into_inner());
    Ok(layers.keep(fresh))
}

/// The layer at place `index` of comp `comp`, from 0; null where there is none. ([`layer_handle`]
/// of it.)
pub(super) fn layer_at(comp: u32, index: i32) -> Result<ae::AEGP_LayerH, ae::A_Err> {
    const MOST: i32 = 32;
    let one = || layer_handle(Some(comp), &format!("c.layer({})", i64::from(index) + 1));
    // SAFETY: called while the plug-in runs a command or an idle hook.
    let open = unsafe { running() }.is_some_and(|c| c.frame.is_some());
    let Some(stamp) = idle_stamp().filter(|_| !open && index >= 0) else {
        return one();
    };
    let of = Some((super::script::turn(), stamp.now, comp));
    let (next, back) = {
        let mut row = ROW.lock().unwrap_or_else(|e| e.into_inner());
        if row.of != of {
            *row = Row {
                of,
                handles: HashMap::new(),
                next: 1,
            };
        }
        if let Some(handle) = row.handles.get(&index) {
            return Ok(*handle as ae::AEGP_LayerH);
        }
        let next = row.next;
        row.next = (next * 2).min(MOST);
        (next, row.handles.contains_key(&index.saturating_add(1)))
    };
    if next == 1 {
        let layer = one()?;
        let mut row = ROW.lock().unwrap_or_else(|e| e.into_inner());
        if row.of == of && !layer.is_null() {
            row.handles.insert(index, layer as usize);
        }
        return Ok(layer);
    }
    // (Some begin with the lowest layer.)
    let (from, to) = match back {
        true => ((index + 1 - next).max(0), index + 1),
        false => (index, index.saturating_add(next)),
    };
    let source = format!(
        "(function () {{ {TO_JSON} var c = {}, o = [], i; if (!(c instanceof CompItem)) return ''; \
         for (i = {from} + 1; i <= Math.min(c.numLayers, {to}); i++) o.push(({FACTS})(c.layer(i))); \
         return '[' + o.join(',') + ']'; }})()",
        comp_expr(comp)
    );
    let text = run(&source)?;
    if text.is_empty() {
        return Ok(std::ptr::null_mut());
    }
    let odd = || {
        eprintln!("bae-aex-runner: BAE described layers in a way that is not known");
        crate::gaps::refused(ae::A_Err_GENERIC as ae::A_Err)
    };
    let all: Vec<Vec<Json>> = serde_json::from_str(&text).map_err(|_| odd())?;
    let mut row = ROW.lock().unwrap_or_else(|e| e.into_inner());
    let mut layers = LAYERS.lock().unwrap_or_else(|e| e.into_inner());
    for (facts, at) in all.iter().zip(from..) {
        let handle = layers.keep(read(facts).ok_or_else(odd)?);
        row.handles.insert(at, handle as usize);
    }
    let handle = row.handles.get(&index);
    Ok(handle.map_or(std::ptr::null_mut(), |h| *h as ae::AEGP_LayerH))
}

/// An idle layer from its facts (see [`FACTS`]).
fn read(f: &[Json]) -> Option<IdleLayer> {
    let num = |i: usize| f.get(i).and_then(Json::as_f64);
    let on = |i: usize| f.get(i).and_then(Json::as_bool).unwrap_or(false);
    let kind = match f.get(11)?.as_str()? {
        "camera" => LayerKind::Camera,
        "light" => LayerKind::Light,
        "text" => LayerKind::Text,
        "shape" => LayerKind::Shape,
        _ => LayerKind::Av,
    };
    let [scale, step] = ratio(num(13)?);
    let (start, stretch) = (num(3)?, num(6)? / 100.0);
    let layer_time = (num(12)? - start) / stretch;
    let bg = f.get(14)?.as_array()?;
    let channel = |i: usize| bg.get(i).and_then(Json::as_f64).unwrap_or(0.0);
    let switches = f.get(23).and_then(Json::as_array);
    let switch = |i: usize| switches.and_then(|s| s.get(i));
    let set = |i: usize, new: bool| switch(i).and_then(Json::as_bool).unwrap_or(new);
    let facts = LayerFacts {
        enabled: on(15),
        solo: on(16),
        shy: on(17),
        locked: on(18),
        motion_blur: on(19),
        null: on(20),
        // AutoOrientType.ALONG_PATH, CAMERA_OR_POINT_OF_INTEREST.
        auto_orient: match num(21).map(|v| v as i64) {
            Some(4213) => "along_path",
            Some(4214) => "towards_point_of_interest",
            _ => "off",
        }
        .into(),
        audio: set(0, true),
        effects: set(1, true),
        collapse: set(2, false),
        guide: set(3, false),
        environment: set(4, false),
        markers_locked: set(5, false),
        hide_locked_masks: set(6, false),
        time_remap: set(7, false),
        frame_blending: switch(8).and_then(Json::as_str).unwrap_or("off").into(),
        ..LayerFacts::default()
    };
    let when = When {
        at: FrameTime {
            time: (layer_time * f64::from(scale)).round() as i32,
            step: step as i32,
            scale,
        },
        scale: 1.0,
        layer: LayerInfo {
            start,
            in_point: num(4)?,
            out_point: num(5)?,
            stretch,
            draft: false,
            pixel_aspect: 1.0,
            duration: (num(5)? - num(4)?) / stretch.abs(),
            adjustment: on(7),
            three_d: on(8),
            solid: false,
            bounds: [0.0, 0.0, num(9)?, num(10)?],
            comp_background: [0, 1, 2].map(channel),
            to_world: None,
            kind,
            id: num(0)? as u32,
        },
        linear: false,
        asked: None,
    };
    Some(IdleLayer {
        flags: super::layers::flags_of(&facts, &when),
        when,
        comp: num(1)? as u32,
        index: num(2)? as i32 - 1,
        label: num(22).unwrap_or(0.0) as i32,
    })
}

/// The idle layer `layer` is, if it is one; a frame's layer read again once the plug-in had
/// the project changed while the user works with it.
pub(super) fn layer(layer: ae::AEGP_LayerH) -> Option<&'static IdleLayer> {
    known(layer).or_else(|| known(read_again(layer)?))
}

/// The frame's layer `layer` as it is in the project now.
fn read_again(layer: ae::AEGP_LayerH) -> Option<ae::AEGP_LayerH> {
    /// The stamp of the project they are of, and the layers by id.
    static AGAIN: Mutex<(u64, Vec<(u32, usize)>)> = Mutex::new((0, Vec::new()));
    if layer.is_null() || !moved_on() {
        return None;
    }
    // SAFETY: layer handles are `When`s first.
    let id = unsafe { layer.cast::<When>().as_ref() }?.layer.id;
    let now = idle_stamp()?.now;
    let known = || {
        let mut again = AGAIN.lock().unwrap_or_else(|e| e.into_inner());
        if again.0 != now {
            *again = (now, Vec::new());
        }
        again
    };
    if let Some((_, at)) = known().1.iter().find(|(l, _)| *l == id) {
        return Some(*at as ae::AEGP_LayerH);
    }
    // (Without the lock, as in [`comp`].)
    let read = idle_handle(None, &format!("app.project.layerByID({id})")).ok()?;
    known().1.push((id, read as usize));
    Some(read)
}

/// The frame's layer `layer` was changed: its times and switches are now others.
fn changed(layer: ae::AEGP_LayerH) {
    let Some(now) = read_again(layer).and_then(known) else {
        return;
    };
    // SAFETY: a frame's layer handle is its `When`, which nobody else reads meanwhile.
    if let Some(when) = unsafe { layer.cast::<When>().as_mut() } {
        when.layer = LayerInfo {
            start: now.when.layer.start,
            in_point: now.when.layer.in_point,
            out_point: now.when.layer.out_point,
            stretch: now.when.layer.stretch,
            adjustment: now.when.layer.adjustment,
            three_d: now.when.layer.three_d,
            ..when.layer
        };
    }
}

/// The idle layer the handle `layer` is of.
fn known(layer: ae::AEGP_LayerH) -> Option<&'static IdleLayer> {
    let layers = LAYERS.lock().unwrap_or_else(|e| e.into_inner());
    let is = layers.handles.contains(&(layer as usize));
    drop(layers);
    // SAFETY: boxes in LAYERS are never dropped or moved, and this is one's address.
    is.then(|| unsafe { &*layer.cast::<IdleLayer>() })
}

/// The timing of idle layer `id`, once a plug-in has a handle of it.
pub(super) fn when_of(id: u32) -> Option<When> {
    let layers = LAYERS.lock().unwrap_or_else(|e| e.into_inner());
    let mut all = layers.all.iter();
    all.find(|((layer, _), _)| *layer == id)
        .map(|(_, l)| l.when)
}

/// The ExtendScript expression for the layer `layer` is a handle of, one of idle time or of
/// the frame that is open while the user works with the plug-in.
pub(super) fn expr_of(layer: ae::AEGP_LayerH) -> Option<String> {
    // SAFETY: called while the plug-in runs a command or an idle hook.
    let frame = unsafe { running() }.and_then(|c| c.frame.as_ref());
    let of_frame = || {
        // SAFETY: layer handles are `When`s first.
        let id = unsafe { layer.cast::<When>().as_ref() }?.layer.id;
        frame?.slot(id)?;
        Some(format!("app.project.layerByID({id})"))
    };
    known(layer).map(layer_expr).or_else(of_frame)
}

/// The ExtendScript expression for idle layer `l`.
pub(super) fn layer_expr(l: &IdleLayer) -> String {
    format!("app.project.layerByID({})", l.when.layer.id)
}

/// Runs the ExtendScript `body` (a function body; `l` the layer, `c` its
/// comp) on layer `layer`, then reads the layer again; AE refuses changes while it
/// renders. What the body returns.
pub(super) fn change_layer(layer: ae::AEGP_LayerH, body: &str) -> Result<String, ae::A_Err> {
    if super::draws() {
        return Err(locked());
    }
    let Some(l) = self::layer(layer) else {
        // One of the frame that is open while the user works with the plug-in.
        // SAFETY: layer handles are `When`s first.
        let when = unsafe { running().and(layer.cast::<When>().as_ref()) };
        let out = ask_layer_of(when.ok_or_else(bad)?.layer.id, body)?;
        changed(layer);
        return Ok(out);
    };
    let out = ask_layer(l, body)?;
    if known(layer).is_some() {
        idle_handle(None, &layer_expr(l))?;
    } else {
        changed(layer);
    }
    Ok(out)
}

/// Runs the ExtendScript `body` (a function body; `l` the layer, `c` its
/// comp) on idle layer `l`: what it returns.
pub(super) fn ask_layer(l: &IdleLayer, body: &str) -> Result<String, ae::A_Err> {
    ask_layer_of(l.when.layer.id, body)
}

/// [`ask_layer`] of the layer with that id.
fn ask_layer_of(id: u32, body: &str) -> Result<String, ae::A_Err> {
    let source = format!(
        "(function () {{ var l = app.project.layerByID({id}); if (!l) throw new Error('the layer is gone'); \
         var c = l.containingComp; {body} }})()"
    );
    run(&source)
}

/// Runs the ExtendScript `body` (a function body; `c` the comp) on comp
/// `id` in idle time: what it returns. AE refuses changes while it renders.
pub(super) fn on_comp(id: u32, body: &str) -> Result<String, ae::A_Err> {
    if super::draws() {
        return Err(locked());
    }
    let source = format!(
        "(function () {{ var c = {}; if (!(c instanceof CompItem)) throw new Error('not a comp'); {body} }})()",
        comp_expr(id)
    );
    run(&source)
}

/// Writes `result`'s handle (made in idle time) to `out`.
///
/// # Safety
/// `out` is null or the plug-in's out value.
pub(super) unsafe fn give<T>(result: Result<*mut T, ae::A_Err>, out: *mut *mut T) -> ae::A_Err {
    // SAFETY: as the caller accepts.
    match (result, unsafe { fresh(out) }) {
        (Ok(h), Some(out)) => {
            *out = h;
            ok()
        }
        (Ok(_), None) => bad(),
        (Err(e), _) => e,
    }
}

/// A comp item handle for the id a script gave.
pub(super) fn comp_handle(id: Result<String, ae::A_Err>) -> Result<ae::AEGP_ItemH, ae::A_Err> {
    let id: u32 = id?
        .trim()
        .parse()
        .map_err(|_| crate::gaps::refused(ae::A_Err_GENERIC as ae::A_Err))?;
    Ok(item_handle(id))
}

/// A NUL-terminated name the plug-in gave: UTF-16 when `wide`, otherwise
/// text in the system's code page (the suites' older versions).
///
/// # Safety
/// `name` is null or a NUL-terminated string of that kind.
pub(super) unsafe fn name(name: *const std::ffi::c_void, wide: bool) -> Option<String> {
    if name.is_null() {
        return None;
    }
    if wide {
        let p = name.cast::<u16>();
        let mut n = 0;
        // SAFETY: NUL-terminated, as the caller accepts.
        while unsafe { *p.add(n) } != 0 {
            n += 1;
        }
        // SAFETY: the `n` units before the NUL.
        Some(String::from_utf16_lossy(unsafe {
            std::slice::from_raw_parts(p, n)
        }))
    } else {
        // SAFETY: NUL-terminated, as the caller accepts.
        let bytes = unsafe { std::ffi::CStr::from_ptr(name.cast()) }.to_bytes();
        Some(crate::host::from_platform_text(bytes))
    }
}

/// Idle layer `l`'s source item, read through a script (`None` without one).
pub(super) fn source_of(l: &IdleLayer) -> Result<Option<bae_aex_host::ipc::SourceItem>, ae::A_Err> {
    let body = format!(
        "{TO_JSON} var s = l.source; if (!s) return 'null'; \
         var kind = s instanceof CompItem ? 'comp' : \
         (s.mainSource instanceof SolidSource ? 'solid' : 'footage'); \
         return j([s.id, kind, s.name, s.width, s.height, s.duration, s.frameRate, \
         s.pixelAspect, !!s.hasVideo, !!s.hasAudio, s.label, s.comment]);"
    );
    let text = ask_layer(l, &body)?;
    let facts: Option<Vec<Json>> = serde_json::from_str(&text)
        .map_err(|_| crate::gaps::refused(ae::A_Err_GENERIC as ae::A_Err))?;
    let Some(f) = facts else {
        return Ok(None);
    };
    let num = |i: usize| f.get(i).and_then(Json::as_f64).unwrap_or(0.0);
    let text_at = |i: usize| {
        f.get(i)
            .and_then(Json::as_str)
            .unwrap_or_default()
            .to_owned()
    };
    Ok(Some(bae_aex_host::ipc::SourceItem {
        id: num(0) as u32,
        kind: text_at(1),
        name: text_at(2),
        size: [num(3) as u32, num(4) as u32],
        duration: num(5),
        frame_rate: ratio(num(6)),
        pixel_aspect: num(7),
        has_video: f.get(8).and_then(Json::as_bool).unwrap_or(false),
        has_audio: f.get(9).and_then(Json::as_bool).unwrap_or(false),
        label: num(10) as i32,
        comment: text_at(11),
        footage: None,
    }))
}

#[cfg(test)]
mod tests {
    use super::super::with_idle;
    use super::*;

    /// A plug-in that gets the layers of a comp one after the other, from the first or from the
    /// last, has the same handles, and BAE is asked for some at a time.
    #[test]
    fn the_layers_of_a_comp_come_some_at_a_time() {
        const LAYERS: i32 = 200;
        let mut asked = 0;
        let mut script = |source: &str| {
            asked += 1;
            let after = |what: &str| -> Option<i32> {
                let (_, rest) = source.split_once(what)?;
                rest.split(|c: char| !c.is_ascii_digit())
                    .next()?
                    .parse()
                    .ok()
            };
            let facts = |i: i32| {
                let id = 6000 + i;
                format!(
                    "[{id},9,{i},0,0,10,100,false,false,100,100,\"av\",1,25,[0,0,0],true,false,false,false,false,false,4212,1]"
                )
            };
            Ok(
                match (after("for (i = "), after("Math.min(c.numLayers, ")) {
                    (Some(from), Some(to)) => {
                        let some: Vec<_> = (from + 1..=to.min(LAYERS)).map(facts).collect();
                        format!("[{}]", some.join(","))
                    }
                    _ => {
                        let one = after("(c.layer(").filter(|i| *i <= LAYERS);
                        one.map(facts).unwrap_or_default()
                    }
                },
            )
        };
        let _one = crate::host::ONE_CALL
            .lock()
            .unwrap_or_else(|e| e.into_inner());
        let mut walk = |stamp, places: &mut dyn Iterator<Item = i32>| -> Vec<usize> {
            let mut all = Vec::new();
            with_idle(None, stamp, &mut script, || {
                all = places.map(|i| layer_at(9, i).unwrap() as usize).collect();
            });
            all
        };
        let down = walk(21, &mut (0..LAYERS));
        let mut up = walk(22, &mut (0..LAYERS).rev());
        up.reverse();
        assert!(!down.contains(&0) && down == up);
        assert_eq!(walk(23, &mut (LAYERS..LAYERS + 2)), [0, 0]);
        assert!(asked < 30, "{asked}");
    }
}

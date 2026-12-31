//! Interactive acceptance with an installed plug-in, never copied.
//! Set BAE_AEX_RUNNER, BAE_AEX_DIALOG_PLUGIN (path), BAE_AEX_DIALOG_BUTTON
//! (disk id). Choose a preset which changes both the controls and the image.
//! [`installed_plugin_answers_a_change`] opens nothing: BAE_AEX_DIALOG_CHANGE
//! is a disk id and an integer value (`5=2`).

use super::*;
use crate::effect::dialog::{self, DialogAction, Request};
use bae_app::Registry;
use bae_model::{AuthorId, CommandRegistry, PrimPath, Stage, Time, project::Project};
use bae_render::{AnimEvaluator, CompEvaluator, EffectParams, IRect, testing};
use serde_json::json;

/// The installed effect of BAE_AEX_DIALOG_PLUGIN on a solid.
struct Applied {
    registries: AppEffectRegistries,
    match_name: String,
    commands: CommandRegistry,
    author: AuthorId,
    stage: Stage,
    comp: PrimPath,
    effect: PrimPath,
    dir: PathBuf,
}

fn applied() -> Applied {
    applied_of(&crate::runner_exe().unwrap(), &chosen(), [320, 180]).unwrap()
}

/// The effect of BAE_AEX_DIALOG_PLUGIN: its file's first.
fn chosen() -> Installed {
    let path = PathBuf::from(std::env::var_os("BAE_AEX_DIALOG_PLUGIN").unwrap());
    let folder = path.parent().unwrap().to_owned();
    let mut there = bae_aex_host::scan::scan(&[folder]).effects.into_iter();
    let chosen = there.find(|installed| installed.path == path).unwrap();
    Installed {
        in_ae: false,
        ..chosen
    }
}

/// The runner built with this test, or the one there is.
fn runner_here() -> PathBuf {
    let name = format!("bae-aex-runner{}", std::env::consts::EXE_SUFFIX);
    let exe = std::env::current_exe().unwrap();
    let built = exe.ancestors().map(|dir| dir.join(&name));
    let runner = built.into_iter().find(|p| p.is_file());
    runner.or_else(crate::runner_exe).unwrap()
}

/// `installed` on a solid of `size` in a comp as large.
fn applied_of(
    runner: &Path,
    installed: &Installed,
    [width, height]: [u32; 2],
) -> Result<Applied, String> {
    static NUMBER: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(0);
    let number = NUMBER.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
    let info = Runner::start(runner)
        .and_then(|mut runner| runner.load(&installed.path, installed.effect))
        .map_err(|e| e.to_string())?;
    let registries = AppEffectRegistries {
        definitions: Arc::new(Registry::default()),
        effects: Arc::new(Registry::default()),
    };
    let dir = std::env::temp_dir().join(format!("bae-dialog-{}-{number}", std::process::id()));
    std::fs::create_dir(&dir).unwrap();
    register(
        &registries,
        &Notices::default(),
        runner,
        installed,
        &info,
        &Arc::new(crate::learned::Learned::load(dir.join("learned.json"))),
    )
    .unwrap();
    let mut reg = CommandRegistry::with_builtins();
    bae_motion::register_commands(&mut reg);
    bae_motion::effect::register_effect_commands(&mut reg, registries.definitions.clone());
    let author = AuthorId::new("user:test").unwrap();
    let mut stage = Stage::new();
    let mut run = |id: &str, params| reg.execute(&mut stage, &author, id, params).unwrap().output;
    let comp = run("comp.create", json!({"width":width,"height":height}));
    let layer = run(
        "layer.create",
        json!({"comp":comp["path"],"kind":"solid","size":[width,height]}),
    );
    let layer = PrimPath::new(layer["path"].as_str().unwrap()).unwrap();
    let out = run(
        "effect.apply",
        json!({"layers":[layer],"match_name":info.match_name}),
    );
    let effect = PrimPath::new(out["effects"][0].as_str().unwrap()).unwrap();
    let comp = PrimPath::new(comp["path"].as_str().unwrap()).unwrap();
    Ok(Applied {
        registries,
        match_name: info.match_name,
        commands: reg,
        author,
        stage,
        comp,
        effect,
        dir,
    })
}

/// Every installed effect with an interface of its own draws its controls and
/// its handles, and hears of the pointer. No clicks: a window may open. What
/// went wrong is printed, and how many there are; `BAE_AEX_EVERY` leaves out
/// the files whose path does not contain it.
#[test]
#[ignore = "loads every installed effect"]
fn every_installed_plugin_draws() {
    use crate::effect::drawn::{self, Modifiers, Over, UiEvent, UiEventKind};
    let runner = runner_here();
    let looks = Mutex::new(std::collections::BTreeSet::new());
    let only = std::env::var("BAE_AEX_EVERY").unwrap_or_default();
    let mut all = bae_aex_host::scan::scan(&bae_aex_host::scan::ae_folders()).effects;
    all.retain(|i| i.path.to_string_lossy().contains(&only));
    let one = |installed: &Installed| -> Result<Option<usize>, String> {
        let a = applied_of(&runner, installed, [320, 180])?;
        let fx = a.registries.effects.get(&registry_id(&a.match_name));
        let def = fx.ok_or("not registered")?.def().clone();
        let plugin = dialog::registered(&def).ok_or("not a plug-in's")?;
        let over = Over {
            window: drawn::Window::Comp,
            to_comp: [[1.0, 0.0, 0.0], [0.0, 1.0, 0.0], [0.0, 0.0, 1.0]],
            middle: [160.0, 90.0],
            to_frame: [2.0, 0.0, 0.0, 2.0, 0.0, 0.0],
        };
        let controls = def.params.iter().filter_map(|p| {
            let [_, height] = plugin.own_control(p.id)?;
            Some((p.id, None, [280, height as i32]))
        });
        let handles = plugin
            .may_draw_handles()
            .then_some((drawn::HANDLES, Some(over), [640, 360]));
        let mut most = None;
        for (param, over, [width, height]) in controls.chain(handles) {
            use UiEventKind::{Draw, Hover};
            for (kind, point) in [(Draw, [0, 0]), (Hover, [320, 180]), (Hover, [40, 30])] {
                let event = UiEvent {
                    param,
                    panel: u64::from(over.is_some()),
                    over,
                    kind,
                    frame: [0, 0, width, height],
                    scale: 2.0,
                    interface: drawn::Interface::DARK,
                    point,
                    clicks: 0,
                    modifiers: Modifiers::default(),
                };
                let request = Request {
                    effect: a.effect.clone(),
                    time: Time::ZERO,
                    action: DialogAction::Event(event),
                    step: None,
                };
                let stage = a.stage.reading_copy();
                let no_pixels = || {
                    looks.lock().insert(a.match_name.clone());
                    None
                };
                let mut changes = dialog::run(&stage, request, 0, |_| {}, no_pixels, None)?;
                let (.., ui) = changes.take_ui().ok_or("no answer")?;
                most = most.max(Some(ui.drawing.len()));
            }
        }
        let _ = std::fs::remove_dir_all(a.dir);
        Ok(most)
    };
    let (next, results) = (Mutex::new(all.iter()), Mutex::new(Vec::new()));
    std::thread::scope(|scope| {
        for _ in 0..4 {
            scope.spawn(|| {
                while let Some(installed) = { next.lock().next() } {
                    let began = std::time::Instant::now();
                    let result = one(installed);
                    results.lock().push((installed, result, began.elapsed()));
                }
            });
        }
    });
    let results = results.into_inner();
    let (mut draws, mut nothing, mut without) = (Vec::new(), Vec::new(), Vec::new());
    println!("--> {} effects", results.len());
    for (installed, result, took) in &results {
        let name = installed.descriptor.match_name.as_str();
        if took.as_secs() >= 10 {
            println!("--> {name}: took {took:?}");
        }
        match result {
            Err(e) => println!("--> {name}: {e}"),
            Ok(None) => without.push(name),
            Ok(Some(0)) => nothing.push(name),
            Ok(Some(_)) => draws.push(name),
        }
    }
    let looks = looks.into_inner();
    for (what, mut names) in [
        ("looks at the layer", looks.iter().map(|s| &**s).collect()),
        ("draws", draws),
        ("draws nothing", nothing),
        ("has no interface of its own", without),
    ] {
        names.sort_unstable();
        println!("--> {what}: {}", names.len());
        for names in names.chunks(10) {
            println!("--> {what}: {}", names.join(", "));
        }
    }
}

/// The plug-in hears that a parameter changed, and says what else changes and
/// what it shows; asked again, it says so sooner.
#[test]
#[ignore = "asks the installed effect"]
fn installed_plugin_answers_a_change() {
    let mut a = applied();
    let change = std::env::var("BAE_AEX_DIALOG_CHANGE").unwrap();
    let (id, value) = change.split_once('=').unwrap();
    let attr = bae_model::effect::param_attr(id.parse().unwrap());
    let value = bae_model::Value::Int(value.parse().unwrap());
    let shown = |a: &mut Applied, what: &str, questions: Vec<(PrimPath, DialogAction)>| {
        for (effect, action) in questions {
            let began = std::time::Instant::now();
            let request = Request {
                effect,
                time: Time::ZERO,
                action,
                step: None,
            };
            let stage = a.stage.snapshot_reader()().unwrap();
            let changes = dialog::run(&stage, request, 0, |_| {}, || None, None);
            let answer = changes.unwrap().prepare(&a.stage).unwrap();
            println!("{what}: {action:?} in {:?}", began.elapsed());
            for edit in &answer.edits {
                let (attr, value) = (&edit["attr"], &edit["value"]);
                match attr.as_str() {
                    Some(bae_model::effect::AEX_CONTROLS_ATTR) => {}
                    _ => println!("  {attr} = {value}"),
                }
            }
            if !answer.edits.is_empty() {
                let edits = json!({"edits":answer.edits});
                a.commands
                    .execute(&mut a.stage, &a.author, "attr.set_many", edits)
                    .unwrap();
            }
            for (id, ui) in dialog::controls(&a.stage, &a.effect) {
                println!(
                    "  {id} {} hidden {} disabled {}",
                    ui.name, ui.hidden, ui.disabled
                );
            }
        }
    };
    let update = (a.effect.clone(), DialogAction::Update);
    shown(&mut a, "applied", vec![update]);
    for value in [value.clone(), bae_model::Value::Int(1), value] {
        let before = dialog::before(&a.stage);
        let set = json!({"path":a.effect,"attr":attr,"value":value});
        a.commands
            .execute(&mut a.stage, &a.author, "attr.set", set)
            .unwrap();
        let questions = dialog::questions(&a.stage, before, dialog::By::Edit);
        shown(&mut a, "changed", questions);
    }
    std::fs::remove_dir_all(a.dir).unwrap();
}

/// The controls and the handles the plug-in draws itself: each as it draws it first, then after
/// each step of `BAE_AEX_OWN_STEPS` ("c10,20 d30,20 l30,20": a click, a drag, its
/// end; "2…": a double-click), as `BAE_AEX_OWN_OUT`-parameter-step.json. A
/// colour it asks for is red. `BAE_AEX_OWN_OVER` (JSON): how the panel shows the layer.
#[test]
#[ignore = "asks the installed effect"]
fn installed_plugin_draws_its_controls() {
    use crate::effect::drawn::{self, Modifiers, UiEvent, UiEventKind};
    let mut a = applied();
    let fx = a
        .registries
        .effects
        .get(&registry_id(&a.match_name))
        .unwrap();
    let def = fx.def().clone();
    let plugin = dialog::registered(&def).unwrap();
    let out = std::env::var("BAE_AEX_OWN_OUT").unwrap();
    let steps = std::env::var("BAE_AEX_OWN_STEPS").unwrap_or_default();
    std::thread::spawn(|| {
        loop {
            if let Some((_, title, from)) = drawn::picking() {
                println!("  picks a colour: {title} from {from:?}");
                drawn::picked(Some([1.0, 0.0, 0.0, 1.0]));
            }
            std::thread::sleep(std::time::Duration::from_millis(5));
        }
    });
    // Then its handles over the picture: a composition of 320 by 180 at 200 %.
    let over = drawn::Over {
        window: drawn::Window::Comp,
        to_comp: [[1.0, 0.0, 0.0], [0.0, 1.0, 0.0], [0.0, 0.0, 1.0]],
        middle: [160.0, 90.0],
        to_frame: [2.0, 0.0, 0.0, 2.0, 0.0, 0.0],
    };
    let over = match std::env::var("BAE_AEX_OWN_OVER") {
        Ok(other) => serde_json::from_str(&other).unwrap(),
        Err(_) => over,
    };
    let mut handles = def.params[0].clone();
    handles.id = drawn::HANDLES;
    handles.name = "(handles)".into();
    for param in def.params.iter().chain([&handles]) {
        let over = (param.id == drawn::HANDLES).then_some(over);
        let size = match over {
            Some(_) => Some([640.0, 360.0]),
            None => plugin.own_control(param.id),
        };
        let Some([width, height]) = size else {
            continue;
        };
        let wide = if over.is_some() { 640 } else { 280 };
        println!("{} {:?}: {width} x {height}", param.id, param.name);
        let place = std::env::var("BAE_AEX_OWN_PLACE").unwrap_or_default();
        let place = place.split_once(',').unwrap_or(("0", "0"));
        let (left, top): (i32, i32) = (place.0.parse().unwrap(), place.1.parse().unwrap());
        let draw = (UiEventKind::Draw, [0, 0], 0);
        let mut moved = [0.0; 2];
        let steps = steps.split_whitespace().map(|step| {
            let (kind, at) = step.split_at(1);
            let (x, y) = at.split_once(',').unwrap();
            let at = [x.parse().unwrap(), y.parse().unwrap()];
            match kind {
                "c" => (UiEventKind::Click, at, 1),
                "2" => (UiEventKind::Click, at, 2),
                "h" => (UiEventKind::Hover, at, 0),
                // The layer is somewhere else, by so much.
                "m" => (UiEventKind::Draw, at, 0),
                "d" => (UiEventKind::Drag { last: false }, at, 1),
                _ => (UiEventKind::Drag { last: true }, at, 1),
            }
        });
        for (n, (kind, point, clicks)) in [draw, draw].into_iter().chain(steps).enumerate() {
            let over = over.map(|mut over| {
                if kind == UiEventKind::Draw {
                    moved = point.map(f64::from);
                }
                over.to_comp[2][0] += moved[0];
                over.to_comp[2][1] += moved[1];
                over
            });
            let event = UiEvent {
                param: param.id,
                panel: u64::from(over.is_some()),
                over,
                kind,
                frame: [left, top, left + wide, top + height as i32],
                scale: 2.0,
                interface: drawn::Interface::DARK,
                point,
                clicks,
                modifiers: Modifiers::default(),
            };
            let request = Request {
                effect: a.effect.clone(),
                time: Time::ZERO,
                action: DialogAction::Event(event),
                step: None,
            };
            let began = std::time::Instant::now();
            let changes = dialog::run(&a.stage.reading_copy(), request, 0, |_| {}, || None, None);
            let mut changes = match changes {
                Ok(changes) => changes,
                Err(e) => {
                    println!("  {n} {kind:?}: {e}");
                    break;
                }
            };
            let (.., ui) = changes.take_ui().unwrap();
            println!(
                "  {n} {kind:?} {point:?} in {:?}: {} drawn, drag {}, window {}, on {}",
                began.elapsed(),
                ui.drawing.len(),
                ui.drag,
                ui.window,
                ui.on
            );
            let file = format!("{out}-{}-{n}.json", param.id);
            std::fs::write(file, serde_json::to_vec(&ui.drawing).unwrap()).unwrap();
            let edits = changes.prepare(&a.stage).unwrap().edits;
            for edit in &edits {
                let value = edit["value"].to_string();
                println!("    {} = {:.90}", edit["attr"], value);
            }
            if !edits.is_empty() {
                a.commands
                    .execute(
                        &mut a.stage,
                        &a.author,
                        "attr.set_many",
                        json!({"edits":edits}),
                    )
                    .unwrap();
            }
        }
    }
    std::fs::remove_dir_all(a.dir).unwrap();
}

#[test]
#[ignore = "opens the installed effect's preset browser"]
fn preset_round_trip() {
    let button = std::env::var("BAE_AEX_DIALOG_BUTTON")
        .unwrap()
        .parse()
        .unwrap();
    let Applied {
        registries,
        match_name,
        commands: reg,
        author,
        mut stage,
        comp,
        effect,
        dir,
    } = applied();
    let fx = registries.effects.get(&registry_id(&match_name)).unwrap();
    let gpu = bae_gpu::testing::shared_context().unwrap();
    let roi = IRect::from_size(320, 180);
    let pixels: Vec<_> = (0..320 * 180)
        .map(|n| {
            [
                (n % 320) as f32 / 320.,
                (n / 320) as f32 / 180.,
                (n % 23) as f32 / 23.,
                1.,
            ]
        })
        .collect();
    let input = testing::upload(&gpu, roi, 1., &pixels).unwrap();
    let time = Time::from_flicks(Time::FLICKS_PER_SECOND / 2);
    let read = |stage: &Stage| {
        let scene = AnimEvaluator::new(None)
            .evaluate(stage, &comp, time)
            .unwrap();
        let instance = &scene.layers[0].effects[0];
        let mut params = EffectParams::new(instance);
        params.layer_bounds = roi;
        params.time = time;
        params.comp_time = time;
        params.layer_out = scene.layers[0].out_point;
        params.frame_rate = scene.frame_rate;
        let image = testing::render_effect(&gpu, &*fx, &params, &input, roi).unwrap();
        let mut values = instance.params.clone();
        values.sort_by_key(|p| p.0);
        (
            testing::read_pixels(&gpu, &image).unwrap(),
            values,
            dialog::controls(stage, &effect),
        )
    };
    let def = registries
        .definitions
        .get(&registry_id(&match_name))
        .unwrap();
    assert!(dialog::registered(&def).unwrap().button(button).is_some());
    let before = read(&stage);
    let request = Request {
        effect: effect.clone(),
        time,
        action: DialogAction::Button(button),
        step: None,
    };
    let mut renderer = bae_render::Renderer::new(gpu.clone());
    let changes = dialog::run(
        &stage.snapshot_reader()().unwrap(),
        request,
        0,
        |_| {},
        || Some(&mut renderer),
        None,
    )
    .unwrap()
    .prepare(&stage)
    .unwrap();
    assert!(changes.conflict.is_none());
    println!("{} edits", changes.edits.len());
    reg.execute(
        &mut stage,
        &author,
        "attr.set_many",
        json!({"edits":changes.edits}),
    )
    .unwrap();
    let after = read(&stage);
    let changed = before
        .0
        .iter()
        .zip(&after.0)
        .filter(|(a, b)| a != b)
        .count();
    println!(
        "{changed} changed pixels, {} control overrides",
        after.2.len()
    );
    assert!(changed > 0 && before.1 != after.1 && before.2 != after.2);
    stage.undo(&author).unwrap();
    assert!(
        read(&stage) == before,
        "one undo must restore values, UI and pixels"
    );
    stage.redo(&author).unwrap();
    let file = dir.join("dialog.bae");
    Project::from_stage(stage).save_as(&file).unwrap();
    let reopened = Project::open(&file).unwrap();
    assert!(
        read(&reopened.stage) == after,
        "reopened values, UI and pixels"
    );
    let mut stage = reopened.stage;
    reg.execute(
        &mut stage,
        &author,
        "effect.reset",
        json!({"effects":[effect],"time":time}),
    )
    .unwrap();
    assert!(dialog::controls(&stage, &effect).is_empty());
    stage.undo(&author).unwrap();
    assert!(
        read(&stage) == after,
        "undoing reset must restore the preset"
    );
    std::fs::remove_dir_all(dir).unwrap();
}

/// How long frames take while a number of the effect is dragged and the controls the plug-in
/// draws itself are drawn along, one after the other as in Effect Controls: when they get no
/// picture of the layer, and when they do. `BAE_AEX_DIALOG_CHANGE`: the number's disk id.
#[test]
#[ignore = "a measurement with the installed effect"]
fn a_number_is_dragged_while_controls_are_drawn() {
    use crate::effect::drawn::{Interface, Modifiers, UiEvent, UiEventKind};
    use std::sync::atomic::{AtomicBool, Ordering};
    const FRAMES: usize = 120;
    let gpu = bae_gpu::testing::shared_context().unwrap();
    let (runner, installed) = (runner_here(), chosen());
    let number: u32 = std::env::var("BAE_AEX_DIALOG_CHANGE")
        .unwrap()
        .parse()
        .unwrap();
    let new_renderer = |a: &Applied| {
        let mut renderer = bae_render::Renderer::new(gpu.clone());
        // (The one of the live preview and the one for plug-ins do.)
        renderer.yield_to_ui(true);
        renderer.sync_effects(&a.registries.effects);
        renderer
    };
    for size in [[1920, 1080], [3840, 2160]] {
        let mut a = applied_of(&runner, &installed, size).unwrap();
        let id = registry_id(&a.match_name);
        let def = a.registries.effects.get(&id).unwrap().def().clone();
        let plugin = dialog::registered(&def).unwrap();
        let controls = def.params.iter().filter_map(|p| {
            let [_, height] = plugin.own_control(p.id)?;
            Some((p.id, height as i32))
        });
        let controls: Vec<_> = controls.collect();
        for round in 0..3 {
            for (what, with) in [("without", false), ("with", true)] {
                let (send, receive) = std::sync::mpsc::sync_channel::<(Stage, _)>(0);
                let mut times = Vec::new();
                let mut renderer = new_renderer(&a);
                let mut other = new_renderer(&a);
                let (asked, seen) = std::thread::scope(|scope| {
                    let (effect, controls) = (a.effect.clone(), &controls);
                    let answers = scope.spawn(move || {
                        let (mut asked, mut seen) = (0, 0);
                        while let Ok((stage, changed)) = receive.recv() {
                            let drawn = controls.iter().map(|(param, height)| {
                                let event = UiEvent {
                                    param: *param,
                                    panel: 1,
                                    over: None,
                                    kind: UiEventKind::Draw,
                                    frame: [0, 0, 280, *height],
                                    scale: 2.0,
                                    interface: Interface::DARK,
                                    point: [0, 0],
                                    clicks: 0,
                                    modifiers: Modifiers::default(),
                                };
                                (effect.clone(), DialogAction::Event(event))
                            });
                            let changed: Vec<(PrimPath, DialogAction)> = changed;
                            for (effect, action) in changed.into_iter().chain(drawn) {
                                let request = Request {
                                    effect,
                                    time: Time::ZERO,
                                    action,
                                    step: None,
                                };
                                dialog::run(
                                    &stage,
                                    request,
                                    0,
                                    |_| {},
                                    || {
                                        seen += 1;
                                        with.then_some(&mut other)
                                    },
                                    None,
                                )
                                .unwrap();
                                asked += 1;
                            }
                        }
                        (asked, seen)
                    });
                    for i in 0..FRAMES {
                        let before = dialog::before(&a.stage);
                        let value = bae_model::Value::Float(1.0 + (i % 40) as f64);
                        let attr = bae_model::effect::param_attr(number);
                        let set = json!({"path":a.effect,"attr":attr,"value":value});
                        a.commands
                            .execute(&mut a.stage, &a.author, "attr.set", set)
                            .unwrap();
                        let changed = dialog::questions(&a.stage, before, dialog::By::Edit);
                        // (Only when the plug-in has answered what it was asked before.)
                        let _ = send.try_send((a.stage.reading_copy(), changed));
                        let began = std::time::Instant::now();
                        let scene = AnimEvaluator::new(None)
                            .evaluate(&a.stage, &a.comp, Time::ZERO)
                            .unwrap();
                        let request = bae_render::RenderRequest::default();
                        renderer.render_frame(&scene, &request).unwrap();
                        let done = Arc::new(AtomicBool::new(false));
                        let there = done.clone();
                        gpu.queue()
                            .on_submitted_work_done(move || there.store(true, Ordering::Relaxed));
                        gpu.wait_until(|| done.load(Ordering::Relaxed)).unwrap();
                        times.push(began.elapsed().as_secs_f64() * 1000.0);
                    }
                    drop(send);
                    answers.join().unwrap()
                });
                times.drain(..10);
                times.sort_by(f64::total_cmp);
                let at = |part: f64| times[(part * (times.len() - 1) as f64) as usize];
                println!(
                    "--> {}x{} round {round} {what}: a frame takes {:.1} ms, one in twenty over \
                     {:.1}, the longest {:.1}; {asked} questions, {seen} looks",
                    size[0],
                    size[1],
                    at(0.5),
                    at(0.95),
                    at(1.0)
                );
            }
        }
        let _ = std::fs::remove_dir_all(&a.dir);
    }
}

/// How long the plug-in takes to say that a key pressed in a control or on a handle of its own
/// was not for it: so much later BAE's shortcut (the space bar plays) does what it does. When the
/// plug-in has nothing else to do, and while it is told of a number that was just changed and
/// draws the control for it.
#[test]
#[ignore = "a measurement with the installed effect"]
fn a_key_is_pressed_in_a_control() {
    use crate::effect::drawn::{self, Interface, Modifiers, Over, UiEvent, UiEventKind};
    const SPACE: u32 = 1;
    let mut a = applied_of(&runner_here(), &chosen(), [1920, 1080]).unwrap();
    let def = a.registries.effects.get(&registry_id(&a.match_name));
    let def = def.unwrap().def().clone();
    let plugin = dialog::registered(&def).unwrap();
    let number: Option<u32> = std::env::var("BAE_AEX_DIALOG_CHANGE")
        .ok()
        .and_then(|id| id.parse().ok());
    let controls = def.params.iter().filter_map(|p| {
        let [_, height] = plugin.own_control(p.id)?;
        Some((p.id, None, height as i32))
    });
    let over = Over {
        window: drawn::Window::Comp,
        to_comp: [[1.0, 0.0, 0.0], [0.0, 1.0, 0.0], [0.0, 0.0, 1.0]],
        middle: [960.0, 540.0],
        to_frame: [0.5, 0.0, 0.0, 0.5, 0.0, 0.0],
    };
    let handles = plugin.may_draw_handles();
    let handles = handles.then_some((drawn::HANDLES, Some(over), 540));
    let places: Vec<_> = controls.chain(handles).collect();
    for (param, over, height) in places {
        let ask = |stage: &Stage, action| {
            let request = Request {
                effect: a.effect.clone(),
                time: Time::ZERO,
                action,
                step: None,
            };
            dialog::run(stage, request, 0, |_| {}, || None, None)
        };
        let event = |kind| {
            DialogAction::Event(UiEvent {
                param,
                panel: 1,
                over,
                kind,
                frame: [0, 0, if over.is_some() { 960 } else { 280 }, height],
                scale: 2.0,
                interface: Interface::DARK,
                point: [20, 10],
                clicks: 0,
                modifiers: Modifiers::default(),
            })
        };
        if let Err(e) = ask(&a.stage, event(UiEventKind::Draw)) {
            println!("--> {} {param}: {e}", a.match_name);
            continue;
        }
        let (mut quiet, mut busy, mut wanted) = (Vec::new(), Vec::new(), 0);
        for i in 0..20 {
            let began = std::time::Instant::now();
            let mut answer = ask(&a.stage, event(UiEventKind::Key(SPACE))).unwrap();
            quiet.push(began.elapsed().as_secs_f64() * 1000.0);
            wanted += usize::from(answer.take_ui().is_some_and(|(.., ui)| ui.handled));
            let Some(number) = number else { continue };
            let before = dialog::before(&a.stage);
            let attr = bae_model::effect::param_attr(number);
            let value = bae_model::Value::Float(1.0 + f64::from(i));
            let set = json!({"path":a.effect,"attr":attr,"value":value});
            a.commands
                .execute(&mut a.stage, &a.author, "attr.set", set)
                .unwrap();
            let began = std::time::Instant::now();
            for (_, action) in dialog::questions(&a.stage, before, dialog::By::Edit) {
                let _ = ask(&a.stage, action);
            }
            let _ = ask(&a.stage, event(UiEventKind::Draw));
            let _ = ask(&a.stage, event(UiEventKind::Key(SPACE)));
            busy.push(began.elapsed().as_secs_f64() * 1000.0);
        }
        for (what, mut times) in [("alone", quiet), ("behind a change", busy)] {
            if times.is_empty() {
                continue;
            }
            times.sort_by(f64::total_cmp);
            println!(
                "--> {} {param} {what}: {:.1} ms, the longest {:.1}; {wanted} for the plug-in",
                a.match_name,
                times[times.len() / 2],
                times[times.len() - 1]
            );
        }
    }
    let _ = std::fs::remove_dir_all(&a.dir);
}

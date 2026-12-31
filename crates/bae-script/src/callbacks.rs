//! What a script leaves behind to be called later (controls, tasks, functions
//! of a session) works however often objects are collected: nothing else holds
//! what is only in a function's variables.

use std::sync::RwLock;
use std::sync::atomic::Ordering;
use std::time::{Duration, Instant};

use serde_json::{Value as Json, json};

use super::*;
use crate::native::COLLECT_ALWAYS;

/// Held by the tests that switch [`COLLECT_ALWAYS`]; to read by those it would slow down too much.
pub(crate) static COLLECTING: RwLock<()> = RwLock::new(());

/// A socket that answers what it was sent, once for each time; the rest of
/// the application is not there.
struct Echo(Mutex<Vec<String>>);

impl ScriptApplication for Echo {
    fn locale(&self) -> &'static str {
        "en_US"
    }

    fn call(&self, _: &RunScope, _: &Stage, operation: &str, args: &Json) -> Result<Json, String> {
        let mut sent = self.0.lock().unwrap();
        match operation {
            "socketOpen" => Ok(json!({"id": 7, "host": args["address"]})),
            "socketWrite" => {
                sent.push(args["text"].as_str().unwrap().to_owned());
                Ok(json!(true))
            }
            "socketRead" => Ok(json!({"text": sent.pop().unwrap_or_default(), "eof": false})),
            "menuItem" if args["id"] == 0 => Ok(Json::Null),
            "menuItem" => Ok(json!({"action": "a.menu.command", "params": ""})),
            "post" => {
                sent.push(args.to_string());
                Ok(Json::Null)
            }
            _ => Err(format!("{operation} is not there")),
        }
    }

    fn render_samples(
        &self,
        _: &Stage,
        _: RunChanges<'_>,
        _: &PrimPath,
        _: Time,
        _: &Arc<bae_anim::ImageSamples>,
    ) -> Result<(), String> {
        Ok(())
    }
}

struct Desk {
    windows: ScriptWindows,
    sessions: ScriptSessions,
    commands: CommandRegistry,
    stage: Stage,
}

impl Desk {
    /// `always`: objects are collected wherever they may be.
    fn new(always: bool) -> Self {
        COLLECT_ALWAYS.store(always, Ordering::Relaxed);
        let defs = Arc::new(Registry::<EffectDef>::new());
        let (windows, sessions) = (ScriptWindows::default(), ScriptSessions::default());
        let mut commands = standard_commands(defs.clone());
        let run = RunScript {
            windows: Some(windows.clone()),
            sessions: sessions.clone(),
            application: Some(Arc::new(Echo(Mutex::default()))),
            ..RunScript::standalone(defs)
        };
        commands.register(run).unwrap();
        Desk {
            windows,
            sessions,
            commands,
            stage: Stage::new(),
        }
    }

    fn run(&mut self, params: Json) -> ScriptReport {
        let author = AuthorId::new("user:test").unwrap();
        let out = self
            .commands
            .execute(&mut self.stage, &author, RUN_SCRIPT, params)
            .unwrap();
        serde_json::from_value(out.output).unwrap()
    }

    fn event(&mut self, id: &Json, kind: &str, value: Json) {
        let window = self.windows.windows().remove(0).id;
        let event = json!({"id": id, "kind": kind, "value": value});
        let report = self.run(json!({"window": window, "event": event}));
        assert_eq!(report.error, None, "{kind}");
    }

    /// The control of `kind` in the window, wherever it is.
    fn control(&self, kind: &str) -> Json {
        fn find(node: &Json, kind: &str) -> Option<Json> {
            if node["type"] == kind {
                return Some(node.clone());
            }
            let children = node["children"].as_array()?;
            children.iter().find_map(|c| find(c, kind))
        }
        let window = self.windows.windows().remove(0);
        find(&window.tree, kind).unwrap_or_else(|| panic!("{kind}: {}", window.tree))
    }
}

/// As panels are written: all of it in a function's variables.
const PANEL: &str = r#"(function (thisObj) {
    function build(host) {
        var w = host instanceof Panel ? host : new Window("palette", "Test", undefined, {resizeable: true});
        var state = {clicks: 0, heard: 0, answer: "", kept: []};
        var count = (function () {
            var seen = {};
            return function (what) { seen[what] = (seen[what] || 0) + 1; return seen[what]; };
        })();
        var row = w.add("group");
        var go = row.add("button", undefined, "Go");
        var on = row.add("checkbox", undefined, "On");
        var field = w.add("edittext", undefined, "");
        var list = w.add("dropdownlist", undefined, ["a", "b", "c"]);
        var slide = w.add("slider", undefined, 0, 0, 100);
        var out = w.add("statictext", undefined, "-");
        var socket = new Socket();
        function waste() { for (var i = 0; i < 40; i++) { var t = {i: i, n: [i]}; } return t.n[0]; }
        function show() {
            out.text = [state.clicks, state.heard, state.answer, on.value, field.text,
                list.selection ? list.selection.text : "", Math.round(slide.value),
                state.kept.length, count("shown"), count("resized") - 1, waste()].join("|");
            count.last = {text: out.text};
        }
        go.onClick = function () {
            if (++state.clicks === 1 && !socket.open("127.0.0.1:9", "UTF-8")) throw Error(socket.error);
            socket.write("message " + state.clicks);
            state.answer = socket.read();
            state.kept.push({n: state.clicks, by: this});
            show();
        };
        go.addEventListener("click", function (e) { if (e.target === go) state.heard++; });
        on.onClick = field.onChange = list.onChange = slide.onChange = function () { waste(); show(); };
        w.onResizing = w.onResize = function () { count("resized"); this.layout.resize(); show(); };
        return w;
    }
    var w = build(thisObj);
    if (w instanceof Window) { w.center(); w.show(); } else w.layout.layout(true);
})(this);"#;

fn click_through(desk: &mut Desk) -> Vec<String> {
    let mut shown = Vec::new();
    for i in 0..100 {
        let mut act = |kind: &str, event: &str, value: Json| {
            let id = desk.control(kind)["id"].clone();
            desk.event(&id, event, value);
        };
        act("button", "onClick", Json::Null);
        if i % 10 != 9 {
            continue;
        }
        act("checkbox", "onClick", json!(i % 2 == 0));
        act("edittext", "onChanging", json!(format!("text {i}")));
        act("edittext", "onChange", json!(format!("text {i}")));
        act("dropdownlist", "onChange", json!(i % 3));
        act("slider", "onChange", json!(i));
        let window = desk.windows.windows().remove(0);
        desk.event(&window.tree["id"], "onResize", Json::Null);
        shown.push(
            desk.control("statictext")["text"]
                .as_str()
                .unwrap()
                .to_owned(),
        );
    }
    shown
}

#[test]
fn a_panel_and_a_window_work_after_their_script_ended() {
    let _turn = COLLECTING.write().unwrap_or_else(|e| e.into_inner());
    let folder = tempfile::tempdir().unwrap();
    let file = folder.path().join("Test.jsx");
    std::fs::write(&file, PANEL).unwrap();
    let mut all = Vec::new();
    for always in [false, true] {
        let mut desk = Desk::new(always);
        let program = Arc::new(PanelProgram::new(file.clone()));
        desk.windows.register_panel("test".into(), program);
        let opened = desk.run(json!({"source": "", "panel": "test", "interactive": true}));
        assert_eq!(opened.error, None);
        all.push(click_through(&mut desk));

        let mut desk = Desk::new(always);
        let opened = desk.run(json!({"source": PANEL, "interactive": true}));
        assert_eq!(opened.error, None);
        all.push(click_through(&mut desk));
    }
    COLLECT_ALWAYS.store(false, Ordering::Relaxed);
    assert_eq!(
        all[0][9],
        "100|100|message 100|false|text 99|a|99|100|150|159|39"
    );
    assert!(all.iter().all(|shown| *shown == all[0]));
}

/// What `onDraw` draws goes with the control, drawn again when the pointer comes and presses;
/// listeners hear where that was.
#[test]
fn a_script_draws_its_controls() {
    let source = r#"var w = new Window("palette", "T"), b = w.add("button", undefined, "Go"), said = [];
        b.preferredSize = [90, 30];
        b.onDraw = function (state) {
            with (this) {
                graphics.newPath(); graphics.rectPath(0, 0, size[0], size[1]);
                graphics.fillPath(graphics.newBrush(graphics.BrushType.SOLID_COLOR, state.mouseOver ? [1, 0, 0, 1] : [0, 0, 1]));
                graphics.newPath(); graphics.moveTo(5, 5); graphics.lineTo(10, 15);
                graphics.strokePath(graphics.newPen(graphics.PenType.SOLID_COLOR, [1, 1, 1, 0.5], 2));
                if (state.leftButtonPressed) graphics.drawOSControl();
                graphics.drawString(text, graphics.newPen(graphics.PenType.SOLID_COLOR, [1, 1, 1, 1], 1), 8, 6, ScriptUI.newFont("Arial", "BOLD", 14));
            }
        };
        b.addEventListener("mousedown", function (e) { said.push(e.type + e.clientX + "," + e.clientY); });
        b.addEventListener("mouseup", function (e) { said.push(e.type); });
        b.onClick = function () { alert(said.join() + " " + String(this.graphics.measureString("Go")[1] > 10)); };
        var title = w.add("statictext", undefined, "Title"); title.graphics.font = ScriptUI.newFont("Arial", ScriptUI.FontStyle.BOLD, 24);
        w.add("edittext").graphics.font = ScriptUI.newFont("Arial-ItalicMT:10");
        var broken = w.add("group"); broken.onDraw = function () { nothing.at.all; };
        w.show();"#;
    let mut desk = Desk::new(false);
    let opened = desk.run(json!({"source": source, "interactive": true}));
    assert_eq!(opened.error, None);
    let title = desk.control("statictext");
    assert_eq!(
        title["font"],
        json!({"size": 24, "bold": true, "italic": false})
    );
    let of = |v: &Json| v.as_f64().unwrap();
    assert!(
        of(&title["size"][0]) > 45.0 && of(&title["size"][1]) > 30.0,
        "{title}"
    );
    assert_eq!(
        desk.control("edittext")["font"],
        json!({"size": 10, "bold": false, "italic": true})
    );
    let button = desk.control("button");
    let blue = json!({"path": [["rectPath", 0, 0, 90, 30]], "fill": [0, 0, 1, 1]});
    let line =
        json!({"path": [["moveTo", 5, 5], ["lineTo", 10, 15]], "line": [1, 1, 1, 0.5], "width": 2});
    let text = json!({"text": "Go", "color": [1, 1, 1, 1], "at": [8, 6], "font": 14, "bold": true});
    assert_eq!(button["draw"], json!([blue, line, text]));
    assert_eq!(
        (&button["hover"], &button["presses"]),
        (&json!(true), &json!(true))
    );
    let id = button["id"].clone();
    desk.event(&id, "mouseover", json!([1, 1]));
    assert_eq!(
        desk.control("button")["draw"][0]["fill"],
        json!([1, 0, 0, 1])
    );
    desk.event(&id, "mousedown", json!([12, 7]));
    assert_eq!(desk.control("button")["draw"][2], json!({"os": true}));
    let window = desk.windows.windows().remove(0);
    let event = json!({"id": id, "kind": "onClick", "value": null});
    let clicked = desk.run(json!({"window": window.id, "event": event}));
    assert_eq!(clicked.alerts, ["mousedown12,7,mouseup true"]);
    assert_eq!(desk.control("button")["draw"].as_array().unwrap().len(), 3);
}

/// A curve editor's handle: held, it follows the pointer, also beside its control, and lets go.
#[test]
fn a_handle_follows_the_pointer_until_it_is_let_go() {
    let source = r#"var w = new Window("palette", "T"), g = w.add("group"), said = [], held = false; g.preferredSize = [120, 40];
        g.addEventListener("mousedown", function (e) { held = true; });
        g.addEventListener("mousemove", function (e) { said.push((held ? "drag " : "over ") + e.clientX + "," + e.clientY); });
        g.addEventListener("mouseup", function (e) { held = false; alert(said.join("; ") + "; up " + e.clientX + "," + e.clientY); });
        w.show();"#;
    let mut desk = Desk::new(false);
    let opened = desk.run(json!({"source": source, "interactive": true}));
    assert_eq!(opened.error, None);
    let group = desk.control("group");
    let listens = ["hover", "presses", "moves"].map(|of| group[of] == true);
    assert_eq!(listens, [false, true, true]);
    let id = group["id"].clone();
    for (kind, at) in [
        ("mousemove", json!([5, 6])),
        ("mousedown", json!([5, 6])),
        ("mousemove", json!([40, 9])),
        ("mousemove", json!([-20, -8])),
    ] {
        desk.event(&id, kind, at);
    }
    let window = desk.windows.windows().remove(0);
    let up = json!({"id": id, "kind": "mouseup", "value": [-21, -8]});
    let last = desk.run(json!({"window": window.id, "event": up}));
    assert_eq!(last.alerts, ["over 5,6; drag 40,9; drag -20,-8; up -21,-8"]);
}

/// The keys, the focus, lists with columns, and `onClose`, which can keep the window.
#[test]
fn a_window_hears_keys_and_is_asked_before_it_closes() {
    let source = r#"var w = new Window("palette", "T"), e = w.add("edittext", undefined, "5"), said = [], asked = 0;
        var list = w.add("listbox", undefined, undefined, {numberOfColumns: 2, showHeaders: true, columnTitles: ["Name", "Size"], columnWidths: [60, 40]});
        var item = list.add("item", "one"); item.subItems[0].text = "12"; list.add("item", "two");
        e.addEventListener("keydown", function (k) { if (k.keyName === "Up") this.text = String(Number(this.text) + (k.shiftKey ? 10 : 1)); });
        e.onEnterKey = function () { said.push("enter " + this.text); };
        e.onActivate = function () { said.push("active " + this.active); };
        list.onDoubleClick = function () { said.push("double " + this.selection.text); };
        w.onClose = function () { alert(said.join()); return ++asked > 1; };
        e.active = true;
        w.show();"#;
    let mut desk = Desk::new(false);
    let opened = desk.run(json!({"source": source, "interactive": true}));
    assert_eq!(opened.error, None);
    let (edit, list) = (desk.control("edittext"), desk.control("listbox"));
    assert_eq!((&edit["focus"], &edit["keys"]), (&json!(1), &json!(true)));
    assert_eq!(list["items"], json!([["one", "12"], ["two", ""]]));
    assert_eq!(
        list["columns"],
        json!({"widths": [60, 40], "titles": ["Name", "Size"]})
    );
    let window = desk.windows.windows().remove(0).id;
    let mut tell = |id: &Json, kind: &str, value: Json, shift: bool| {
        let event = json!({"id": id, "kind": kind, "value": value, "modifiers": {"shift": shift}});
        let report = desk.run(json!({"window": window, "event": event}));
        assert_eq!(report.error, None, "{kind}");
    };
    tell(&edit["id"], "onActivate", Json::Null, false);
    tell(&edit["id"], "keydown", json!("Up"), false);
    tell(&edit["id"], "keydown", json!("Up"), true);
    tell(&edit["id"], "keydown", json!("Down"), false);
    tell(&edit["id"], "onEnterKey", json!("16"), false);
    tell(&list["id"], "onChange", json!(1), false);
    tell(&list["id"], "onDoubleClick", json!(1), false);
    assert_eq!(desk.control("edittext")["text"], "16");
    let close = |desk: &mut Desk| desk.run(json!({"window": window, "event": {"close": true}}));
    assert_eq!(close(&mut desk).alerts, ["active true,enter 16,double two"]);
    assert_eq!(desk.windows.windows().len(), 1);
    close(&mut desk);
    assert!(desk.windows.windows().is_empty());
}

/// A panel whose controls fill it hears how large its place is and lays them out for that, larger
/// and smaller, as in AE; rows it adds later go into the same place. One that does not listen
/// stays as it was.
#[test]
fn a_panel_lays_itself_out_for_the_place_it_has() {
    let _turn = COLLECTING.read().unwrap_or_else(|e| e.into_inner());
    let folder = tempfile::tempdir().unwrap();
    let file = folder.path().join("Fill.jsx");
    let source = |listens: bool| {
        let listens = match listens {
            true => "w.onResizing = w.onResize = function () { heard++; this.layout.resize(); };",
            false => "",
        };
        format!(
            r#"(function (w) {{
                var heard = 0;
                w.orientation = "column"; w.alignChildren = ["fill", "top"];
                var more = w.add("button", undefined, "More");
                var text = w.add("edittext", undefined, "", {{multiline: true}}); text.alignment = ["fill", "fill"];
                var row = w.add("group"); row.alignment = ["fill", "bottom"]; row.alignChildren = ["fill", "center"];
                row.add("checkbox", undefined, "A"); row.add("slider", undefined, 0, 0, 9);
                more.onClick = function () {{ w.add("progressbar"); w.layout.layout(true); more.text = String(heard); }};
                {listens}
                w.layout.layout(true);
            }})(this);"#
        )
    };
    let place = |node: &Json| -> [f64; 4] {
        let n = |v: &Json| v.as_f64().unwrap_or(-1.0);
        let (at, size) = (&node["at"], &node["size"]);
        [n(&at[0]), n(&at[1]), n(&size[0]), n(&size[1])]
    };
    for listens in [true, false] {
        std::fs::write(&file, source(listens)).unwrap();
        let mut desk = Desk::new(false);
        let program = Arc::new(PanelProgram::new(file.clone()));
        desk.windows.register_panel("fill".into(), program);
        let opened = desk.run(json!({"source": "", "panel": "fill", "interactive": true}));
        assert_eq!(opened.error, None);
        let root = desk.windows.windows().remove(0).tree.clone();
        if !listens {
            let before = place(&desk.control("button"));
            desk.event(&root["id"], "onResize", json!([420.0, 300.0]));
            assert_eq!(place(&desk.control("button")), before);
            continue;
        }
        for [width, height] in [[420.0, 300.0], [200.0, 180.0]] {
            desk.event(&root["id"], "onResize", json!([width, height]));
            let now = desk.windows.windows().remove(0).tree.clone();
            assert_eq!(place(&now), [0.0, 0.0, width, height]);
            let [x, y, w, h] = place(&desk.control("button"));
            assert_eq!((x, y, w), (5.0, 5.0, width - 10.0), "from edge to edge");
            let text = place(&desk.control("edittext"));
            assert_eq!(
                (text[0], text[1], text[2]),
                (5.0, y + h + 10.0, width - 10.0)
            );
            let row = place(&desk.control("group"));
            assert_eq!(row[1] + row[3], height - 5.0, "at the lower edge");
            assert_eq!(text[1] + text[3] + 10.0, row[1], "the text has the rest");
            let (a, b) = (
                place(&desk.control("checkbox")),
                place(&desk.control("slider")),
            );
            assert_eq!(b[0] + b[2], row[2], "both share the row");
            assert_eq!(b[0], a[0] + a[2] + 10.0);
        }
        let more = desk.control("button")["id"].clone();
        desk.event(&more, "onClick", Json::Null);
        assert_eq!(desk.control("button")["text"], "2", "once for each size");
        let now = desk.windows.windows().remove(0).tree.clone();
        assert_eq!(
            place(&now),
            [0.0, 0.0, 200.0, 180.0],
            "the place is as large as before"
        );
        let [_, y, w, h] = place(&desk.control("progressbar"));
        assert!(w == 190.0 && y + h <= 175.0, "in it: {y} {w} {h}");
    }
}

/// A task calls the functions of the script that scheduled it, as in AE, where
/// all of them are in one engine: with a window or a panel, after it was
/// closed, and without one.
#[test]
fn a_task_runs_where_it_was_scheduled() {
    let tick = r#"var ticks = 0, out = null;
        function tick() { alert("tick " + (++ticks)); if (out) out.text = String(ticks); if (ticks === 3) app.cancelTask(timer); }
        var timer = app.scheduleTask("tick()", 10, true);
        app.scheduleTask("missing()", 0, false);"#;
    let window = r#"var w = new Window("palette", "T"); out = w.add("statictext", undefined, "0");
        w.add("button", undefined, "Close").onClick = function () { w.close(); };
        w.add("checkbox", undefined, "Ask").onClick = function () { this.text = String(confirm("Go on?")); };
        w.show();"#;
    let due = |desk: &mut Desk| -> Vec<ScriptReport> {
        std::thread::sleep(Duration::from_millis(20));
        let (due, _) = desk.sessions.due_tasks(Instant::now());
        due.into_iter().map(|task| desk.run(task)).collect()
    };
    let alerts = |reports: &[ScriptReport]| -> Vec<String> {
        reports.iter().flat_map(|r| r.alerts.clone()).collect()
    };
    for (interactive, windowed) in [(false, false), (true, false), (true, true)] {
        let mut desk = Desk::new(false);
        let source = format!("{tick}{}", if windowed { window } else { "" });
        let begun = desk.run(json!({"source": source, "interactive": interactive}));
        assert_eq!((begun.error, begun.alerts), (None, vec![]));
        assert_eq!(desk.windows.windows().len(), usize::from(windowed));
        let first = due(&mut desk);
        assert_eq!(alerts(&first), ["tick 1"]);
        let errors: Vec<_> = first.iter().filter_map(|r| r.error.clone()).collect();
        assert!(
            errors.len() == 1 && errors[0].contains("missing"),
            "{errors:?}"
        );
        assert_eq!(alerts(&due(&mut desk)), ["tick 2"]);
        if windowed {
            assert_eq!(desk.control("statictext")["text"], "2");
            let close = desk.control("button")["id"].clone();
            desk.event(&close, "onClick", Json::Null);
            assert!(desk.windows.windows().is_empty());
        }
        // The last one: nothing is left.
        assert_eq!(alerts(&due(&mut desk)), ["tick 3"]);
        assert_eq!(due(&mut desk).len(), 0);
        assert_eq!(desk.sessions.due_tasks(Instant::now()), (vec![], None));
    }
}

/// No task runs while its script waits in a dialog; and those of a panel go on
/// when it is closed (both as measured in AE 26.2).
#[test]
fn tasks_wait_for_a_dialog_and_outlive_a_panel() {
    let folder = tempfile::tempdir().unwrap();
    let file = folder.path().join("Test.jsx");
    let source = r#"(function (panel) {
        var ticks = 0;
        $.global.tick = function () { alert("tick " + (++ticks) + " " + panel.visible); if (ticks === 4) app.cancelTask(timer); };
        var timer = app.scheduleTask("tick()", 1000, true);
        panel.add("button", undefined, "Ask").onClick = function () {
            app.scheduleTask("tick()", 1, false);
            alert(String(confirm("Go on?")));
        };
        panel.layout.layout(true);
    })(this);"#;
    std::fs::write(&file, source).unwrap();
    let mut desk = Desk::new(false);
    let program = Arc::new(PanelProgram::new(file));
    desk.windows.register_panel("test".into(), program);
    let opened = desk.run(json!({"source": "", "panel": "test", "interactive": true}));
    assert_eq!(opened.error, None);
    let button = desk.control("button")["id"].clone();
    desk.event(&button, "onClick", Json::Null);
    let window = desk.windows.windows().remove(0);
    assert_eq!(window.tree["type"], "dialog");
    let mut now = Instant::now() + Duration::from_millis(500);
    // Not now …
    let (due, _) = desk.sessions.due_tasks(now);
    assert_eq!(due.len(), 1);
    let report = desk.run(due[0].clone());
    assert_eq!((report.error, report.alerts), (None, vec![]));
    // … but once the dialog is closed.
    let ok = window.tree["children"][1]["children"][0]["id"].clone();
    let event = json!({"id": ok, "kind": "onClick"});
    let answered = desk.run(json!({"window": window.id, "event": event}));
    assert_eq!(answered.alerts, ["true"]);
    let mut tick = || {
        let (due, _) = desk.sessions.due_tasks(now);
        now += Duration::from_secs(1);
        let reports = due.into_iter().map(|task| desk.run(task));
        reports.flat_map(|r| r.alerts).collect::<Vec<_>>()
    };
    assert_eq!(tick(), ["tick 1 true"]);
    assert_eq!(tick(), ["tick 2 true"]);
    let told = desk.windows.close_panel("test", &desk.sessions);
    assert_eq!(told.len(), 1);
    assert_eq!(desk.run(told[0].clone()).error, None);
    assert!(desk.windows.windows().is_empty());
    assert_eq!(desk.windows.close_panel("test", &desk.sessions).len(), 0);
    let mut tick = || {
        let (due, _) = desk.sessions.due_tasks(now);
        now += Duration::from_secs(1);
        let reports = due.into_iter().map(|task| desk.run(task));
        reports.flat_map(|r| r.alerts).collect::<Vec<_>>()
    };
    assert_eq!(tick(), ["tick 3 false"]);
    assert_eq!(tick(), ["tick 4 false"]);
    assert_eq!(desk.sessions.due_tasks(now), (vec![], None));

    // Without tasks the script ends with its panel.
    std::fs::write(
        folder.path().join("Test.jsx"),
        "this.add('group'); this.layout.layout(true);",
    )
    .unwrap();
    desk.run(json!({"source": "", "panel": "test", "interactive": true}));
    assert_eq!(desk.windows.windows().len(), 1);
    assert_eq!(desk.windows.close_panel("test", &desk.sessions).len(), 0);
    assert!(desk.windows.windows().is_empty());
}

/// An error ends a script, but not its tasks and its window (as measured in
/// AE 26.2): it is told once.
#[test]
fn a_script_with_an_error_keeps_its_tasks_and_window() {
    let tasks = "function tick() { alert('ticked'); } app.scheduleTask('tick()', 1, false);";
    let window = "var w = new Window('palette', 'T'); w.add('button', undefined, 'Go').onClick = function () { alert('went'); }; w.show();";
    let error = "nothing.at.all();";
    for (source, windows, ticks) in [
        (format!("{tasks} {error}"), 0, 1),
        (format!("{window} {error}"), 1, 0),
        (format!("{tasks} {window} {error}"), 1, 1),
        (error.to_owned(), 0, 0),
    ] {
        let mut desk = Desk::new(false);
        let begun = desk.run(json!({"source": source, "interactive": true}));
        let told = begun.error.unwrap();
        assert!(
            told.contains("nothing") && told.contains("line 1"),
            "{told}"
        );
        assert_eq!(desk.windows.windows().len(), windows, "{source}");
        std::thread::sleep(Duration::from_millis(5));
        let (due, _) = desk.sessions.due_tasks(Instant::now());
        assert_eq!(due.len(), ticks, "{source}");
        for task in due {
            let report = desk.run(task);
            assert_eq!(
                (report.error, report.alerts),
                (None, vec!["ticked".to_owned()])
            );
        }
        if windows == 1 {
            let button = desk.control("button")["id"].clone();
            desk.event(&button, "onClick", Json::Null);
        }
    }
}

/// A script that is run again and again, with a task that repeats each time.
#[test]
fn scripts_that_wait_for_tasks_are_limited() {
    let mut desk = Desk::new(false);
    let source = "function tick() { alert('ticked'); } app.scheduleTask('tick()', 1, true);";
    let run = json!({"source": source, "interactive": true});
    for _ in 0..32 {
        assert_eq!(desk.run(run.clone()).error, None);
    }
    let error = desk.run(run.clone()).error.unwrap();
    assert!(error.contains("app.scheduleTask"), "{error}");
    std::thread::sleep(Duration::from_millis(5));
    // The tasks of the others go on, in as many engines.
    for _ in 0..2 {
        let later = Instant::now() + Duration::from_secs(1);
        let (due, _) = desk.sessions.due_tasks(later);
        assert_eq!(due.len(), 32);
        assert!(
            due.into_iter()
                .all(|task| desk.run(task).alerts == ["ticked"])
        );
        std::thread::sleep(Duration::from_millis(1100));
    }
    // And a script with a window still opens.
    let window = "var w = new Window('palette', 'T'); w.show();";
    let opened = desk.run(json!({"source": window, "interactive": true}));
    assert_eq!((opened.error, desk.windows.windows().len()), (None, 1));
}

/// Tasks, what another program asks of a session (`AEGP_ExecuteScript`, a
/// CEP page's `evalScript`), and scripts run one after the other in the main
/// engine: functions made in an earlier run are called.
#[test]
fn functions_of_an_earlier_run_are_called() {
    let define = r#"(function () {
        var ticks = 0, kept = [], socket = new Socket();
        socket.open("127.0.0.1:9");
        $.global.handlers = {
            tick: function () {
                kept.push({n: ++ticks, tell: function () { return this.n; }});
                socket.write("tick " + ticks);
                for (var i = 0; i < 50; i++) { var waste = {i: [i]}; }
            },
            told: function () { return ticks + "|" + kept[kept.length - 1].tell() + "|" + socket.read(); }
        };
    })();"#;
    let _turn = COLLECTING.write().unwrap_or_else(|e| e.into_inner());
    let tell = "handlers.told()";
    for always in [false, true] {
        let mut desk = Desk::new(always);
        let session = |source: &str| json!({"source": source, "session": "main"});
        let task = "app.scheduleTask('handlers.tick()', 1, true);";
        let begun = desk.run(session(&format!("{define} {task}")));
        assert_eq!(begun.error, None);
        let later = Instant::now() + Duration::from_secs(1);
        for i in 0..100 {
            let (due, _) = desk.sessions.due_tasks(later + Duration::from_secs(i));
            assert_eq!(due.len(), 1);
            assert_eq!(desk.run(due[0].clone()).error, None);
        }
        assert_eq!(desk.run(session(tell)).result, "100|100|tick 100");

        // (A thread of its own: the engine stays with it.)
        std::thread::spawn(move || {
            let mut desk = Desk::new(always);
            assert_eq!(desk.run(json!({"source": define})).error, None);
            for _ in 0..100 {
                assert_eq!(desk.run(json!({"source": "handlers.tick()"})).error, None);
            }
            assert_eq!(desk.run(json!({"source": tell})).result, "100|100|tick 100");
        })
        .join()
        .unwrap();
    }
    COLLECT_ALWAYS.store(false, Ordering::Relaxed);
}

/// A script waits for the menu command it chose and goes on with what that did, in one undo
/// step; what it told before is in the report at its end. Who does not say that it does such
/// commands gets those of a session after the run.
#[test]
fn a_script_waits_for_its_menu_command() {
    let _turn = COLLECTING.read().unwrap_or_else(|e| e.into_inner());
    let mut desk = Desk::new(false);
    let source = "alert('begun'); app.beginUndoGroup('Both'); var before = app.project.numItems;
        app.project.items.addComp('Mine', 100, 100, 1, 1, 25); app.executeCommand(7);
        var after = app.project.numItems; alert('goes on'); app.endUndoGroup(); before + ' ' + after";
    for how in [
        json!({"source": source, "session": "main", "waits": true}),
        json!({"source": source, "interactive": true, "waits": true}),
    ] {
        let mut params = how.clone();
        let report = desk.run(params.clone());
        let waits = report.waits.expect("it waits");
        assert_eq!((waits.menu, report.alerts.len()), (7, 0));
        assert_eq!(waits.window.is_some(), how["session"].is_null());
        if waits.window.is_none() {
            // Nothing else runs in its engine meanwhile.
            let other = desk.run(json!({"source": "1", "session": "main"}));
            let error = other.error.unwrap_or_default();
            assert!(error.contains("waits for a menu command"), "{error}");
        }
        // The command, as part of the script's step.
        let author = AuthorId::new("user:test").unwrap();
        desk.stage
            .transact(&author, "New Comp", |tx| {
                tx.join_undo_group(waits.step);
                let env = ScriptEnv {
                    commands: &|id| desk.commands.get(id).cloned(),
                    effects: &|_| None,
                    active_comp: None,
                    selected_layers: Vec::new(),
                    time: Time::ZERO,
                    time_limit: None,
                    view: None,
                };
                let made = "app.project.items.addComp('Of the menu', 100, 100, 1, 1, 25);";
                Ok::<_, CommandError>(run_in(tx, &env, "menu", made))
            })
            .unwrap();
        assert_eq!(desk.comps(), 2);
        waits.goes_on(&mut params);
        let report = desk.run(params);
        assert_eq!((report.error, report.waits), (None, None));
        assert_eq!(report.result, "0 2");
        assert_eq!(report.alerts, ["begun", "goes on"]);
        assert_eq!(report.undo_group.as_deref(), Some("Both"));
        assert!(desk.windows.windows().is_empty());
        assert!(desk.undo());
        assert_eq!(desk.comps(), 0);
        assert!(!desk.undo());
    }

    let report = desk.run(json!({"source": source, "session": "main"}));
    assert_eq!((report.error, report.waits), (None, None));
    assert_eq!(report.result, "0 1");
}

/// A script an AI runs gets an error for a menu command of the user's, however it is run; nothing
/// is done later. A number that is no command is told in the log.
#[test]
fn an_ais_script_chooses_nothing_from_the_menus() {
    let _turn = COLLECTING.read().unwrap_or_else(|e| e.into_inner());
    let mut desk = Desk::new(false);
    for how in [
        json!({}),
        json!({"session": "main"}),
        json!({"interactive": true}),
    ] {
        let mut params = how.clone();
        params["source"] = json!("app.executeCommand(7); 'went on'");
        params["by_agent"] = json!(true);
        let report = desk.run(params);
        let error = report.error.unwrap_or_default();
        assert!(error.contains(NO_MENU_COMMANDS), "{how}: {error}");
        assert!(desk.windows.windows().is_empty());
    }
    let source = "app.executeCommand(0); 'went on'";
    let report = desk.run(json!({"source": source, "session": "main", "waits": true}));
    assert_eq!((report.error, report.waits), (None, None));
    assert_eq!(report.result, "went on");
    let line = "app.executeCommand(0): BAE has no such command, nothing was done";
    assert_eq!(report.log, [line]);
}

impl Desk {
    fn undo(&mut self) -> bool {
        let author = AuthorId::new("user:test").unwrap();
        self.stage.undo(&author).is_some()
    }

    fn comps(&self) -> usize {
        bae_motion::query::comps(&self.stage).len()
    }

    /// Lets the script that runs go on until it waits or ends, as the UI does
    /// after each frame. What it told, and how often the UI drew.
    fn go_on(&mut self) -> (ScriptReport, usize) {
        let (from, mut frames) = (Instant::now(), 0);
        loop {
            let window = self.windows.windows().remove(0);
            assert!(window.is_running(), "{}", window.tree);
            let report = self.run(json!({"window": window.id, "event": go_on(), "name": "Long"}));
            frames += 1;
            let mut windows = self.windows.windows().into_iter();
            if !windows.any(|w| w.is_running()) {
                return (report, frames);
            }
            assert_eq!(report.alerts, Vec::<String>::new(), "told too early");
            assert!(from.elapsed().as_secs() < 60, "it does not end");
        }
    }
}

/// A script the user started is not stopped for taking long, and lets the window
/// draw meanwhile. All of it is one undo step, and it tells what it has to at
/// its end.
#[test]
fn a_script_of_the_user_takes_as_long_as_it_takes() {
    let source = r#"
        function work(ms) { var t = new Date().getTime(); while (new Date().getTime() - t < ms) {} }
        alert("first");
        for (var i = 0; i < 8; i++) { app.project.items.addComp("C" + i, 64, 64, 1, 1, 24); work(250); }
        alert("comps: " + app.project.numItems);"#;
    let mut desk = Desk::new(false);
    let run = json!({"source": source, "interactive": true, "name": "Long"});
    // The time limit is there for all others.
    let mut limited = run.clone();
    limited["time_limit"] = json!(0.3);
    let error = desk.run(limited).error.unwrap();
    assert_eq!(error, "the script was stopped after 0.3 seconds");
    assert!(desk.comps() < 8 && desk.undo());

    let mut by_user = run;
    by_user["by_user"] = json!(true);
    let from = Instant::now();
    let begun = desk.run(by_user);
    let alone = from.elapsed();
    assert!(
        alone > Duration::from_millis(900) && alone < Duration::from_millis(1900),
        "{alone:?}"
    );
    assert_eq!((begun.error, begun.alerts), (None, vec![]));
    let window = desk.windows.windows().remove(0);
    assert_eq!((window.is_running(), &*window.script), (true, "Long"));
    let (report, frames) = desk.go_on();
    assert_eq!((report.error, report.name.as_str()), (None, "Long"));
    assert_eq!(report.alerts, ["first", "comps: 8"]);
    assert!(frames >= 3, "{frames}");
    assert!(desk.windows.windows().is_empty());
    assert_eq!(desk.comps(), 8);
    assert!(desk.undo());
    assert_eq!(desk.comps(), 0);
}

/// Stopping ends a script whatever it does to go on. What it did stays, as one
/// undo step.
#[test]
fn the_user_stops_a_script() {
    let begin = "app.project.items.addComp('A', 64, 64, 1, 1, 24); ";
    for endless in [
        "while (true) {}",
        "while (true) { try { while (true) {} } catch (e) {} finally { continue; } }",
        "while (true) { try { app.project.numItems; } catch (e) {} }",
        "while (true) { try { $.sleep(1e9); } catch (e) {} }",
        "function again() { try { again(); } finally { again(); } } again();",
    ] {
        let mut desk = Desk::new(false);
        let source = format!("{begin}{endless}");
        let begun = desk.run(json!({"source": source, "interactive": true, "by_user": true}));
        assert_eq!(begun.error, None, "{endless}");
        let id = desk.windows.windows().remove(0).id;
        desk.windows.stop(id);
        let from = Instant::now();
        let (report, _) = desk.go_on();
        assert!(from.elapsed().as_secs() < 5, "{endless}");
        assert_eq!((report.error, report.alerts), (None, vec![]), "{endless}");
        assert!(desk.windows.windows().is_empty(), "{endless}");
        assert_eq!(desk.comps(), 1, "{endless}");
        assert!(desk.undo());
        assert_eq!(desk.comps(), 0, "{endless}");
    }
}

/// What a button does is stopped, and its window stays: also the button that was
/// clicked at the same moment as the field lost the focus.
#[test]
fn a_window_outlives_what_was_stopped() {
    let source = r#"
        var w = new Window("palette", "T"), out = w.add("statictext", undefined, "0"), n = 0;
        var field = w.add("edittext", undefined, "");
        field.onChange = function () { try { while (true) {} } catch (e) { out.text = "caught"; } };
        w.add("button", undefined, "Go").onClick = function () { out.text = String(++n); };
        w.show();"#;
    let mut desk = Desk::new(false);
    let opened = desk.run(json!({"source": source, "interactive": true, "by_user": true}));
    assert_eq!(opened.error, None);
    let id = desk.windows.windows().remove(0).id;
    let field = desk.control("edittext")["id"].clone();
    let button = desk.control("button")["id"].clone();
    let mut tell = |kind: &str, control: &Json| {
        let event = json!({"id": control, "kind": kind, "value": "x"});
        let report = desk.run(json!({"window": id, "event": event, "by_user": true}));
        assert_eq!(report.error, None);
    };
    tell("onChanging", &field);
    tell("onChange", &field);
    tell("onClick", &button);
    let window = desk.windows.windows().remove(0);
    assert!(window.is_running());
    assert_eq!(window.behind.unwrap()["type"], "palette");
    assert_eq!(desk.windows.postponed(), Vec::<Json>::new());
    desk.windows.stop(id);
    let (report, _) = desk.go_on();
    assert_eq!(report.error, None);
    assert_eq!(desk.control("statictext")["text"], "0");
    let later = desk.windows.postponed();
    assert_eq!(later.len(), 1);
    assert_eq!(desk.run(later[0].clone()).error, None);
    assert_eq!(desk.control("statictext")["text"], "1");
    desk.event(&button, "onClick", Json::Null);
    assert_eq!(desk.control("statictext")["text"], "2");
}

/// A palette opens another, and both are there: each answers, a dialog shows over them, and the
/// one that is closed first leaves the other (AE 26.2.1).
#[test]
fn a_script_has_several_windows() {
    let source = r#"
        var a = new Window("palette", "A"), told = a.add("statictext", undefined, "-"), b = new Window("palette", "B");
        b.add("checkbox", undefined, "On").onClick = function () { told.text = "b " + this.value; };
        a.add("button", undefined, "Go").onClick = function () { b.show(); told.text = String(Window.find("palette", "B") === b); };
        b.add("slider", undefined, 0, 0, 10).onChange = function () { told.text = String(confirm("Sure?")); };
        a.show();"#;
    let mut desk = Desk::new(false);
    let opened = desk.run(json!({"source": source, "interactive": true}));
    assert_eq!(opened.error, None);
    let tree = |desk: &Desk| desk.windows.windows().remove(0).tree;
    let titles = |tree: &Json| {
        let others = tree["others"].as_array().cloned().unwrap_or_default();
        let all = std::iter::once(tree.clone()).chain(others);
        all.map(|w| w["text"].as_str().unwrap().to_owned())
            .collect::<Vec<_>>()
    };
    let of = |tree: &Json, kind: &str| {
        let children = tree["others"][0]["children"].as_array().unwrap();
        children.iter().find(|c| c["type"] == kind).unwrap()["id"].clone()
    };
    assert_eq!(titles(&tree(&desk)), ["A"]);
    let go = desk.control("button")["id"].clone();
    desk.event(&go, "onClick", Json::Null);
    let both = tree(&desk);
    assert_eq!(titles(&both), ["A", "B"]);
    assert_eq!(desk.control("statictext")["text"], "true");
    desk.event(&of(&both, "checkbox"), "onClick", json!(true));
    assert_eq!(desk.control("statictext")["text"], "b true");
    // A question: over both.
    desk.event(&of(&both, "slider"), "onChange", json!(3));
    assert_eq!(titles(&tree(&desk)), ["Confirm", "A", "B"]);
    let ok = desk.control("button")["id"].clone();
    desk.event(&ok, "onClick", Json::Null);
    assert_eq!(titles(&tree(&desk)), ["A", "B"]);
    assert_eq!(desk.control("statictext")["text"], "true");
    // The first is closed, the other goes on until it is, too.
    let window = desk.windows.windows().remove(0).id;
    let mut close = |of: &Json| {
        let event = json!({"close": true, "id": of["id"]});
        desk.run(json!({"window": window, "event": event}))
    };
    assert_eq!(close(&both).error, None);
    assert_eq!(close(&both["others"][0]).error, None);
    assert!(desk.windows.windows().is_empty());
}

/// After Effects lets scripts use hundreds of megabytes.
#[test]
fn a_script_may_use_much_memory() {
    let source = r#"
        var s = "0123456789abcdef", all = [];
        while (s.length < 1 << 20) s += s;
        for (var i = 0; i < 160; i++) all.push(s + i);
        all.length + "|" + all[159].length"#;
    let report = Desk::new(false).run(json!({"source": source, "interactive": true}));
    assert_eq!((report.error, report.result), (None, json!("160|1048579")));
}

/// What a script gives a command, and its result, the host has as a copy: that
/// counts, too. A list of the same list again and again takes no memory in the
/// script and any amount as a copy, and one in itself had ended the program.
#[test]
fn what_a_script_hands_over_is_limited() {
    let give = |list: &str| format!("{list} bae.commands.invoke('comp.create', {{name: a}}); 1");
    let shared = "var a = [1, 2, 3, 4]; for (var i = 0; i < 20; i++) a = [a, a, a, a];";
    let sparse = "var a = new Array(4294967295);";
    let inside = "var a = []; a[0] = {of: a};";
    let deep = "var a = 1; for (var i = 0; i < 100000; i++) a = [a];";
    for (list, why) in [
        (shared, "Out of memory"),
        (sparse, "Out of memory"),
        (inside, "is in itself"),
        (deep, "too deep"),
    ] {
        for source in [give(list), format!("{list} a")] {
            let report = Desk::new(false).run(json!({"source": source}));
            let error = report.error.unwrap_or_default();
            assert!(error.contains(why), "{source}: {error}");
        }
    }
    // A large ordinary one: as many values as a million points have.
    let points = "var a = []; for (var i = 0; i < 1000000; i++) a.push([i, i / 2]);";
    let report = Desk::new(false).run(json!({"source": give(points)}));
    let error = report.error.unwrap();
    assert!(error.contains("expected a string"), "{error}");
    let report = Desk::new(false).run(json!({"source": format!("{points} a")}));
    assert_eq!(report.error, None);
    assert_eq!(report.result.as_array().map(Vec::len), Some(1_000_000));
    assert_eq!(report.result[3], json!([3, 1.5]));
}

/// `$.colorPicker()` waits for the application's Color Picker: the color as a number, -1 for Cancel.
#[test]
fn a_script_asks_for_a_color() {
    for (event, says) in [
        (json!({"color": [1.0, 0.5, 0.0]}), "16744448"),
        (json!({"close": true}), "-1"),
    ] {
        let mut desk = Desk::new(false);
        let source = "alert(String($.colorPicker(0x3366FF)));";
        let begun = desk.run(json!({"source": source, "interactive": true}));
        assert_eq!((begun.error, begun.alerts.len()), (None, 0));
        let window = desk.windows.windows().remove(0);
        assert_eq!(window.tree["color"], json!([0.2, 0.4, 1]));
        let report = desk.run(json!({"window": window.id, "event": event}));
        assert_eq!(report.alerts, [says]);
    }
}

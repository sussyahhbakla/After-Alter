//! Persistent script sessions (CEP panels' `evalScript`): each run of
//! `script.run` with a `session` name executes in a context that stays, so
//! the functions and globals one run defines are there for the next. An
//! extension's host script is simply the first run of its session.
//!
//! As in After Effects, scripts share the engine they name: callers pass
//! `"main"` unless the host script asks for its own (`#targetengine`, see
//! [`target_engine`]). Every run is still one command, one undo step.

use std::collections::HashMap;
use std::sync::{Arc, Mutex, mpsc};
use std::time::{Duration, Instant};

use serde_json::Value;

use crate::host::{self, RunState, UndoRun, Versions};
use crate::interactive::Request;
use crate::{ScriptReport, Waits};

type Reply = Result<Value, String>;

const ENDED: &str = "the script session has ended";

struct Session {
    code: mpsc::SyncSender<String>,
    requests: mpsc::Receiver<Request>,
    scope: Arc<crate::RunScope>,
}

/// A session whose script waits for a menu command ([`Waits`]).
struct Waiting {
    session: Session,
    /// Tells the script to go on.
    reply: mpsc::SyncSender<(Reply, Versions)>,
    versions: Versions,
    step: bae_model::UndoGroup,
    undo: UndoRun,
    report: ScriptReport,
    output_bytes: usize,
}

/// How serving a run ended.
enum Served {
    Done(Reply),
    /// It chose the menu command of this number.
    Waits(u64, mpsc::SyncSender<(Reply, Versions)>),
}

/// The open sessions, by name (an app resource).
#[derive(Clone, Default)]
pub struct ScriptSessions {
    sessions: Arc<Mutex<HashMap<String, Session>>>,
    waiting: Arc<Mutex<HashMap<String, Waiting>>>,
    tasks: Arc<Mutex<Tasks>>,
}

#[derive(Default)]
struct Tasks {
    next: u64,
    pending: Vec<Task>,
}

impl Tasks {
    fn next(&self, now: Instant) -> Option<Duration> {
        let waits = |task: &Task| task.when.saturating_duration_since(now);
        self.pending.iter().map(waits).min()
    }
}

/// The engine a task is run in: the one it was scheduled in, where the
/// functions are that it calls.
#[derive(Clone, Debug, PartialEq)]
pub(crate) enum TaskPlace {
    /// The engine scripts run in by default.
    Main,
    Session(String),
    /// An interactive run, with its windows.
    Window(u64),
}

struct Task {
    place: TaskPlace,
    id: u64,
    when: Instant,
    repeat: Option<Duration>,
    params: Value,
}

impl ScriptSessions {
    /// Ends session `name`: its globals go.
    pub fn close(&self, name: &str) {
        self.sessions.lock().unwrap().remove(name);
        self.waiting.lock().unwrap().remove(name);
        self.tasks
            .lock()
            .unwrap()
            .pending
            .retain(|t| !matches!(&t.place, TaskPlace::Session(s) if s == name));
    }

    pub(crate) fn schedule(
        &self,
        args: &Value,
        place: TaskPlace,
        file: Option<&str>,
        scope: &crate::RunScope,
    ) -> Result<Value, String> {
        let delay = Duration::from_millis(args["delay"].as_u64().ok_or("invalid delay")?);
        let when = Instant::now().checked_add(delay).ok_or("invalid delay")?;
        let source = &args["source"];
        let mut params = serde_json::json!({"name": "app.scheduleTask", "file": file});
        match &place {
            TaskPlace::Main => params["source"] = source.clone(),
            TaskPlace::Session(name) => {
                params["source"] = source.clone();
                params["session"] = name.as_str().into();
            }
            TaskPlace::Window(id) => {
                params["window"] = (*id).into();
                // Its engine goes with it.
                let (tasks, id) = (Arc::downgrade(&self.tasks), *id);
                scope.on_end(move || {
                    if let Some(tasks) = tasks.upgrade() {
                        let mut tasks = tasks.lock().unwrap();
                        tasks.pending.retain(|t| t.place != TaskPlace::Window(id));
                    }
                });
            }
        }
        let mut tasks = self.tasks.lock().unwrap();
        tasks.next += 1;
        let id = tasks.next;
        let repeats = args["repeat"] == true;
        if matches!(place, TaskPlace::Window(_)) {
            params["event"] = serde_json::json!({"task": source, "id": id, "repeats": repeats});
        }
        tasks.pending.push(Task {
            place,
            id,
            when,
            repeat: repeats.then_some(delay.max(Duration::from_millis(1))),
            params,
        });
        Ok(id.into())
    }

    /// The interactive run `window` was busy when its task `event` was due: it
    /// is due again soon. (One that repeats is, anyway.)
    pub(crate) fn postpone(&self, window: u64, event: Value, file: Option<&str>) {
        const SOON: Duration = Duration::from_millis(50);
        let Some(id) = event["id"].as_u64().filter(|_| event["repeats"] != true) else {
            return;
        };
        self.tasks.lock().unwrap().pending.push(Task {
            place: TaskPlace::Window(window),
            id,
            when: Instant::now() + SOON,
            repeat: None,
            params: serde_json::json!({
                "name": "app.scheduleTask", "file": file, "window": window, "event": event,
            }),
        });
    }

    /// Whether tasks of the interactive run `id` are still to come.
    pub(crate) fn has_tasks(&self, id: u64) -> bool {
        let tasks = self.tasks.lock().unwrap();
        let place = TaskPlace::Window(id);
        tasks.pending.iter().any(|t| t.place == place)
    }

    pub(crate) fn cancel(&self, id: u64) {
        self.tasks.lock().unwrap().pending.retain(|t| t.id != id);
    }

    /// Poll on the application thread. Each due task becomes an ordinary
    /// script.run command; missed intervals never build up while the UI is busy.
    pub fn due_tasks(&self, now: Instant) -> (Vec<Value>, Option<Duration>) {
        let mut tasks = self.tasks.lock().unwrap();
        let mut due = Vec::new();
        tasks.pending.retain_mut(|task| {
            if task.when <= now {
                due.push(task.params.clone());
                let Some(interval) = task.repeat else {
                    return false;
                };
                task.when = now + interval;
            }
            true
        });
        let next = tasks.next(now);
        (due, next)
    }

    /// How long until the next task is due, if there is one.
    pub fn next_task(&self, now: Instant) -> Option<Duration> {
        self.tasks.lock().unwrap().next(now)
    }

    pub(crate) fn run(
        &self,
        state: &mut RunState<'_, '_, '_>,
        name: &str,
        source: String,
    ) -> Reply {
        // (A menu command that runs a script in the engine of the script that chose it.)
        if self.waiting.lock().unwrap().contains_key(name) {
            return Err("a script of this session waits for a menu command".into());
        }
        let limit = state.env.time_limit.unwrap_or(crate::TIME_LIMIT);
        let taken = self.sessions.lock().unwrap().remove(name);
        let session = match taken {
            Some(session) => session,
            None => Session::start(limit)?,
        };
        if session.code.send(source).is_err() {
            return Err(ENDED.into());
        }
        self.part(state, name, session, limit)
    }

    /// The menu command the script of session `name` waits for is done: goes on with it, in
    /// the same undo step.
    pub(crate) fn go_on(&self, state: &mut RunState<'_, '_, '_>, name: &str) -> Reply {
        let Some(waiting) = self.waiting.lock().unwrap().remove(name) else {
            return Err(ENDED.into());
        };
        state.tx.join_undo_group(waiting.step);
        state.step = Some(waiting.step);
        state.undo = waiting.undo;
        state.report = waiting.report;
        state.output_bytes = waiting.output_bytes;
        // The host code's caches start over.
        state.resume(waiting.versions);
        let answer = (Ok(Value::Null), state.versions());
        waiting.reply.send(answer).map_err(|_| ENDED)?;
        let limit = state.env.time_limit.unwrap_or(crate::TIME_LIMIT);
        self.part(state, name, waiting.session, limit)
    }

    /// Serves the run of `session` until it ends or waits, and keeps the session.
    fn part(
        &self,
        state: &mut RunState<'_, '_, '_>,
        name: &str,
        session: Session,
        limit: Duration,
    ) -> Reply {
        let (menu, reply) = match session.serve(state, limit)? {
            Served::Done(result) => {
                if result.as_ref().err().is_none_or(|e| e != ENDED) {
                    let mut sessions = self.sessions.lock().unwrap();
                    sessions.insert(name.to_owned(), session);
                }
                return result;
            }
            Served::Waits(menu, reply) => (menu, reply),
        };
        let step = state.step();
        let so_far = ScriptReport {
            name: state.report.name.clone(),
            waits: Some(Waits {
                menu,
                window: None,
                step,
            }),
            ..ScriptReport::default()
        };
        let waiting = Waiting {
            session,
            reply,
            versions: state.versions(),
            step,
            undo: state.undo,
            report: std::mem::replace(&mut state.report, so_far),
            output_bytes: state.output_bytes,
        };
        let mut all = self.waiting.lock().unwrap();
        all.insert(name.to_owned(), waiting);
        Ok(Value::Null)
    }
}

impl Session {
    fn start(limit: Duration) -> Result<Self, String> {
        // Buffered: the engine's first host calls (loading the prelude) come
        // before it takes the source, while this thread already serves them.
        let (code, receive) = mpsc::sync_channel(1);
        let (send, requests) = mpsc::sync_channel(0);
        std::thread::Builder::new()
            .name("bae-jsx-session".into())
            .spawn(move || crate::engine::session(receive, send, limit))
            .map_err(|e| e.to_string())?;
        Ok(Self {
            code,
            requests,
            scope: Arc::default(),
        })
    }

    /// Serves the run's host calls against this command's transaction until
    /// the run ends or waits.
    fn serve(&self, state: &mut RunState<'_, '_, '_>, limit: Duration) -> Result<Served, String> {
        state.scope = self.scope.clone();
        let start = Instant::now();
        loop {
            let request = self
                .requests
                .recv_timeout((limit + Duration::from_secs(1)).saturating_sub(start.elapsed()))
                .map_err(|_| ENDED)?;
            match request {
                Request::Location(at) => state.report.error_at = Some(at),
                Request::Done(result) => return Ok(Served::Done(result)),
                Request::Host(method, args, reply) => {
                    if state.waits
                        && method == "desktopDialog"
                        && args["op"] == "menu"
                        && let Some(menu) = args["args"]["id"].as_u64()
                    {
                        return Ok(Served::Waits(menu, reply));
                    }
                    let result = host::call(state, &method, &args);
                    reply.send((result, state.versions())).map_err(|_| ENDED)?;
                }
                // Sessions have no ScriptUI windows (the engine refuses them).
                Request::Display(_) => {}
            }
        }
    }
}

/// The engine a script asks for with `#targetengine "name"`, if any.
pub fn target_engine(source: &str) -> Option<String> {
    source.lines().find_map(|line| {
        let rest = line.trim_start().strip_prefix("#targetengine")?;
        let name = rest.trim().trim_end_matches(';').trim();
        let name = name
            .strip_prefix('"')
            .and_then(|n| n.strip_suffix('"'))
            .or_else(|| name.strip_prefix('\'').and_then(|n| n.strip_suffix('\'')))
            .unwrap_or(name);
        (!name.is_empty()).then(|| name.to_owned())
    })
}

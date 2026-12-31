//! General plug-ins (AEGPs) that stay: AE starts them once, and those that asked for idle
//! time (AEGP_RegisterIdleHook) are called some thirty times a second from then on. That is
//! how FX Console sees its keys, and how others follow the project.
//!
//! Here each has a process of its own, with its own event loop: BAE says what changed (the
//! active comp, the project, whether BAE is in front) and is asked to run their scripts, and
//! nothing of BAE's ever waits for them. ([`crate::general`] has the other kind of them,
//! those that are there for the suites they offer.)

use std::sync::mpsc::{RecvTimeoutError, Sender, channel};
use std::time::Duration;

use serde::{Deserialize, Serialize};

use crate::ipc::{CompInfo, PluginScript, Reply, Request, Runner, RunnerError, ScriptOutcome};
use crate::memory::Watch;

pub mod keys;

/// What a plug-in that stays is told of BAE.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Now {
    /// BAE is the program in front.
    pub front: bool,
    /// The active comp, if a comp is active.
    pub active_comp: Option<CompInfo>,
    /// Changes whenever the project changes.
    pub stamp: u64,
    /// Changes whenever other things are selected.
    pub selected: u64,
    /// Its interface is in Chinese, else in English.
    #[serde(default)]
    pub chinese: bool,
    /// What BAE acts on itself: for a plug-in that looks at the keyboard nobody presses it.
    #[serde(default)]
    pub kept: Vec<Keys>,
    /// BAE is in a window of the system's, one for files say: it has no idle time then.
    #[serde(default)]
    pub rests: bool,
}

/// A combination of keys, the key by the name it has in BAE's shortcuts (`Space`, `A`, `F5`).
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Keys {
    /// Ctrl is held.
    pub ctrl: bool,
    /// Shift is held.
    pub shift: bool,
    /// Alt, or Option, is held.
    pub alt: bool,
    /// Cmd, or the Windows key, is held.
    pub command: bool,
    /// The key itself, by its name.
    pub key: String,
}

/// A command of a plug-in in the menus.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct MenuCommand {
    /// The plug-in's number of it.
    pub id: i32,
    /// What the user reads.
    pub name: String,
    /// Which menu, by AE's number of it (AEGP_MenuID).
    pub menu: i32,
    /// Below AE's command of that number; 0: at the top, -1: at the bottom, -2: by its name.
    pub after: i32,
    /// It can be chosen now.
    pub enabled: bool,
    /// It has a check mark.
    pub checked: bool,
}

/// What a general plug-in asked for when it was started.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Stays {
    /// Idle time.
    pub idle: bool,
    /// Its commands in the menus.
    pub commands: Vec<MenuCommand>,
}

/// What BAE does for one of them, on a thread of its own.
pub trait Serves: Send + 'static {
    /// Runs a script of its (AEGP_ExecuteScript).
    fn script(&mut self, asked: &PluginScript) -> ScriptOutcome;
    /// Its commands in the menus are others now.
    fn commands(&mut self, all: Vec<MenuCommand>);
    /// On Windows: brings `window` of process `process` in front of BAE's.
    fn in_front(&mut self, process: u32, window: usize);
    /// It is no longer there: it crashed, or was stopped.
    fn ended(self, why: RunnerError);
}

/// One that stays. It ends when this goes.
pub struct Resident {
    tell: Sender<Event>,
    process: u32,
}

enum Event {
    Said(std::io::Result<Vec<u8>>),
    Now(Box<Now>),
    /// The user chose a command of its.
    Command(i32),
    /// [`Resident`] is gone.
    End,
}

/// How often the memory of one is looked at.
const LOOKS: Duration = Duration::from_secs(5);

impl Resident {
    /// `runner`, whose plug-in was started with [`Runner::stay`].
    pub fn new(mut runner: Runner, serves: impl Serves) -> Result<Resident, RunnerError> {
        let start = |e: std::io::Error| RunnerError::Start(e.to_string());
        let (tell, events) = channel();
        let replies = runner.take_replies();
        let said = tell.clone();
        std::thread::Builder::new()
            .name("bae-aex-stays-says".into())
            .spawn(move || {
                while let Ok(message) = replies.recv() {
                    let end = message.is_err();
                    if said.send(Event::Said(message)).is_err() || end {
                        break;
                    }
                }
            })
            .map_err(start)?;
        let process = runner.pid();
        std::thread::Builder::new()
            .name("bae-aex-stays".into())
            .spawn(move || {
                let mut serves = serves;
                let mut watch = Watch::default();
                let why = loop {
                    let done = match events.recv_timeout(LOOKS) {
                        Ok(Event::Said(message)) => said_by(&mut runner, message, &mut serves),
                        Ok(Event::Now(now)) => runner.tell(&Request::Now(*now)),
                        Ok(Event::Command(id)) => runner.tell(&Request::Command(id)),
                        Ok(Event::End) | Err(RecvTimeoutError::Disconnected) => return,
                        Err(RecvTimeoutError::Timeout) => runner.looked_at(&mut watch),
                    };
                    if let Err(why) = done {
                        break why;
                    }
                };
                drop(runner);
                serves.ended(why);
            })
            .map_err(start)?;
        Ok(Resident { tell, process })
    }

    /// Tells it what is now.
    pub fn tell(&self, now: Now) {
        // (Its end was reported.)
        let _ = self.tell.send(Event::Now(Box::new(now)));
    }

    /// The user chose its command `id`.
    pub fn choose(&self, id: i32) {
        if self.tell.send(Event::Command(id)).is_err() {
            tracing::warn!(
                id,
                "AE plug-in command not delivered: the resident has ended"
            );
        }
    }

    /// Its process.
    pub fn process(&self) -> u32 {
        self.process
    }
}

impl Drop for Resident {
    fn drop(&mut self) {
        let _ = self.tell.send(Event::End);
    }
}

/// Does what the plug-in asks for in `message`.
fn said_by(
    runner: &mut Runner,
    message: std::io::Result<Vec<u8>>,
    serves: &mut impl Serves,
) -> Result<(), RunnerError> {
    let Some(reply) = runner.unasked(message)? else {
        return Ok(());
    };
    match reply {
        Reply::Script(asked) => {
            let (result, stamp) = serves.script(&asked);
            runner.tell(&Request::ScriptDone { result, stamp })
        }
        Reply::Commands(all) => {
            serves.commands(all);
            Ok(())
        }
        Reply::InFront(window) => {
            serves.in_front(runner.pid(), window);
            Ok(())
        }
        other => {
            tracing::debug!("a plug-in that stays said {other:?}");
            Ok(())
        }
    }
}

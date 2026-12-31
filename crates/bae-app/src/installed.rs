//! Every effect there is, as After Effects lists them: also those of plug-ins that BAE is still
//! reading, which After Effects has read before anybody can ask. One list for scripts, plug-ins and
//! the windows that find effects by name.

use std::sync::{Arc, Mutex, PoisonError};
use std::time::Duration;

use crate::PendingRegistrations;

/// An effect by what is said of it in a list.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct InstalledEffect {
    /// AE's identity of it.
    pub match_name: String,
    /// Its name.
    pub name: String,
    /// Its submenu in the Effect menu.
    pub category: String,
}

/// Lists those that are registered and those given, in AE's order.
type List = dyn Fn(Vec<InstalledEffect>) -> Vec<InstalledEffect> + Send + Sync;

/// The list (an app resource).
#[derive(Clone)]
pub struct InstalledEffects(Arc<Inner>);

struct Inner {
    list: Box<List>,
    /// Those of plug-ins to be read.
    pending: Mutex<Option<PendingRegistrations>>,
}

impl InstalledEffects {
    /// `list`: those that are registered and those it is given, in AE's order and with the names in
    /// the language of the interface.
    pub fn new(
        list: impl Fn(Vec<InstalledEffect>) -> Vec<InstalledEffect> + Send + Sync + 'static,
    ) -> Self {
        InstalledEffects(Arc::new(Inner {
            list: Box::new(list),
            pending: Mutex::default(),
        }))
    }

    /// Plug-ins are read by `pending` from here on.
    pub fn read_by(&self, pending: PendingRegistrations) {
        let mut own = self
            .0
            .pending
            .lock()
            .unwrap_or_else(PoisonError::into_inner);
        *own = Some(pending);
    }

    /// Who reads plug-ins, if anybody does.
    pub fn pending(&self) -> Option<PendingRegistrations> {
        let own = self
            .0
            .pending
            .lock()
            .unwrap_or_else(PoisonError::into_inner);
        own.clone()
    }

    /// Those that are still to be read, by what their files say.
    pub fn waiting(&self) -> Vec<InstalledEffect> {
        self.pending().map_or_else(Vec::new, |p| p.waiting())
    }

    /// All there are. Waits until it is known which plug-ins there are, `at_most` so long, but not
    /// until they are read.
    pub fn all(&self, at_most: Duration) -> Vec<InstalledEffect> {
        if let Some(pending) = self.pending() {
            pending.wait_until_known(at_most);
        }
        (self.0.list)(self.waiting())
    }

    /// Reads the plug-in with the effect `match_name`, unless it was, and returns once it is there or
    /// failed.
    pub fn read(&self, match_name: &str) {
        if let Some(pending) = self.pending() {
            pending.resolve(match_name);
        }
    }
}

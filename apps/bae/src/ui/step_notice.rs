//! What the status bar says when some of what the user did at once could not
//! be done.

use bae_model::UndoGroup;
use bae_ui::{Invocation, tr};

/// Said when more than one command of a step failed.
pub(crate) const MORE_LEFT: &str = "{first} {count} more were left as they are.";

/// What the commands of one step ([`bae_model::UNDO_GROUP`]) could not do.
/// Three layers get a keyframe with one key; when somebody locked the second
/// one meanwhile, the third gets its keyframe all the same, and that must not
/// wipe what is said about the second.
#[derive(Debug, Default)]
pub struct StepNotice {
    step: Option<UndoGroup>,
    failed: usize,
    first: String,
}

impl StepNotice {
    /// `inv` ran, or failed as `failure` says: what the status bar says of its
    /// step so far. `None`: nothing of it failed.
    pub fn after(&mut self, inv: &Invocation, failure: Option<String>) -> Option<String> {
        let step = bae_ui::action::step_of(inv);
        if step.is_none() || step != self.step {
            *self = StepNotice {
                step,
                ..Default::default()
            };
        }
        if let Some(text) = failure {
            self.failed += 1;
            if self.failed == 1 {
                self.first = text;
            }
        }
        match self.failed {
            0 => None,
            1 => Some(self.first.clone()),
            n => Some(
                tr(MORE_LEFT)
                    .replace("{first}", &self.first)
                    .replace("{count}", &(n - 1).to_string()),
            ),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn what_failed_of_a_step_stays_until_the_next_step() {
        let of = |step: Option<UndoGroup>| {
            let mut inv = Invocation::with_params("attr.set", json!({}));
            if let Some(step) = step {
                inv.params[bae_model::UNDO_GROUP] = json!(step);
            }
            inv
        };
        let (one, two) = (UndoGroup::new(), UndoGroup::new());
        let mut notice = StepNotice::default();
        assert_eq!(notice.after(&of(Some(one)), None), None);
        let locked = notice.after(&of(Some(one)), Some("A is locked.".into()));
        assert_eq!(locked.as_deref(), Some("A is locked."));
        // The next layer of the same step could be changed.
        assert_eq!(notice.after(&of(Some(one)), None), locked);
        let both = notice.after(&of(Some(one)), Some("B is locked.".into()));
        assert!(both.unwrap().starts_with("A is locked. 1 "));
        assert_eq!(notice.after(&of(Some(two)), None), None);
        // Commands on their own say what they say.
        assert!(notice.after(&of(None), Some("no".into())).is_some());
        assert_eq!(notice.after(&of(None), None), None);
    }
}

//! Diagnostics gathered while a diagram is built: what was left out or replaced, each said once.

use std::cell::RefCell;
use std::rc::Rc;

const MOST: usize = 50;

/// Clones share the messages.
#[derive(Clone, Debug, Default)]
pub(super) struct Notes(Rc<RefCell<Vec<String>>>);

impl Notes {
    pub(super) fn add(&self, message: impl Into<String>) {
        let message = message.into();
        let mut known = self.0.borrow_mut();
        if known.len() < MOST && !known.contains(&message) {
            known.push(message);
        }
    }

    pub(super) fn into_messages(self) -> Vec<String> {
        self.0.take()
    }
}

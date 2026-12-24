//! What other programs drag over a window and drop on it, as a system's drop target reports it,
//! kept until the window reads it once a frame (Windows and macOS).

use std::cell::{Cell, RefCell};
use std::path::PathBuf;

/// What a drag carries that a window takes. A drag of files may carry their names as text too,
/// which is not text to insert: files are not also text.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub(crate) struct Kinds {
    /// Files.
    pub(crate) files: bool,
    /// Text, such as a selection or a link.
    pub(crate) text: bool,
}

impl Kinds {
    /// Whether the drag carries anything a window takes.
    pub(crate) fn any(self) -> bool {
        self.files || self.text
    }
}

/// What is dragged over a window now.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct Hover {
    /// What is being dragged.
    pub(crate) kinds: Kinds,
    /// Where the pointer is in the window, in logical pixels.
    pub(crate) at: (f32, f32),
}

/// One drop, with what it carried and where it landed.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct DropEvent {
    /// Files dropped.
    pub(crate) files: Vec<PathBuf>,
    /// Text dropped.
    pub(crate) text: Option<String>,
    /// Where the pointer was as it dropped, in logical pixels.
    pub(crate) at: (f32, f32),
}

/// What changed since the window last read.
#[derive(Debug, Default, PartialEq)]
pub(crate) struct Drops {
    /// What is dragged over the window; `None` when nothing is, or what was has left or dropped.
    pub(crate) hover: Option<Hover>,
    /// Drops since the last read, in order.
    pub(crate) events: Vec<DropEvent>,
}

/// The state of one window's drop target, shared by the system's calls and the window.
#[derive(Default)]
pub(crate) struct DropState {
    drops: RefCell<Drops>,
    changed: Cell<bool>,
}

impl DropState {
    /// Something is dragged over the window, or moves over it.
    pub(crate) fn over(&self, hover: Hover) {
        self.drops.borrow_mut().hover = Some(hover);
        self.changed.set(true);
    }

    /// What was dragged over the window has left.
    pub(crate) fn left(&self) {
        self.drops.borrow_mut().hover = None;
        self.changed.set(true);
    }

    /// Files or text are dropped at `at`.
    pub(crate) fn dropped(&self, files: Vec<PathBuf>, text: Option<String>, at: (f32, f32)) {
        let mut drops = self.drops.borrow_mut();
        drops.hover = None;
        drops.events.push(DropEvent { files, text, at });
        self.changed.set(true);
    }

    /// What changed since the last call; `None` if nothing did.
    pub(crate) fn take(&self) -> Option<Drops> {
        if !self.changed.replace(false) {
            return None;
        }
        let mut drops = self.drops.borrow_mut();
        Some(Drops {
            hover: drops.hover,
            events: std::mem::take(&mut drops.events),
        })
    }
}

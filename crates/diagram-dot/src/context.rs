//! What every step of drawing one graph shares.

use super::font::read_font;
use super::images::ImageFiles;
use super::notes::Notes;
use crate::scene::{Font, TextMetrics};
use crate::{RenderControl, RenderError, RenderLimits};
use diagram_scene::internal::Measurer;
use graphviz_layout::{EstimatedText, SpanMetrics, TextFont, TextMeasurer};
use std::cell::{Cell, RefCell};
use std::rc::Rc;

/// Roughly how many bytes the names, labels and shapes of one drawing may take. Defaults and escapes such as "\G"
/// repeat a text of the source, so that the size of the source alone bounds nothing.
const MOST_BYTES: usize = 256 * 1024 * 1024;

pub(super) struct Context {
    pub(super) measurer: Rc<RefCell<Measurer>>,
    pub(super) notes: Notes,
    pub(super) control: RenderControl,
    pub(super) limits: RenderLimits,
    pub(super) room: Room,
    pub(super) images: ImageFiles,
}

/// The bytes left of [`MOST_BYTES`]. Clones share them.
#[derive(Clone, Debug)]
pub(super) struct Room(Rc<Cell<usize>>);

impl Default for Room {
    fn default() -> Self {
        Self(Rc::new(Cell::new(MOST_BYTES)))
    }
}

impl Room {
    fn spend(&self, bytes: usize) {
        self.0.set(self.0.get().saturating_sub(bytes));
    }

    fn is_full(&self) -> bool {
        self.0.get() == 0
    }
}

impl Context {
    /// Fails when the drawing was cancelled or has become too large.
    pub(super) fn checkpoint(&self) -> Result<(), RenderError> {
        let stopped = |reason: crate::CancelReason| RenderError::Cancelled(reason.to_string());
        self.control.checkpoint().map_err(stopped)?;
        if self.room.is_full() {
            return Err(RenderError::InvalidSource(format!(
                "the names, labels and shapes of the graph take more than {} MiB",
                MOST_BYTES / 1024 / 1024
            )));
        }
        Ok(())
    }

    /// Counts memory taken for the drawing; the next checkpoint fails when there is none left.
    pub(super) fn spend(&self, bytes: usize) {
        self.room.spend(bytes);
    }

    /// The size of a painted text: that of the host only when the layout had it from there, so that every host draws
    /// the same picture otherwise.
    pub(super) fn measure(&self, font: &Font, text: &str) -> TextMetrics {
        let mut measurer = self.measurer.borrow_mut();
        match is_measured_by_host(&measurer, font) {
            true => measurer.measure(font, text),
            false => measurer.measure_built_in(font, text),
        }
    }

    /// Whether the layout has to end.
    pub(super) fn watch(&self) -> impl Fn() -> bool + 'static {
        let (control, room) = (self.control.clone(), self.room.clone());
        move || control.is_cancelled() || room.is_full()
    }

    /// Sizes labels as dot estimates them, and with a font of the host where dot has no table for it.
    pub(super) fn label_measurer(&self) -> impl TextMeasurer + 'static {
        LabelMeasurer {
            measurer: self.measurer.clone(),
            room: self.room.clone(),
        }
    }
}

/// Dot measures a font without a table as if it were Times.
fn is_measured_by_host(measurer: &Measurer, font: &Font) -> bool {
    let family = font.families.first().map_or("", String::as_str);
    !EstimatedText::is_known(family) && measurer.has_family(family)
}

struct LabelMeasurer {
    measurer: Rc<RefCell<Measurer>>,
    room: Room,
}

impl TextMeasurer for LabelMeasurer {
    fn measure(&self, font: &TextFont, text: &[u8]) -> SpanMetrics {
        self.room.spend(text.len());
        let estimated = EstimatedText.measure(font, text);
        let mut measurer = self.measurer.borrow_mut();
        let host_font = read_font(font);
        if is_measured_by_host(&measurer, &host_font) {
            let text = String::from_utf8_lossy(text);
            let width = measurer.measure(&host_font, &text).advance;
            return SpanMetrics { width, ..estimated };
        }
        estimated
    }
}

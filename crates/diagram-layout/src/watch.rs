use crate::LayoutError;

/// The caller's cancellation check.
#[derive(Clone, Copy)]
pub(crate) struct Watch<'a>(pub(crate) &'a dyn Fn() -> bool);

impl Watch<'_> {
    pub(crate) fn check(self) -> Result<(), LayoutError> {
        if (self.0)() {
            return Err(LayoutError::Cancelled);
        }
        Ok(())
    }
}

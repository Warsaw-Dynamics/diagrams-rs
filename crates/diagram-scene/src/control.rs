use std::{
    fmt,
    sync::{
        Arc,
        atomic::{AtomicBool, Ordering},
    },
    time::{Duration, Instant},
};

/// Cancels a render from another thread. Clones share one state; a render stops at its next checkpoint.
#[derive(Clone, Debug, Default)]
pub struct RenderControl(Arc<State>);

#[derive(Debug, Default)]
struct State {
    parent: Option<RenderControl>,
    cancelled: AtomicBool,
    deadline: Option<Instant>,
    #[cfg(feature = "testing")]
    countdown: Countdown,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CancelReason {
    Requested,
    DeadlineExceeded,
}

impl fmt::Display for CancelReason {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            Self::Requested => "requested",
            Self::DeadlineExceeded => "deadline exceeded",
        })
    }
}

impl std::error::Error for CancelReason {}

impl RenderControl {
    /// A control that also stops when this one does, but can be cancelled alone.
    pub fn child(&self) -> Self {
        self.derive(None)
    }

    /// A child that also stops once `timeout` has passed.
    #[cfg(not(target_arch = "wasm32"))]
    pub fn child_with_timeout(&self, timeout: Duration) -> Self {
        self.derive(Some(timeout))
    }

    fn derive(&self, timeout: Option<Duration>) -> Self {
        Self(Arc::new(State {
            parent: Some(self.clone()),
            deadline: timeout.and_then(|timeout| Instant::now().checked_add(timeout)),
            ..State::default()
        }))
    }

    pub fn cancel(&self) {
        self.0.cancelled.store(true, Ordering::Release);
    }

    pub fn is_cancelled(&self) -> bool {
        self.checkpoint().is_err()
    }

    /// Fails once this control or an ancestor was cancelled or ran out of time.
    pub fn checkpoint(&self) -> Result<(), CancelReason> {
        #[cfg(feature = "testing")]
        if self.0.countdown.is_over() {
            self.cancel();
        }
        if self.0.cancelled.load(Ordering::Acquire) {
            return Err(CancelReason::Requested);
        }
        if self.0.deadline.is_some_and(|end| Instant::now() >= end) {
            return Err(CancelReason::DeadlineExceeded);
        }
        self.0.parent.as_ref().map_or(Ok(()), Self::checkpoint)
    }
}

/// Checkpoints left before a scheduled cancellation; `usize::MAX` schedules none.
#[cfg(feature = "testing")]
#[derive(Debug)]
struct Countdown(std::sync::atomic::AtomicUsize);

#[cfg(feature = "testing")]
impl Default for Countdown {
    fn default() -> Self {
        Self(std::sync::atomic::AtomicUsize::new(usize::MAX))
    }
}

#[cfg(feature = "testing")]
impl Countdown {
    fn is_over(&self) -> bool {
        let left = self.0.load(Ordering::Relaxed);
        if left != usize::MAX && left > 0 {
            self.0.store(left - 1, Ordering::Relaxed);
        }
        left == 0
    }
}

#[cfg(feature = "testing")]
impl RenderControl {
    /// Lets `successful` checkpoints of this control pass, then cancels it.
    #[doc(hidden)]
    pub fn cancel_after_checkpoints(&self, successful: usize) {
        self.0.countdown.0.store(successful, Ordering::Relaxed);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn should_stop_children_but_not_the_parent() {
        // given
        let parent = RenderControl::default();
        let first = parent.child();
        let second = parent.child();
        // when
        first.cancel();
        // then
        assert_eq!(first.checkpoint(), Err(CancelReason::Requested));
        assert_eq!(second.checkpoint(), Ok(()));
        // when
        parent.cancel();
        // then
        assert_eq!(second.checkpoint(), Err(CancelReason::Requested));
    }

    #[test]
    fn should_stop_when_the_timeout_has_passed() {
        // given
        let control = RenderControl::default();
        // when
        let expired = control.child_with_timeout(Duration::ZERO);
        // then
        assert_eq!(expired.checkpoint(), Err(CancelReason::DeadlineExceeded));
        assert_eq!(control.checkpoint(), Ok(()));
    }
}

//! Stopping a statement on the server (see [`QueryCancel`]).

use std::sync::atomic::{AtomicU8, Ordering};

use async_trait::async_trait;

use crate::Result;

/// How a request to stop a session's statement ended.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CancelOutcome {
    /// The server ended the statement early, or it had not been sent yet.
    Stopped,
    /// The statement completed before the request reached it, so its effects stand.
    Finished,
    /// The server did not confirm in time: the statement may still be running.
    Unconfirmed,
}

/// Stops whatever statement one [`ScriptSession`](crate::ScriptSession) is running.
///
/// The session belongs to a single run, so a request can only ever reach that run. Once requested,
/// the session refuses further statements and its server connection is closed instead of being
/// reused, so a late signal has no other query to hit.
#[async_trait]
pub trait QueryCancel: Send + Sync {
    async fn cancel(&self) -> Result<CancelOutcome>;
}

const IDLE: u8 = 0;
const RUNNING: u8 = 1;
const CANCELLING: u8 = 2;
const STOPPED: u8 = 3;
const FINISHED: u8 = 4;

/// The state a session shares with its [`QueryCancel`] handle, for drivers to build one on.
#[derive(Debug, Default)]
pub struct CancelState(AtomicU8);

impl CancelState {
    /// Mark a statement as started. `false` when the session was cancelled: do not send it.
    pub fn begin(&self) -> bool {
        self.0
            .compare_exchange(IDLE, RUNNING, Ordering::SeqCst, Ordering::SeqCst)
            .is_ok()
    }

    /// Mark the statement as over, `completed` telling whether it ran to its end.
    pub fn end(&self, completed: bool) {
        if self
            .0
            .compare_exchange(RUNNING, IDLE, Ordering::SeqCst, Ordering::SeqCst)
            .is_err()
        {
            let ended = if completed { FINISHED } else { STOPPED };
            let _ = self
                .0
                .compare_exchange(CANCELLING, ended, Ordering::SeqCst, Ordering::SeqCst);
        }
    }

    /// Ask for the session to stop. `None` when a statement is running and the driver must now
    /// signal the server; otherwise the outcome, with nothing left to signal.
    pub fn request(&self) -> Option<CancelOutcome> {
        let previous = self
            .0
            .try_update(Ordering::SeqCst, Ordering::SeqCst, |state| {
                Some(match state {
                    IDLE => STOPPED,
                    RUNNING => CANCELLING,
                    other => other,
                })
            })
            .unwrap_or_else(|state| state);
        if previous == IDLE {
            return Some(CancelOutcome::Stopped);
        }
        self.outcome()
    }

    /// The outcome of a request, once the statement is over.
    pub fn outcome(&self) -> Option<CancelOutcome> {
        match self.0.load(Ordering::SeqCst) {
            STOPPED => Some(CancelOutcome::Stopped),
            FINISHED => Some(CancelOutcome::Finished),
            _ => None,
        }
    }

    /// Whether a stop was requested, i.e. the session must not be reused.
    pub fn is_cancelled(&self) -> bool {
        self.0.load(Ordering::SeqCst) >= CANCELLING
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_running_statement_needs_a_signal_and_reports_how_it_ended() {
        for (completed, outcome) in [
            (false, CancelOutcome::Stopped),
            (true, CancelOutcome::Finished),
        ] {
            let state = CancelState::default();
            assert!(state.begin());
            assert_eq!(state.request(), None);
            assert_eq!(state.outcome(), None);
            state.end(completed);
            assert_eq!(state.outcome(), Some(outcome));
            assert_eq!(state.request(), Some(outcome));
        }
    }

    #[test]
    fn a_cancelled_session_never_starts_another_statement() {
        let state = CancelState::default();
        assert!(state.begin());
        state.end(true);
        assert!(!state.is_cancelled());
        assert_eq!(state.request(), Some(CancelOutcome::Stopped));
        assert!(state.is_cancelled());
        assert!(!state.begin());
    }
}

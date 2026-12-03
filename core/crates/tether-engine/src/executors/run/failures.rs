//! Hinted error helpers shared by the `run` tool modules.

use super::super::hints::{Failure, HintContext, RunErrorKind, run_failure, with_hint};
use super::RunTools;

impl RunTools {
    /// Builds the hint context for the current availability and network state.
    pub(super) fn hint_context(&self, network_allowed: bool) -> HintContext {
        let availability = self.availability();
        HintContext {
            linux_ready: availability.linux_ready,
            network_allowed,
            ci_configured: availability.ci_ready,
        }
    }

    /// Formats an error message with the hint for a run failure kind.
    pub(super) fn hinted(
        &self,
        message: impl Into<String>,
        kind: RunErrorKind,
        network_allowed: bool,
    ) -> String {
        let failure = run_failure(kind);
        self.hinted_failure(message, &failure, network_allowed)
    }

    /// Formats an error message with the hint for a prepared failure.
    pub(super) fn hinted_failure(
        &self,
        message: impl Into<String>,
        failure: &Failure,
        network_allowed: bool,
    ) -> String {
        with_hint(message, failure, self.hint_context(network_allowed))
    }
}

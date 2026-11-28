//! Repeated tool failure tracking for one model turn.

const FAILURE_HINT: &str = "Next: this call failed twice with the same error. Do not repeat it. Do not delete or rewrite .git, run git_init again, or force push to work around an error. Tell the person what failed, or use another tool.";

#[derive(Default)]
pub(super) struct FailureStreak {
    tool: Option<String>,
    error: String,
    count: u8,
}

impl FailureStreak {
    pub(super) fn reset(&mut self) {
        self.tool = None;
        self.error.clear();
        self.count = 0;
    }

    pub(super) fn success(&mut self) {
        self.reset();
    }

    pub(super) fn failure_hint(&mut self, tool: &str, error: &str) -> Option<&'static str> {
        let signature = signature(error);
        if self.tool.as_deref() == Some(tool) && self.error == signature {
            self.count = self.count.saturating_add(1);
        } else {
            self.tool = Some(tool.to_owned());
            self.error = signature;
            self.count = 1;
        }
        (self.count == 2).then_some(FAILURE_HINT)
    }
}

fn signature(error: &str) -> String {
    error
        .chars()
        .take(200)
        .filter(|character| !character.is_ascii_digit() && !character.is_whitespace())
        .collect()
}

#[cfg(test)]
mod tests {
    use super::FailureStreak;

    #[test]
    fn second_matching_failure_gets_one_hint() {
        let mut streak = FailureStreak::default();
        assert_eq!(streak.failure_hint("run", "exit 1"), None);
        assert_eq!(
            streak.failure_hint("run", "exit 2"),
            Some(super::FAILURE_HINT)
        );
        assert_eq!(streak.failure_hint("run", "exit 3"), None);
    }

    #[test]
    fn success_and_different_failures_reset_the_streak() {
        let mut streak = FailureStreak::default();
        assert_eq!(streak.failure_hint("run", "same"), None);
        streak.success();
        assert_eq!(streak.failure_hint("run", "same"), None);
        assert_eq!(streak.failure_hint("run", "different"), None);
        assert_eq!(streak.failure_hint("run", "same"), None);
        assert!(streak.failure_hint("other", "same").is_none());
        assert!(streak.failure_hint("other", "same").is_some());
    }

    #[test]
    fn digits_and_whitespace_do_not_change_the_error_signature() {
        let mut streak = FailureStreak::default();
        assert_eq!(streak.failure_hint("git", "error 42\n"), None);
        assert!(streak.failure_hint("git", "e r r o r 7").is_some());
    }
}

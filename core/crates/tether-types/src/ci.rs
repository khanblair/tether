/// One job included in a CI run progress event.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CiJob {
    /// Job name, bounded before the event is emitted.
    pub name: String,
    /// Provider job status.
    pub status: String,
    /// Provider conclusion when the job has one.
    pub conclusion: Option<String>,
}

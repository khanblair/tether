//! Session pin tests through the runtime.

use super::tests::ux_runtime;
use crate::SessionRuntimeError;

#[test]
fn pin_session_is_visible_in_session_list_and_can_be_cleared() {
    let (_dir, _db, runtime, session, project) = ux_runtime();

    runtime
        .pin_session(session.as_str().to_owned(), true)
        .unwrap();
    let listed = runtime.list_sessions(project.as_str().to_owned()).unwrap();
    assert_eq!(listed.len(), 1);
    assert!(listed[0].pinned);

    runtime
        .pin_session(session.as_str().to_owned(), false)
        .unwrap();
    let listed = runtime.list_sessions(project.as_str().to_owned()).unwrap();
    assert!(!listed[0].pinned);
}

#[test]
fn pin_session_reports_unknown_id() {
    let (_dir, _db, runtime, _session, _project) = ux_runtime();

    assert!(matches!(
        runtime.pin_session("missing".into(), true),
        Err(SessionRuntimeError::NotFound)
    ));
}

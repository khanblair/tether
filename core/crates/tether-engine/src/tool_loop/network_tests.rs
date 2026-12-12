use std::sync::{Arc, Mutex};

use tether_store::{BlobStore, Store};
use tether_types::{ApprovalKind, Executor, PermissionMode, ProjectId, SessionId, ToolCallId};
use tether_workspace::PathGuard;
use tokio_util::sync::CancellationToken;

use super::{NetworkInput, PreparedCall, ToolLoop, ToolLoopContext};
use crate::{ApprovalAnswer, ApprovalRequest, Approver, BoxFuture};

struct Answerer {
    answer: Mutex<ApprovalAnswer>,
    requests: Mutex<Vec<ApprovalRequest>>,
}

impl Approver for Answerer {
    fn decide(
        &self,
        request: ApprovalRequest,
        _cancel: CancellationToken,
    ) -> BoxFuture<'_, ApprovalAnswer> {
        self.requests.lock().unwrap().push(request);
        let answer = self.answer.lock().unwrap().clone();
        Box::pin(std::future::ready(answer))
    }
}

fn fixture() -> (tempfile::TempDir, Store, BlobStore, SessionId, ProjectId) {
    let root = tempfile::tempdir().unwrap();
    let database = root.path().join("tether.db");
    drop(Store::open(&database).unwrap());
    rusqlite::Connection::open(&database)
        .unwrap()
        .execute_batch(
            "INSERT INTO projects (id, name, path, created_at) VALUES ('p', 'Demo project', 'p', 1);
             INSERT INTO sessions (id, project_id, provider, model_id, mode, status, created_at, updated_at)
             VALUES ('s', 'p', 'openai', 'm', 'ask', 'idle', 1, 1);",
        )
        .unwrap();
    let store = Store::open(&database).unwrap();
    let blobs = BlobStore::open(root.path().join("blobs")).unwrap();
    (root, store, blobs, SessionId::new("s"), ProjectId::new("p"))
}

fn network_call() -> PreparedCall {
    PreparedCall {
        tool: "run".into(),
        effect: crate::permissions::Effect::RunHost,
        target: "apk add ripgrep".into(),
        executor: Some(Executor::Linux),
        payload: serde_json::json!({
            "command": "apk add ripgrep",
            "_network_required": true,
        }),
    }
}

fn skill_install_call() -> PreparedCall {
    PreparedCall {
        tool: "skill_install".into(),
        effect: crate::permissions::Effect::StateWriteGated,
        target: "skill install https://github.com/owner/repo (user)".into(),
        executor: None,
        payload: serde_json::json!({
            "url": "https://github.com/owner/repo",
            "_network_required": true,
        }),
    }
}

#[tokio::test]
async fn network_approval_target_and_project_choices_are_persisted() {
    let (root, mut store, blobs, session, project) = fixture();
    let answerer = Arc::new(Answerer {
        answer: Mutex::new(ApprovalAnswer::Allow { always: true }),
        requests: Mutex::new(Vec::new()),
    });
    let mode = || PermissionMode::Ask;
    let mut context = ToolLoopContext {
        session_id: &session,
        store: &mut store,
        blobs: &blobs,
        cancel: CancellationToken::new(),
        approver: answerer.as_ref(),
        mode: &mode,
        sink: None,
    };
    let runner = ToolLoop::new(PathGuard::new(root.path()).unwrap());
    assert!(
        !runner
            .network_access(
                &mut network_call(),
                NetworkInput {
                    project_id: &project,
                    id: &ToolCallId::new("call-1"),
                    mode: PermissionMode::Ask,
                },
                &mut context,
            )
            .await
            .unwrap()
    );
    assert_eq!(
        context.store.project_network_state(&project).unwrap(),
        Some(true)
    );
    let requests = answerer.requests.lock().unwrap();
    assert_eq!(requests.len(), 1);
    assert_eq!(requests[0].kind, ApprovalKind::NetworkAccess);
    assert_eq!(
        requests[0].target,
        "apk add ripgrep\nDemo project\nThis command needs the network. Allow network access for this project?"
    );
}

#[tokio::test]
async fn allow_once_does_not_persist_and_deny_persists_blocked() {
    let (root, mut store, blobs, session, project) = fixture();
    let answerer = Arc::new(Answerer {
        answer: Mutex::new(ApprovalAnswer::Allow { always: false }),
        requests: Mutex::new(Vec::new()),
    });
    let mode = || PermissionMode::Ask;
    let mut context = ToolLoopContext {
        session_id: &session,
        store: &mut store,
        blobs: &blobs,
        cancel: CancellationToken::new(),
        approver: answerer.as_ref(),
        mode: &mode,
        sink: None,
    };
    let runner = ToolLoop::new(PathGuard::new(root.path()).unwrap());
    assert!(
        runner
            .network_access(
                &mut network_call(),
                NetworkInput {
                    project_id: &project,
                    id: &ToolCallId::new("call-1"),
                    mode: PermissionMode::Ask,
                },
                &mut context,
            )
            .await
            .unwrap()
    );
    assert_eq!(context.store.project_network_state(&project).unwrap(), None);
    *answerer.answer.lock().unwrap() = ApprovalAnswer::Deny { reason: None };
    assert!(
        runner
            .network_access(
                &mut network_call(),
                NetworkInput {
                    project_id: &project,
                    id: &ToolCallId::new("call-2"),
                    mode: PermissionMode::Ask,
                },
                &mut context,
            )
            .await
            .is_err()
    );
    assert_eq!(
        context.store.project_network_state(&project).unwrap(),
        Some(false)
    );
}

#[tokio::test]
async fn knowledge_tools_skill_install_uses_the_project_network_gate() {
    let (root, mut store, blobs, session, project) = fixture();
    let answerer = Arc::new(Answerer {
        answer: Mutex::new(ApprovalAnswer::Allow { always: false }),
        requests: Mutex::new(Vec::new()),
    });
    let mode = || PermissionMode::Ask;
    let mut context = ToolLoopContext {
        session_id: &session,
        store: &mut store,
        blobs: &blobs,
        cancel: CancellationToken::new(),
        approver: answerer.as_ref(),
        mode: &mode,
        sink: None,
    };
    let runner = ToolLoop::new(PathGuard::new(root.path()).unwrap());

    assert!(
        runner
            .network_access(
                &mut skill_install_call(),
                NetworkInput {
                    project_id: &project,
                    id: &ToolCallId::new("skill-call"),
                    mode: PermissionMode::Ask,
                },
                &mut context,
            )
            .await
            .unwrap()
    );
    assert_eq!(
        answerer.requests.lock().unwrap()[0].target,
        "skill install https://github.com/owner/repo (user)\nDemo project\nThis skill install needs the network. Allow network access for this project?"
    );
}

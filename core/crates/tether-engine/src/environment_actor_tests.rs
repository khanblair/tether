use std::fs;
use std::sync::{Arc, Mutex};

use super::super::environment::{EnvironmentReport, EnvironmentSource, LinuxState};
use super::super::prompt::{PromptBuilder, PromptInputs};
use super::super::{EventSink, SessionActor, SessionActorOptions};
use super::report;
use tether_providers::{
    BoxFuture, ChatProvider, ChatRequest, ProviderError, StopReason, StreamEvent,
};
use tether_store::Store;
use tether_types::{CoreEvent, ModelRef, PermissionMode, ProjectId, Provider};
use tokio::sync::{Notify, mpsc};
use tokio_util::sync::CancellationToken;

#[test]
fn environment_is_read_again_for_each_prompt_build() {
    let source = Arc::new(MutableSource::new(report()));
    let first = build_prompt(source.as_ref()).text;

    source.set_network(Some(true));
    let second = build_prompt(source.as_ref()).text;

    assert_ne!(first, second);
    assert!(second.contains("Network for Linux mode: on"));
}

#[tokio::test]
async fn actor_reads_environment_for_each_turn() {
    let directory = tempfile::tempdir().expect("temporary directory");
    let path = directory.path().join("sessions.db");
    let (store, id) = seeded_store(&path);
    let provider = Arc::new(PromptProvider::default());
    let mut initial = report();
    initial.linux = LinuxState::Ready;
    initial.linux_network = Some(false);
    let state = Arc::new(MutableSource::new(initial));
    let factory_provider = Arc::clone(&provider);
    let factory = Arc::new(move || Ok(Arc::clone(&factory_provider) as Arc<dyn ChatProvider>));
    let (actor, handle) = SessionActor::new_with_options(
        store,
        &id,
        factory,
        Arc::new(NoopSink),
        SessionActorOptions {
            tools: None,
            prompt_sources: super::super::prompt::PromptSources::default(),
            network: None,
            environment: state.clone(),
            attachments_root: None,
        },
    )
    .expect("actor");
    let task = tokio::spawn(actor.run());

    handle
        .send_message("first".into())
        .await
        .expect("first turn");
    provider.wait_for_prompt().await;
    state.set_network(Some(true));
    handle
        .send_message("second".into())
        .await
        .expect("second turn");
    provider.wait_for_prompt().await;

    let systems = provider.systems.lock().expect("provider lock").clone();
    assert!(systems[0].contains("Network for Linux mode: off"));
    assert!(systems[1].contains("Network for Linux mode: on"));
    drop(handle);
    task.await.expect("actor task");
}

#[expect(
    clippy::too_many_lines,
    reason = "the actor test checks request copies and saved transcript together"
)]
#[tokio::test]
async fn actor_puts_changes_only_in_the_request_copy() {
    let directory = tempfile::tempdir().expect("temporary directory");
    let path = directory.path().join("sessions.db");
    let (store, id) = seeded_store(&path);
    let provider = Arc::new(PromptProvider::default());
    let state = Arc::new(MutableSource::new(report()));
    let factory_provider = Arc::clone(&provider);
    let factory = Arc::new(move || Ok(Arc::clone(&factory_provider) as Arc<dyn ChatProvider>));
    let memory_root = directory.path().join("memory");
    fs::create_dir_all(directory.path().join("skills").join("new-skill")).expect("skill directory");
    let (actor, handle) = SessionActor::new_with_options(
        store,
        &id,
        factory,
        Arc::new(NoopSink),
        SessionActorOptions {
            tools: None,
            prompt_sources: super::super::prompt::PromptSources {
                memory_root: Some(memory_root),
                ..super::super::prompt::PromptSources::default()
            },
            network: None,
            environment: state.clone(),
            attachments_root: None,
        },
    )
    .expect("actor");
    let task = tokio::spawn(actor.run());

    handle
        .send_message("first".into())
        .await
        .expect("first turn");
    provider.wait_for_prompt().await;
    assert!(
        !format!(
            "{:?}",
            provider.requests.lock().expect("provider lock")[0].messages
        )
        .contains("Environment changed since your last turn")
    );

    state.set_linux(LinuxState::Ready);
    fs::write(
        directory.path().join("skills/new-skill/SKILL.md"),
        "---\nname: new-skill\ndescription: A new test skill.\n---\nUse it.",
    )
    .expect("skill file");
    handle
        .send_message("second".into())
        .await
        .expect("second turn");
    provider.wait_for_prompt().await;
    let requests = provider.requests.lock().expect("provider lock").clone();
    let second = &requests[1].messages;
    let second_text = format!("{:?}", second.last().expect("last request message").parts);
    assert!(second_text.contains("New skill available: new-skill"));
    assert!(second_text.contains("Environment changed since your last turn"));
    assert!(
        second_text.find("New skill available").expect("skill note")
            < second_text
                .find("Environment changed since your last turn")
                .expect("environment notice")
    );

    handle
        .send_message("third".into())
        .await
        .expect("third turn");
    provider.wait_for_prompt().await;
    let requests = provider.requests.lock().expect("provider lock").clone();
    assert!(
        !format!("{:?}", requests[2].messages).contains("Environment changed since your last turn")
    );

    drop(handle);
    task.await.expect("actor task");
    let saved = Store::open(&path).expect("saved store");
    let saved_messages = saved.messages(&id).expect("saved messages");
    assert!(!format!("{saved_messages:?}").contains("Environment changed since your last turn"));
    assert!(!format!("{saved_messages:?}").contains("New skill available"));
}

fn build_prompt(source: &dyn EnvironmentSource) -> super::super::prompt::SystemPrompt {
    let environment = source.report();
    PromptBuilder::build(&PromptInputs {
        mode: environment.mode,
        environment,
        tool_specs: &[],
        global_instructions: "",
        project_instructions: "",
        memory_block: "",
        vault_block: "",
        skills_index: None,
        today: "today",
    })
}

struct MutableSource(Mutex<EnvironmentReport>);

impl MutableSource {
    fn new(value: EnvironmentReport) -> Self {
        Self(Mutex::new(value))
    }

    fn set_network(&self, network: Option<bool>) {
        self.0.lock().expect("test lock").linux_network = network;
    }

    fn set_linux(&self, linux: LinuxState) {
        self.0.lock().expect("test lock").linux = linux;
    }
}

impl EnvironmentSource for MutableSource {
    fn report(&self) -> EnvironmentReport {
        self.0.lock().expect("test lock").clone()
    }
}

#[derive(Default)]
struct PromptProvider {
    requests: Mutex<Vec<ChatRequest>>,
    systems: Mutex<Vec<String>>,
    completed: Notify,
}

impl PromptProvider {
    async fn wait_for_prompt(&self) {
        tokio::time::timeout(std::time::Duration::from_secs(2), self.completed.notified())
            .await
            .expect("prompt completion");
    }
}

impl ChatProvider for PromptProvider {
    fn stream_chat<'a>(
        &'a self,
        request: &'a ChatRequest,
        events: mpsc::Sender<StreamEvent>,
        _cancel: CancellationToken,
    ) -> BoxFuture<'a, Result<(), ProviderError>> {
        Box::pin(async move {
            self.requests
                .lock()
                .expect("provider lock")
                .push(request.clone());
            self.systems
                .lock()
                .expect("provider lock")
                .push(request.system.clone());
            events
                .send(StreamEvent::Finished {
                    stop_reason: StopReason::EndTurn,
                })
                .await
                .expect("finish event");
            self.completed.notify_one();
            Ok(())
        })
    }
}

struct NoopSink;

impl EventSink for NoopSink {
    fn on_event(&self, _event: CoreEvent) {}
}

fn seeded_store(path: &std::path::Path) -> (Store, tether_types::SessionId) {
    let mut store = Store::open(path).expect("store");
    let project = ProjectId::new("01ENVIRONMENTPROJECT0000000");
    rusqlite::Connection::open(path)
        .expect("connection")
        .execute(
            "INSERT INTO projects (id, name, path, created_at) VALUES (?1, 'Test', 'test', 1)",
            [project.as_str()],
        )
        .expect("project");
    let session = store
        .create_session(
            &project,
            &ModelRef {
                provider: Provider::Anthropic,
                model_id: "test-model".into(),
            },
            PermissionMode::Ask,
            1,
        )
        .expect("session");
    (store, session.id)
}

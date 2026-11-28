use std::sync::{Arc, Mutex};

use super::EnvironmentReport as PublicEnvironmentReport;
use super::environment::{CiState, EnvironmentReport, EnvironmentSource, GitState, LinuxState};
use super::prompt::{PromptBuilder, PromptInputs};
use super::{EventSink, SessionActor, SessionActorOptions};
use tether_providers::{
    BoxFuture, ChatProvider, ChatRequest, ProviderError, StopReason, StreamEvent,
};
use tether_store::Store;
use tether_types::{CoreEvent, ModelRef, PermissionMode, ProjectId, Provider};
use tokio::sync::{Notify, mpsc};
use tokio_util::sync::CancellationToken;

fn report() -> EnvironmentReport {
    EnvironmentReport {
        project_name: "Demo".into(),
        workspace_open: true,
        sandbox_programs: Vec::new(),
        linux: LinuxState::NotSetUp,
        ci: CiState::NotConfigured,
        linux_network: None,
        git: GitState {
            repository: false,
            branch: None,
            remote: None,
            github_user: None,
            identity_set: false,
        },
        mode: PermissionMode::Ask,
        skills: 0,
    }
}

#[test]
fn plain_chat_block_has_no_tools() {
    let mut value = report();
    value.workspace_open = false;

    assert_eq!(
        value.render_block(),
        "Project: Demo\nPlatform: Android\nTools: none. The project folder could not be opened, so this is plain chat."
    );
}

#[test]
fn no_packs_and_no_linux_render_the_setup_advice() {
    assert_eq!(
        report().render_block(),
        "Project: Demo (working folder /workspace)\nPlatform: Android\nRun: sandbox no packs; Linux mode not set up; CI not configured\nNetwork for Linux mode: unknown\nGit: no repository, remote none, GitHub not signed in, identity not set\nMode: Ask (auto-allows reads; other actions ask the user)\nSkills: 0. Memory and the vault slice load once when the session starts; memory changes show from the next session, so use vault_search for current notes.\nWithout Linux mode you cannot run npm, pip, git on the command line, or shell pipelines. Use the git tools for git, github_api for GitHub, and web_fetch for the web, and tell the person that Linux mode is needed for the rest."
    );
}

#[test]
fn packs_linux_network_and_git_state_render_together() {
    let mut value = report();
    value.sandbox_programs = vec!["cargo".into(), "node".into()];
    value.linux = LinuxState::Ready;
    value.linux_network = Some(true);
    value.git = GitState {
        repository: true,
        branch: Some("main".into()),
        remote: Some("khanblair/vela-hotel".into()),
        github_user: Some("khanblair".into()),
        identity_set: true,
    };
    value.skills = 11;

    assert_eq!(
        value.render_block(),
        "Project: Demo (working folder /workspace)\nPlatform: Android\nRun: sandbox packs: cargo, node; Linux mode ready; CI not configured\nNetwork for Linux mode: on\nGit: repository yes, branch main, remote khanblair/vela-hotel, GitHub signed in as khanblair, identity set\nMode: Ask (auto-allows reads; other actions ask the user)\nSkills: 11. Memory and the vault slice load once when the session starts; memory changes show from the next session, so use vault_search for current notes."
    );
}

#[test]
fn network_off_adds_only_the_network_advice() {
    let mut value = report();
    value.linux = LinuxState::Ready;
    value.linux_network = Some(false);

    assert!(value.render_block().ends_with(
        "The project network is off, so commands that need the internet fail. Tell the person to turn on Allow network access for this project."
    ));
    assert!(!value.render_block().contains("Without Linux mode"));
}

#[test]
fn linux_repair_uses_the_linux_advice() {
    let mut value = report();
    value.linux = LinuxState::NeedsRepair;
    value.linux_network = Some(true);

    assert!(value.render_block().contains("Linux mode needs repair"));
    assert!(value.render_block().contains("Without Linux mode"));
}

#[test]
fn modes_render_their_existing_permission_wording() {
    let mut value = report();
    value.linux = LinuxState::Ready;
    for (mode, expected) in [
        (
            PermissionMode::Plan,
            "Mode: Plan (read-only investigation; do not edit files or run commands)",
        ),
        (
            PermissionMode::Auto,
            "Mode: Automatic (auto-allows sandbox runs and file edits; other actions ask the user)",
        ),
    ] {
        value.mode = mode;
        assert!(value.render_block().contains(expected));
    }
}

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
            prompt_sources: super::prompt::PromptSources::default(),
            network: None,
            environment: state.clone(),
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

fn build_prompt(source: &dyn EnvironmentSource) -> super::prompt::SystemPrompt {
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

struct MutableSource(Mutex<PublicEnvironmentReport>);

impl MutableSource {
    fn new(value: EnvironmentReport) -> Self {
        Self(Mutex::new(value))
    }

    fn set_network(&self, network: Option<bool>) {
        self.0.lock().expect("test lock").linux_network = network;
    }
}

impl EnvironmentSource for MutableSource {
    fn report(&self) -> PublicEnvironmentReport {
        self.0.lock().expect("test lock").clone()
    }
}

#[derive(Default)]
struct PromptProvider {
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

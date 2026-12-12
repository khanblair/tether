use std::fs;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};

use super::environment::LiveEnvironment;
use super::open::skill_catalog;
use crate::{CoreEventView, EventSink, SecretsPlatformFailure};
use tether_engine::EnvironmentSource;
use tether_skills::SkillSource;
use tether_store::{GitIdentity, Store, project_dir};
use tether_types::{PermissionMode, ProjectId, SessionId};

struct Fixture {
    directory: tempfile::TempDir,
    database: PathBuf,
    project_id: ProjectId,
    session_id: SessionId,
    workspace: PathBuf,
    mode: Arc<Mutex<PermissionMode>>,
}

struct PlainPlatform;

impl crate::SecretsPlatform for PlainPlatform {
    fn wrap(
        &self,
        plaintext: Vec<u8>,
        _context: Vec<u8>,
    ) -> Result<Vec<u8>, SecretsPlatformFailure> {
        Ok(plaintext)
    }

    fn unwrap(
        &self,
        wrapped: Vec<u8>,
        _context: Vec<u8>,
    ) -> Result<Vec<u8>, SecretsPlatformFailure> {
        Ok(wrapped)
    }
}

struct NoopSink;

impl EventSink for NoopSink {
    fn on_event(&self, _event: CoreEventView) {}
}

impl Fixture {
    fn new() -> Self {
        let directory = tempfile::tempdir().expect("temporary directory");
        let database = directory.path().join("tether.db");
        let mut store = Store::open(&database).expect("store");
        let project = store.create_project("Environment", 1).expect("project");
        let workspace = project_dir(&directory.path().join("workspaces"), &project);
        fs::create_dir_all(&workspace).expect("workspace");
        Self {
            directory,
            database,
            project_id: project.id,
            session_id: SessionId::new("01J0SESSION"),
            workspace,
            mode: Arc::new(Mutex::new(PermissionMode::Ask)),
        }
    }

    fn source(&self, workspace_open: bool) -> LiveEnvironment {
        LiveEnvironment::new(
            &self.database,
            self.directory.path(),
            self.project_id.clone(),
            Some(self.session_id.clone()),
            workspace_open.then_some(self.workspace.as_path()),
            Arc::clone(&self.mode),
        )
    }
}

#[test]
fn linux_state_changes_from_not_set_up_to_ready() {
    let fixture = Fixture::new();
    let source = fixture.source(true);

    assert_eq!(
        source.report().linux,
        tether_engine::environment::LinuxState::NotSetUp
    );

    let proot = fixture.directory.path().join("proot");
    let loader = fixture.directory.path().join("loader");
    fs::write(&proot, b"proot").expect("proot");
    fs::write(&loader, b"loader").expect("loader");
    write_executor_paths(fixture.directory.path(), &proot, &loader);
    write_ready_rootfs(&fixture.directory.path().join("linux"));

    assert_eq!(
        source.report().linux,
        tether_engine::environment::LinuxState::Ready
    );
}

#[test]
fn network_state_is_read_from_the_project_store_each_time() {
    let fixture = Fixture::new();
    let source = fixture.source(false);
    let store = Store::open(&fixture.database).expect("store");

    store
        .set_project_network(&fixture.project_id, true, 2)
        .expect("network on");
    assert_eq!(source.report().linux_network, Some(true));

    store
        .set_project_network(&fixture.project_id, false, 3)
        .expect("network off");
    assert_eq!(source.report().linux_network, Some(false));
}

#[test]
fn git_and_github_fields_are_sanitized() {
    let fixture = Fixture::new();
    let source = fixture.source(true);
    let store = Store::open(&fixture.database).expect("store");
    store
        .set_project_remote(
            &fixture.project_id,
            "https://github.com/khanblair/vela-hotel.git",
            "main",
        )
        .expect("remote");
    store
        .set_git_identity(&GitIdentity {
            login: Some("khanblair".into()),
            name: "Blair Khan".into(),
            email: "blair@example.test".into(),
            source: "manual".into(),
            updated_at: 4,
        })
        .expect("identity");
    rusqlite::Connection::open(&fixture.database)
        .expect("connection")
        .execute(
            "INSERT INTO github_token_info (id, kind, scopes_json, login, can_read_repos, checked_at) VALUES (1, 'fine_grained', '[]', 'khanblair', 1, 5)",
            [],
        )
        .expect("token info");
    let before_repo = source.report();
    assert!(!before_repo.git.repository);
    assert_eq!(
        before_repo.git.remote.as_deref(),
        Some("khanblair/vela-hotel")
    );
    assert_eq!(before_repo.git.github_user.as_deref(), Some("khanblair"));
    assert!(before_repo.git.identity_set);

    tether_vcs::Repo::init(&fixture.workspace, "main").expect("git init");
    tether_vcs::Repo::open(&fixture.workspace)
        .expect("open repo")
        .add_remote("origin", "https://github.com/khanblair/current.git")
        .expect("origin");
    let after_repo = source.report();
    assert!(after_repo.git.repository);
    assert_eq!(after_repo.git.branch, None);
    assert_eq!(after_repo.git.remote.as_deref(), Some("khanblair/current"));

    assert_credential_remote_is_hidden(&fixture, &store, &source);
}

fn assert_credential_remote_is_hidden(fixture: &Fixture, store: &Store, source: &LiveEnvironment) {
    let secret = "token-that-must-not-appear";
    let remote = format!("https://x:{secret}@github.com/khanblair/vela-hotel.git");
    store
        .set_project_remote(&fixture.project_id, &remote, "main")
        .expect("credential remote");
    tether_vcs::Repo::open(&fixture.workspace)
        .expect("open repo")
        .add_remote("origin", &remote)
        .expect("credential origin");
    let sanitized = source.report();
    assert!(!format!("{sanitized:?}").contains(secret));
    assert_eq!(sanitized.git.remote, None);
}

#[test]
fn skills_count_uses_the_same_live_catalog() {
    let fixture = Fixture::new();
    let skills = fixture.directory.path().join("skills");
    write_skill(&skills, "one");
    write_skill(&skills, "two");
    let source = fixture.source(false);

    let report = source.report();
    let store = Store::open(&fixture.database).expect("store");
    let catalog = skill_catalog(&store, None, fixture.directory.path(), &fixture.project_id)
        .expect("catalog");
    assert_eq!(report.skills, catalog.skills.len());
}

#[test]
fn bundled_skills_use_the_files_root_for_catalog() {
    let fixture = Fixture::new();
    let store = Store::open(&fixture.database).expect("store");

    let catalog = skill_catalog(&store, None, fixture.directory.path(), &fixture.project_id)
        .expect("catalog");
    let bundled_root = fixture.directory.path().join("skills-bundled");

    assert_eq!(catalog.skills.len(), 5);
    assert!(catalog.skills.iter().all(|skill| {
        skill.source == SkillSource::Bundled && skill.dir.starts_with(&bundled_root)
    }));
    assert!(
        catalog
            .skills
            .iter()
            .all(|skill| !skill.dir.starts_with(env!("CARGO_MANIFEST_DIR")))
    );
}

#[test]
fn moved_chat_folder_is_reported_for_a_project_session() {
    let fixture = Fixture::new();
    let name = tether_store::chat_move_folder_name(&fixture.session_id);
    fs::create_dir(fixture.workspace.join(&name)).expect("moved chat folder");

    assert_eq!(fixture.source(true).report().moved_chat_folder, Some(name));
}

#[test]
fn moved_chat_folder_suffix_is_reported_when_the_base_name_is_taken() {
    let fixture = Fixture::new();
    let name = tether_store::chat_move_folder_name(&fixture.session_id);
    fs::create_dir(fixture.workspace.join(format!("{name}-2"))).expect("moved chat folder");

    assert_eq!(
        fixture.source(true).report().moved_chat_folder,
        Some(format!("{name}-2"))
    );
}

#[test]
fn missing_moved_chat_folder_is_not_reported() {
    let fixture = Fixture::new();

    assert_eq!(fixture.source(true).report().moved_chat_folder, None);
}

#[test]
fn chat_environment_does_not_report_a_moved_folder() {
    let fixture = Fixture::new();
    let source = LiveEnvironment::new_chat(
        &fixture.database,
        fixture.directory.path(),
        fixture.project_id.clone(),
        Arc::clone(&fixture.mode),
    );

    assert_eq!(source.report().moved_chat_folder, None);
}

#[test]
fn project_profile_is_read_again_for_each_report() {
    let fixture = Fixture::new();
    let source = fixture.source(true);
    fs::write(
        fixture.workspace.join("package.json"),
        r#"{"scripts":{"build":"unsafe"}}"#,
    )
    .expect("package");

    let profile = source.report().profile.expect("profile");
    assert_eq!(profile.commands, ["npm run build"]);

    fs::remove_file(fixture.workspace.join("package.json")).expect("remove package");
    assert!(source.report().profile.is_none());
}

#[test]
#[expect(
    clippy::too_many_lines,
    reason = "The readiness fixture moves one project through several environment states."
)]
fn environment_report_maps_several_project_states() {
    let fixture = Fixture::new();
    let store = Store::open(&fixture.database).expect("store");
    store
        .set_project_defaults(&fixture.project_id, None, Some(PermissionMode::Auto))
        .expect("mode");
    let vault = crate::SecretVault::new(
        fixture
            .directory
            .path()
            .join("secrets")
            .to_string_lossy()
            .into_owned(),
        Arc::new(PlainPlatform),
    );
    let runtime = super::SessionRuntime::new(
        fixture.database.to_str().expect("database path"),
        vault,
        Arc::new(NoopSink),
    )
    .expect("runtime");

    let initial = runtime
        .environment_report(fixture.project_id.as_str())
        .expect("initial report");
    assert!(initial.workspace_open);
    assert_eq!(initial.linux, crate::LinuxStateView::NotSetUp);
    assert_eq!(initial.mode, "Automatic");
    assert!(
        initial
            .issues
            .iter()
            .any(|issue| { issue.kind == crate::EnvironmentIssueKindView::LinuxNotSetUp })
    );

    write_executor_paths(
        fixture.directory.path(),
        &fixture.directory.path().join("proot"),
        &fixture.directory.path().join("loader"),
    );
    std::fs::write(fixture.directory.path().join("proot"), b"proot").expect("proot");
    std::fs::write(fixture.directory.path().join("loader"), b"loader").expect("loader");
    write_ready_rootfs(&fixture.directory.path().join("linux"));
    tether_vcs::Repo::init(&fixture.workspace, "main").expect("git init");
    store
        .set_project_network(&fixture.project_id, true, 2)
        .expect("network");
    store
        .set_project_remote(
            &fixture.project_id,
            "https://github.com/owner/project.git",
            "main",
        )
        .expect("remote");
    store
        .set_git_identity(&GitIdentity {
            login: Some("owner".into()),
            name: "Owner".into(),
            email: "owner@example.test".into(),
            source: "manual".into(),
            updated_at: 3,
        })
        .expect("identity");
    rusqlite::Connection::open(&fixture.database)
        .expect("connection")
        .execute(
            "INSERT INTO github_token_info (id, kind, scopes_json, login, can_read_repos, checked_at) VALUES (1, 'fine_grained', '[]', 'owner', 1, 4)",
            [],
        )
        .expect("GitHub login");

    let ready = runtime
        .environment_report(fixture.project_id.as_str())
        .expect("ready report");
    assert_eq!(ready.linux, crate::LinuxStateView::Ready);
    assert_eq!(ready.linux_network, Some(true));
    assert!(ready.repository);
    assert_eq!(ready.branch, None);
    assert_eq!(ready.remote.as_deref(), Some("owner/project"));
    assert_eq!(ready.github_user.as_deref(), Some("owner"));
    assert!(ready.identity_set);
    assert!(
        !ready
            .issues
            .iter()
            .any(|issue| issue.kind == crate::EnvironmentIssueKindView::NetworkOff)
    );
}

fn write_executor_paths(root: &Path, proot: &Path, loader: &Path) {
    let text = format!(
        "packs_root={}\nlinux_root={}\nproot_path={}\nloader_path={}\n",
        root.join("packs").display(),
        root.join("linux").display(),
        proot.display(),
        loader.display()
    );
    fs::create_dir_all(root.join("executors")).expect("executor directory");
    fs::write(root.join("executors/paths.conf"), text).expect("executor paths");
}

fn write_ready_rootfs(root: &Path) {
    fs::create_dir_all(root.join("rootfs/alpine")).expect("rootfs");
    let state = serde_json::json!({
        "alpine_version": "3.20",
        "image": {
            "arch": "aarch64",
            "url": "https://example.invalid/alpine.tar.gz",
            "sha256": "aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa",
            "size_bytes": 1,
            "max_extracted_bytes": 1
        },
        "files": [],
        "ready": true,
        "skipped_special": 0
    });
    fs::write(
        root.join("rootfs/alpine.json"),
        serde_json::to_vec(&state).expect("rootfs state"),
    )
    .expect("write rootfs state");
}

fn write_skill(root: &Path, name: &str) {
    let folder = root.join(name);
    fs::create_dir_all(&folder).expect("skill directory");
    fs::write(
        folder.join("SKILL.md"),
        format!("---\nname: {name}\ndescription: Test skill\n---\nBody"),
    )
    .expect("skill");
}

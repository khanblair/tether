use std::fs;
use std::io::{Read, Write};
use std::net::{TcpListener, TcpStream};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::time::{Duration, Instant};
use std::{error::Error, fmt};

use tether_secrets::Secret;

use super::clone::{CloneInnerOptions, classify_gix_error, clone_inner, credential_action};
use super::test_support::{TempDir, add_commit, git_ok, init_repo, write};
use super::{CancellationToken, CloneError, ClonePhase, CloneProgress, CloneRequest, clone};

struct Progress {
    updates: AtomicUsize,
    cancel_on_receiving: Option<CancellationToken>,
}

impl CloneProgress for Progress {
    fn update(&self, phase: ClonePhase, _received: u64, _total: Option<u64>) {
        self.updates.fetch_add(1, Ordering::Relaxed);
        if phase == ClonePhase::Receiving
            && let Some(cancel) = &self.cancel_on_receiving
        {
            cancel.cancel();
        }
    }
}

fn file_url(path: &std::path::Path) -> String {
    reqwest::Url::from_file_path(path)
        .expect("fixture path is a file URL")
        .to_string()
}

fn request(url: String, dest: &std::path::Path) -> CloneRequest {
    CloneRequest {
        url,
        dest: dest.to_owned(),
        depth: None,
        branch: None,
        credentials: None,
    }
}

#[test]
fn file_clone_is_complete_and_shallow_clone_has_one_commit() {
    let (source_dir, _) = init_repo("clone-source");
    write(&source_dir.path().join("nested/file.txt"), b"source\n");
    add_commit(source_dir.path(), "one");
    write(&source_dir.path().join("nested/file.txt"), b"newer\n");
    add_commit(source_dir.path(), "two");
    let parent = TempDir::new("clone-dest");
    let full_path = parent.path().join("full");
    let progress = Progress {
        updates: AtomicUsize::new(0),
        cancel_on_receiving: None,
    };
    let full = clone(
        CloneRequest {
            credentials: Some(Secret::from_text("fake-token")),
            ..request(file_url(source_dir.path()), &full_path)
        },
        &progress,
        &CancellationToken::new(),
    )
    .expect("full clone");
    assert_eq!(
        git_ok(full.path(), &["rev-parse", "HEAD"]),
        git_ok(source_dir.path(), &["rev-parse", "HEAD"])
    );
    assert_eq!(
        fs::read(full.path().join("nested/file.txt")).expect("cloned file"),
        b"newer\n"
    );
    let config = fs::read(full.path().join(".git/config")).expect("clone config");
    assert!(!String::from_utf8_lossy(&config).contains("fake-token"));

    let shallow_path = parent.path().join("shallow");
    let shallow = clone(
        CloneRequest {
            depth: Some(1),
            ..request(file_url(source_dir.path()), &shallow_path)
        },
        &progress,
        &CancellationToken::new(),
    )
    .expect("shallow clone");
    assert_eq!(
        git_ok(shallow.path(), &["rev-list", "--count", "HEAD"]),
        b"1\n"
    );
}

#[test]
fn clone_branch_cancel_destination_and_url_guards_work() {
    let (source_dir, _) = init_repo("clone-guards-source");
    write(&source_dir.path().join("file.txt"), b"main\n");
    add_commit(source_dir.path(), "main");
    git_ok(source_dir.path(), &["checkout", "-b", "feature"]);
    write(&source_dir.path().join("file.txt"), b"feature\n");
    add_commit(source_dir.path(), "feature");
    let parent = TempDir::new("clone-guards-dest");
    branch_clone(source_dir.path(), parent.path());
    cancellation_leaves_no_destination(source_dir.path(), parent.path());
    destination_and_url_guards(source_dir.path(), parent.path());
}

#[test]
#[expect(
    clippy::too_many_lines,
    reason = "credential cases cover URL parsing and exact host matching"
)]
fn private_clone_credentials_are_only_returned_for_github() {
    let github = gix::credentials::helper::Action::Get(gix::credentials::protocol::Context {
        url: Some("https://github.com/owner/repo.git".into()),
        ..Default::default()
    });
    let other_host = gix::credentials::helper::Action::Get(gix::credentials::protocol::Context {
        url: Some("https://github.example.test/owner/repo.git".into()),
        ..Default::default()
    });
    let lookalike_host =
        gix::credentials::helper::Action::Get(gix::credentials::protocol::Context {
            url: Some("https://github.com.evil.test/owner/repo.git".into()),
            ..Default::default()
        });
    let evil_prefix = gix::credentials::helper::Action::Get(gix::credentials::protocol::Context {
        url: Some("https://evilgithub.com/owner/repo.git".into()),
        ..Default::default()
    });
    let malformed = gix::credentials::helper::Action::Get(gix::credentials::protocol::Context {
        url: Some("https://[malformed".into()),
        ..Default::default()
    });
    let github_with_port =
        gix::credentials::helper::Action::Get(gix::credentials::protocol::Context {
            url: Some("https://github.com:8443/owner/repo.git".into()),
            ..Default::default()
        });
    let prefilled = gix::credentials::helper::Action::Get(gix::credentials::protocol::Context {
        protocol: Some("https".into()),
        host: Some("github.com".into()),
        ..Default::default()
    });
    let accepted = credential_action(&github, "fake-token", "github.com")
        .expect("credential callback")
        .expect("GitHub credential");
    assert_eq!(accepted.identity.username, "x-access-token");
    assert_eq!(accepted.identity.password, "fake-token");
    let next = gix::credentials::protocol::Context::try_from(&accepted.next)
        .expect("destructured context");
    assert_eq!(
        next.url.as_deref().map(Vec::as_slice),
        Some(b"https://github.com/owner/repo.git".as_slice())
    );
    assert_eq!(next.protocol.as_deref(), Some("https"));
    assert_eq!(next.host.as_deref(), Some("github.com"));
    assert!(
        credential_action(&other_host, "fake-token", "github.com")
            .expect("credential callback")
            .is_none()
    );
    for action in [&lookalike_host, &evil_prefix, &malformed] {
        assert!(
            credential_action(action, "fake-token", "github.com")
                .expect("credential callback")
                .is_none()
        );
    }
    assert!(
        credential_action(&github_with_port, "fake-token", "github.com")
            .expect("credential callback")
            .is_none()
    );
    assert!(
        credential_action(&github_with_port, "fake-token", "github.com:8443")
            .expect("credential callback")
            .is_some()
    );
    assert!(
        credential_action(&prefilled, "fake-token", "github.com")
            .expect("credential callback")
            .is_some()
    );
}

#[test]
fn classifier_maps_gix_error_chain_messages_without_exposing_details() {
    for (message, expected) in [
        (
            "No credentials were returned at all as if the credential helper isn't functioning unknowingly",
            CloneError::Unauthorized,
        ),
        (
            "Credentials provided for \"https://github.com/owner/repo.git\" were not accepted by the remote",
            CloneError::Unauthorized,
        ),
        ("Received HTTP status 401", CloneError::Unauthorized),
        ("Received HTTP status 403", CloneError::Unauthorized),
        ("Received HTTP status 404", CloneError::NotFound),
        (
            "HTTP status client error (404 Not Found) for url (https://github.com/owner/repo.git/info/refs?service=git-upload-pack)",
            CloneError::NotFound,
        ),
        ("client error (Connect)", CloneError::Network),
        ("tcp connect error", CloneError::Network),
        ("Connection refused (os error 61)", CloneError::Network),
        (
            "The remote didn't have any ref that matched 'nope-branch'",
            CloneError::Failed,
        ),
    ] {
        let error = MessageError(message);
        assert_eq!(classify_gix_error(&error), expected);
    }
}

#[test]
fn local_http_404_is_classified_as_not_found() {
    let (url, server) = local_server(404);
    let parent = TempDir::new("clone-http-404");
    let cancel = CancellationToken::new();
    let request = request(url, &parent.path().join("repo"));
    let error = clone_inner(
        &request.url,
        &request,
        &parent.path().join("temp"),
        CloneInnerOptions {
            progress: &Progress {
                updates: AtomicUsize::new(0),
                cancel_on_receiving: None,
            },
            cancel: &cancel.atomic(),
            credential_host: &server.host,
        },
    )
    .expect_err("404 clone");
    assert!(matches!(error, CloneError::NotFound));
    assert!(server.finish() > 0);
}

#[test]
fn closed_http_port_is_classified_as_network() {
    let listener = TcpListener::bind("127.0.0.1:0").expect("bind closed-port fixture");
    let port = listener.local_addr().expect("closed-port address").port();
    drop(listener);
    let parent = TempDir::new("clone-http-closed");
    let cancel = CancellationToken::new();
    let request = request(
        format!("http://127.0.0.1:{port}/owner/repo.git"),
        &parent.path().join("repo"),
    );
    let error = clone_inner(
        &request.url,
        &request,
        &parent.path().join("temp"),
        CloneInnerOptions {
            progress: &Progress {
                updates: AtomicUsize::new(0),
                cancel_on_receiving: None,
            },
            cancel: &cancel.atomic(),
            credential_host: &format!("127.0.0.1:{port}"),
        },
    )
    .expect_err("closed port");
    assert!(matches!(error, CloneError::Network));
}

#[test]
fn cancelled_http_clone_wins_over_the_remote_error() {
    let (url, server) = local_server(404);
    let parent = TempDir::new("clone-http-cancelled");
    let cancel = CancellationToken::new();
    cancel.cancel();
    let request = request(url, &parent.path().join("repo"));
    let error = clone_inner(
        &request.url,
        &request,
        &parent.path().join("temp"),
        CloneInnerOptions {
            progress: &Progress {
                updates: AtomicUsize::new(0),
                cancel_on_receiving: None,
            },
            cancel: &cancel.atomic(),
            credential_host: &server.host,
        },
    )
    .expect_err("cancelled clone");
    assert!(matches!(error, CloneError::Cancelled));
    let _ = server.finish();
}

#[derive(Debug)]
struct MessageError(&'static str);

impl fmt::Display for MessageError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(self.0)
    }
}

impl Error for MessageError {}

struct LocalServer {
    host: String,
    join: std::thread::JoinHandle<usize>,
}

/// Serves `status` with an empty body to each request and returns how many it saw. `gix` will
/// not send credentials over plain HTTP, so this fixture only covers failures that need none.
#[expect(
    clippy::excessive_nesting,
    reason = "the fixture loop handles nonblocking accept and one request at a time"
)]
fn local_server(status: u16) -> (String, LocalServer) {
    let listener = TcpListener::bind("127.0.0.1:0").expect("bind local HTTP fixture");
    let port = listener.local_addr().expect("local HTTP address").port();
    let host = format!("127.0.0.1:{port}");
    let url = format!("http://{host}/owner/repo.git");
    listener
        .set_nonblocking(true)
        .expect("nonblocking local HTTP fixture");
    let join = std::thread::spawn(move || {
        let deadline = Instant::now() + Duration::from_secs(5);
        let mut requests = 0;
        while Instant::now() < deadline {
            match listener.accept() {
                Ok((mut stream, _)) => {
                    read_request(&mut stream);
                    requests += 1;
                    write_response(&mut stream, status);
                    break;
                }
                Err(error) if error.kind() == std::io::ErrorKind::WouldBlock => {
                    std::thread::yield_now();
                }
                Err(error) => panic!("accept local HTTP fixture: {error}"),
            }
        }
        requests
    });
    (url, LocalServer { host, join })
}

fn read_request(stream: &mut TcpStream) {
    let mut bytes = Vec::new();
    let mut buffer = [0; 1024];
    // macOS and BSD hand back a non-blocking socket when the listener is non-blocking.
    stream
        .set_nonblocking(false)
        .expect("blocking HTTP fixture stream");
    stream
        .set_read_timeout(Some(Duration::from_secs(2)))
        .expect("HTTP read timeout");
    while !bytes.windows(4).any(|window| window == b"\r\n\r\n") {
        let count = stream.read(&mut buffer).expect("HTTP request");
        if count == 0 {
            break;
        }
        bytes.extend_from_slice(&buffer[..count]);
    }
}

fn write_response(stream: &mut TcpStream, status: u16) {
    let reason = if status == 404 { "Not Found" } else { "Error" };
    let response =
        format!("HTTP/1.1 {status} {reason}\r\nContent-Length: 0\r\nConnection: close\r\n\r\n");
    stream
        .write_all(response.as_bytes())
        .expect("HTTP response");
}

impl LocalServer {
    fn finish(self) -> usize {
        self.join.join().expect("local HTTP server")
    }
}

fn branch_clone(source: &std::path::Path, parent: &std::path::Path) {
    let branch_path = parent.join("branch");
    let progress = Progress {
        updates: AtomicUsize::new(0),
        cancel_on_receiving: None,
    };
    let branch = clone(
        CloneRequest {
            branch: Some(String::from("feature")),
            ..request(file_url(source), &branch_path)
        },
        &progress,
        &CancellationToken::new(),
    )
    .expect("branch clone");
    assert_eq!(
        fs::read(branch.path().join("file.txt")).expect("branch file"),
        b"feature\n"
    );
}

fn cancellation_leaves_no_destination(source: &std::path::Path, parent: &std::path::Path) {
    let cancelled_path = parent.join("cancelled");
    let cancel = CancellationToken::new();
    let progress = Progress {
        updates: AtomicUsize::new(0),
        cancel_on_receiving: Some(cancel.clone()),
    };
    assert!(matches!(
        clone(
            request(file_url(source), &cancelled_path),
            &progress,
            &cancel
        ),
        Err(CloneError::Cancelled)
    ));
    assert!(!cancelled_path.exists());
}

fn destination_and_url_guards(source: &std::path::Path, parent: &std::path::Path) {
    let progress = Progress {
        updates: AtomicUsize::new(0),
        cancel_on_receiving: None,
    };
    let non_empty = parent.join("non-empty");
    fs::create_dir_all(&non_empty).expect("create destination");
    fs::write(non_empty.join("keep"), b"keep").expect("write destination");
    assert!(matches!(
        clone(
            request(file_url(source), &non_empty),
            &progress,
            &CancellationToken::new()
        ),
        Err(CloneError::DestinationNotEmpty)
    ));

    for url in [
        "http://host/repo",
        "ssh://host/repo",
        "git://host/repo",
        "https://user:pw@host/repo",
    ] {
        let error = clone(
            CloneRequest {
                credentials: Some(Secret::from_text("fake-token")),
                ..request(url.to_owned(), &parent.join("invalid"))
            },
            &progress,
            &CancellationToken::new(),
        )
        .expect_err("URL must be rejected");
        assert!(matches!(error, CloneError::InvalidUrl));
        assert!(!format!("{error:?}").contains("fake-token"));
    }
}

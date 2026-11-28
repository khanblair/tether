use super::hints::{Failure, HintContext, RunErrorKind, next_step, run_failure};
use super::router::{RouteError, ShellFeature, route_failure};

fn context() -> HintContext {
    HintContext {
        linux_ready: false,
        network_allowed: false,
        ci_configured: false,
    }
}

#[test]
fn no_executor_has_the_default_next_step_without_ci() {
    assert_eq!(
        next_step(
            &Failure::NoExecutor {
                command: "npm test".into(),
            },
            context(),
        ),
        "Next: ask the person to set up Linux mode in Settings, Executors. For git use the git tools, for GitHub use github_api, for a web page use web_fetch."
    );
}

#[test]
fn no_executor_mentions_ci_only_when_configured() {
    let mut ctx = context();
    ctx.ci_configured = true;
    assert!(
        next_step(
            &Failure::NoExecutor {
                command: "x".into()
            },
            ctx
        )
        .contains("CI")
    );
    assert!(
        !next_step(
            &Failure::NoExecutor {
                command: "x".into()
            },
            context()
        )
        .contains("CI")
    );
}

#[test]
fn each_advice_has_the_exact_next_move() {
    let ctx = context();
    assert_eq!(
        next_step(&Failure::LinuxNotSetUp, ctx),
        "Next: ask the person to set up Linux mode in Settings, Executors. For git use the git tools, for GitHub use github_api, for a web page use web_fetch."
    );
    assert_eq!(
        next_step(
            &Failure::SandboxMissingPack {
                program: "python".into()
            },
            ctx
        ),
        "Next: use Linux mode for this program, or ask the person to install the runtime pack in Settings, Executors."
    );
    assert_eq!(
        next_step(&Failure::BackgroundNeedsLinux, ctx),
        "Next: background runs need Linux mode. Ask the person to set it up, or run the command in the foreground if it ends by itself."
    );
    assert_eq!(
        next_step(&Failure::NetworkOff, ctx),
        "Next: the project network is off. Ask the person to turn on Allow network access for this project in Settings, Executors, then run the command again."
    );
    assert_eq!(next_step(&Failure::GitNeedsLinux, ctx), "");
    assert_eq!(
        next_step(&Failure::GitLogin, ctx),
        "Next: the git command line has no GitHub login. Use git_push for pushing, or the git tools for the rest. If you must use the command line, run the same single git command again with git_auth: true and the person will be asked."
    );
    assert_eq!(
        next_step(&Failure::GitAuthLogin, ctx),
        "Next: the GitHub login was rejected or has expired. Tell the person to sign in again in Settings, GitHub."
    );
    assert_eq!(
        next_step(&Failure::GitBaseline, ctx),
        "Next: The Linux git files changed since setup. In Settings, Executors, remove Linux mode and set it up again."
    );
    assert_eq!(next_step(&Failure::BadArgument, ctx), "");
}

#[test]
fn every_route_error_has_an_explicit_hint_entry() {
    let errors = [
        RouteError::InvalidCommand,
        RouteError::ExplicitUnavailable {
            executor: tether_types::Executor::Linux,
            reason: "Linux mode is not set up".into(),
        },
        RouteError::NoExecutor {
            command: "x".into(),
        },
        RouteError::GitTools,
        RouteError::Shell(ShellFeature::Pipe),
    ];
    for error in &errors {
        let failure = route_failure(error);
        std::mem::drop(next_step(&failure, context()));
    }
}

#[test]
fn every_run_error_kind_has_an_explicit_hint_entry() {
    for kind in RunErrorKind::ALL {
        let failure = run_failure(kind);
        std::mem::drop(next_step(&failure, context()));
    }
}

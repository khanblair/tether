//! Linux mode process execution and Alpine root filesystem management.

mod error;
mod extract;
mod git_baseline;
mod manifest;
mod packages;
mod proot;
mod rootfs;
mod rootfs_io;
mod rootfs_remove;
#[cfg(test)]
mod rootfs_remove_tests;
mod runner;
mod shell;

pub use error::LinuxError;
pub use git_baseline::{BaselineError, rewrite as rewrite_git_baseline, verify_or_create};
pub use manifest::{RootfsFetcher, RootfsImage, RootfsManifest, verify_rootfs_manifest};
pub use packages::{SetupRequest, install_base_packages, setup};
pub use portable_pty::PtySize;
pub use proot::{
    CommandOptions, GuestEnvironment, NetworkPolicy, ProotConfig, SessionKind,
    classify_network_failure,
};
pub use rootfs::{NoopProgress, RootfsManager, RootfsProgress, RootfsStatus};
pub use rootfs_remove::{LinuxUsage, RemoveReport};
pub use runner::{
    LinuxRunReport, LinuxRunner, RunCommand, RunOutcome, RunRequest, RunRequestCommand, RunSpec,
};
pub use shell::LinuxShell;
pub use tether_sandbox::{CappedOutput, OutputSink};

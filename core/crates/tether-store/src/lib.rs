//! SQLite storage: schema, migrations, queries, blobs.
//!
//! P1-02 holds the connection and schema 0001. Queries and the blob store arrive with the
//! tasks that need them.

mod approvals;
mod blob_prune;
#[cfg(test)]
mod blob_prune_tests;
mod budgets;
mod chat_workspace;
#[cfg(test)]
mod chat_workspace_tests;
mod checkpoint_inputs;
mod checkpoints;
mod connector_links;
#[cfg(test)]
mod connector_links_tests;
mod context;
#[cfg(test)]
mod context_tests;
mod db;
mod drawer_preferences;
mod error;
mod mcp_servers;
mod mcp_servers_update;
#[cfg(test)]
#[path = "mcp_servers_update_tests.rs"]
mod mcp_servers_update_tests;
mod migrations;
#[cfg(test)]
mod migrations_tests;
mod models;
#[cfg(test)]
mod models_tests;
mod permission_rules;
#[cfg(test)]
mod permission_rules_tests;
mod pins;
#[cfg(test)]
mod pins_tests;
mod project_delete;
#[cfg(test)]
mod project_delete_tests;
mod project_metadata;
mod project_network;
#[cfg(test)]
mod project_network_tests;
mod project_trust;
mod projects;
#[cfg(test)]
mod projects_tests;
mod prompt_snapshots;
mod provider_configs;
mod retention;
#[cfg(test)]
mod retention_tests;
pub mod run_history;
#[cfg(test)]
mod schema_tests;
mod session_archive;
#[cfg(test)]
mod session_archive_tests;
mod session_bypass;
#[cfg(test)]
mod session_bypass_tests;
mod session_context;
mod session_empty;
#[cfg(test)]
mod session_empty_tests;
mod session_fts;
mod session_load;
mod session_move;
#[cfg(test)]
mod session_move_tests;
#[cfg(test)]
mod session_origin_tests;
mod session_plans;
#[cfg(test)]
mod session_plans_tests;
#[cfg(test)]
mod session_reasoning_tests;
mod session_rows;
mod session_search;
mod session_title;
mod sessions;
#[cfg(test)]
mod sessions_rules_tests;
#[cfg(test)]
mod sessions_tests;
mod skill_settings;
mod todos;
#[cfg(test)]
mod todos_tests;
mod usage;
#[cfg(test)]
mod usage_tests;
pub mod vault_index;

pub use approvals::ApprovalRecord;
pub use blob_prune::PruneReport;
pub use budgets::BudgetSettings;
pub use chat_workspace::ProjectKind;
pub use checkpoints::{BlobStore, Checkpoint, CheckpointFile, SnapshotInput};
pub use connector_links::ConnectorLink;
pub use context::{CompactionRecord, new_compaction_id};
pub use db::Store;
pub use drawer_preferences::DrawerVisibility;
pub use error::StoreError;
pub use mcp_servers::{
    McpServerEnvRecord, McpServerHeaderRecord, McpServerRecord, McpToolSettingRecord,
};
pub use mcp_servers_update::{McpServerUpdate, McpServerUrlSecretRecord};
pub use models::{CATALOG_TTL_MS, catalog_is_fresh};
pub use project_delete::ProjectStorage;
pub use project_metadata::{GitIdentity, ProjectRemote};
pub use projects::{ProjectArchive, ProjectDefaults, ProjectRecord, project_dir};
pub use prompt_snapshots::PromptSnapshot;
pub use session_fts::SessionSearchHit;
pub use session_move::chat_move_folder_name;
pub use sessions::{SessionOrigin, SessionRecord};
pub use skill_settings::SkillChange;
pub use usage::{
    DayUsage, ModelUsage, ProjectUsage, ResponseUsageRecord, UsageTotals, UsageWindows,
    usage_day_offset,
};

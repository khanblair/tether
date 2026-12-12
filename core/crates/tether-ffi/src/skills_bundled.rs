use std::path::Path;

/// Materializes and returns the bundled skills for an app files root.
pub(crate) fn bundled_skills(files_root: &Path) -> Vec<tether_skills::BundledSkill> {
    let root = files_root.join("skills-bundled");
    drop(tether_skills::bundled::materialize(&root));
    tether_skills::bundled::discovery_skills(&root)
}

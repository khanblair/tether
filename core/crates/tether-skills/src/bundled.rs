//! Small, embedded skills shipped with Tether.

use std::path::{Path, PathBuf};

use crate::BundledSkill;

/// One embedded bundled skill.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct BundledSkillText {
    /// Skill folder and public name.
    pub name: &'static str,
    /// Complete embedded SKILL.md text.
    pub contents: &'static str,
}

static SKILLS: [BundledSkillText; 5] = [
    BundledSkillText {
        name: "code-review",
        contents: include_str!("../bundled/code-review/SKILL.md"),
    },
    BundledSkillText {
        name: "commit-message",
        contents: include_str!("../bundled/commit-message/SKILL.md"),
    },
    BundledSkillText {
        name: "debug-failing-test",
        contents: include_str!("../bundled/debug-failing-test/SKILL.md"),
    },
    BundledSkillText {
        name: "git-workflow",
        contents: include_str!("../bundled/git-workflow/SKILL.md"),
    },
    BundledSkillText {
        name: "write-tests",
        contents: include_str!("../bundled/write-tests/SKILL.md"),
    },
];

/// Returns the embedded skills in stable name order.
#[must_use]
pub fn skills() -> &'static [BundledSkillText] {
    &SKILLS
}

/// Returns the embedded skills in stable name order.
#[must_use]
pub fn bundled_skills() -> &'static [BundledSkillText] {
    skills()
}

/// Returns discovery descriptors for a source tree containing bundled files.
#[must_use]
pub fn discovery_skills(root: &Path) -> Vec<BundledSkill> {
    skills()
        .iter()
        .map(|skill| BundledSkill {
            name: skill.name.to_owned(),
            source: root.join(skill.name),
        })
        .collect()
}

/// Returns the package directory containing the embedded source files.
#[must_use]
pub fn package_root() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("bundled")
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        DiscoverInput, ScanVerdict, SkillFile, SkillSource, SkillsCatalog, parse_skill, scan_skill,
        skills_index,
    };
    use std::fs;

    #[test]
    fn bundled_skills_parse_scan_fit_and_sort() {
        let names = skills().iter().map(|skill| skill.name).collect::<Vec<_>>();
        assert!(names.windows(2).all(|pair| pair[0] < pair[1]));
        for skill in skills() {
            let document = parse_skill(skill.name, skill.contents).unwrap();
            let report = scan_skill(&[SkillFile {
                path: format!("{}/SKILL.md", skill.name),
                bytes: skill.contents.as_bytes().to_vec(),
            }]);
            assert_ne!(report.verdict, ScanVerdict::Blocked, "{}", skill.name);
            assert!(document.body.chars().count() < 24_000);
        }
        let temp = tempfile::tempdir().unwrap();
        let user = temp.path().join("user");
        let bundled_root = temp.path().join("bundled");
        for skill in skills() {
            let path = bundled_root.join(skill.name);
            fs::create_dir_all(&path).unwrap();
            fs::write(path.join("SKILL.md"), skill.contents).unwrap();
        }
        let catalog = SkillsCatalog::discover(DiscoverInput {
            project_root: None,
            project_trusted: false,
            user_dir: &user,
            bundled: &discovery_skills(&bundled_root),
        });
        assert_eq!(catalog.skills.len(), skills().len());
        assert!(
            catalog
                .skills
                .iter()
                .all(|skill| skill.source == SkillSource::Bundled)
        );
        assert!(skills_index(&catalog, 2_000).chars().count() <= 2_000);
    }
}

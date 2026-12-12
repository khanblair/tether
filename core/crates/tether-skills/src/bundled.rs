//! Small, embedded skills shipped with Tether.

use std::fs;
use std::io;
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

/// Materializes the embedded skills below an app-owned root.
///
/// Existing files are left untouched when their contents already match. Symlinked skill folders
/// and `SKILL.md` files are rejected so materialization never writes through them.
///
/// # Errors
/// Returns an I/O error when the root or a skill file cannot be created, read, or written, or
/// when a skill folder or `SKILL.md` is a symbolic link.
pub fn materialize(root: &Path) -> io::Result<()> {
    fs::create_dir_all(root)?;
    for skill in skills() {
        let directory = root.join(skill.name);
        ensure_directory(&directory)?;
        let file = directory.join("SKILL.md");
        match fs::symlink_metadata(&file) {
            Ok(metadata) if metadata.file_type().is_symlink() => {
                return Err(symlink_error(&file));
            }
            Ok(_) => write_if_changed(&file, skill.contents)?,
            Err(error) if error.kind() == io::ErrorKind::NotFound => {
                fs::write(&file, skill.contents)?;
            }
            Err(error) => return Err(error),
        }
    }
    Ok(())
}

fn write_if_changed(path: &Path, contents: &str) -> io::Result<()> {
    if fs::read(path)? != contents.as_bytes() {
        fs::write(path, contents)?;
    }
    Ok(())
}

fn ensure_directory(path: &Path) -> io::Result<()> {
    match fs::symlink_metadata(path) {
        Ok(metadata) if metadata.file_type().is_symlink() => Err(symlink_error(path)),
        Ok(metadata) if metadata.is_dir() => Ok(()),
        Ok(_) => Err(io::Error::new(
            io::ErrorKind::InvalidInput,
            format!("bundled skill path is not a directory: {}", path.display()),
        )),
        Err(error) if error.kind() == io::ErrorKind::NotFound => {
            fs::create_dir_all(path)?;
            ensure_directory(path)
        }
        Err(error) => Err(error),
    }
}

fn symlink_error(path: &Path) -> io::Error {
    io::Error::new(
        io::ErrorKind::InvalidInput,
        format!("bundled skill path is a symbolic link: {}", path.display()),
    )
}

/// Returns the host-only package directory containing the embedded source files. It is not valid
/// on a device.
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

    #[test]
    fn materialize_writes_parseable_skills_and_preserves_identical_files() {
        let temp = tempfile::tempdir().unwrap();
        materialize(temp.path()).unwrap();

        for skill in skills() {
            let path = temp.path().join(skill.name).join("SKILL.md");
            assert_eq!(fs::read_to_string(&path).unwrap(), skill.contents);
            parse_skill(skill.name, &fs::read_to_string(path).unwrap()).unwrap();
        }
        let modified = skills()
            .iter()
            .map(|skill| {
                fs::metadata(temp.path().join(skill.name).join("SKILL.md"))
                    .unwrap()
                    .modified()
                    .unwrap()
            })
            .collect::<Vec<_>>();

        materialize(temp.path()).unwrap();

        let after = skills()
            .iter()
            .map(|skill| {
                fs::metadata(temp.path().join(skill.name).join("SKILL.md"))
                    .unwrap()
                    .modified()
                    .unwrap()
            })
            .collect::<Vec<_>>();
        assert_eq!(modified, after);
    }

    #[test]
    fn materialize_restores_an_edited_skill() {
        let temp = tempfile::tempdir().unwrap();
        materialize(temp.path()).unwrap();
        let path = temp.path().join("code-review/SKILL.md");
        fs::write(&path, "user edit").unwrap();

        materialize(temp.path()).unwrap();

        assert_eq!(fs::read_to_string(path).unwrap(), skills()[0].contents);
    }

    #[cfg(unix)]
    #[test]
    fn materialize_rejects_a_symlinked_skill_folder() {
        use std::os::unix::fs::symlink;

        let temp = tempfile::tempdir().unwrap();
        let target = temp.path().join("target");
        fs::create_dir(&target).unwrap();
        fs::write(target.join("SKILL.md"), b"sentinel").unwrap();
        symlink(&target, temp.path().join("code-review")).unwrap();

        let error = materialize(temp.path()).unwrap_err();

        assert_eq!(error.kind(), io::ErrorKind::InvalidInput);
        assert_eq!(fs::read(target.join("SKILL.md")).unwrap(), b"sentinel");
    }
}

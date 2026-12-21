//! Prepare all outputs before checking or writing them.

use std::{
    fs,
    io::{ErrorKind, Write},
    path::PathBuf,
};

use tempfile::NamedTempFile;

use crate::Result;

pub struct PreparedOutput {
    pub path: PathBuf,
    pub content: String,
}

pub fn update(outputs: &[PreparedOutput], check: bool) -> Result<Vec<PathBuf>> {
    let mut changed = Vec::new();
    for output in outputs {
        let current = match crate::source::read_text(&output.path) {
            Ok(content) => Some(content),
            Err(error)
                if error
                    .downcast_ref::<std::io::Error>()
                    .is_some_and(|error| error.kind() == ErrorKind::NotFound) =>
            {
                None
            }
            Err(error) => return Err(format!("{}: {error}", output.path.display()).into()),
        };
        if current.as_deref() != Some(&output.content) {
            changed.push((output, current.is_some()));
        }
    }
    if check && !changed.is_empty() {
        return Err(format!(
            "missing or stale outputs: {}",
            changed
                .iter()
                .map(|(output, _)| output.path.display().to_string())
                .collect::<Vec<_>>()
                .join(", ")
        )
        .into());
    }
    for (output, existed) in &changed {
        let parent = output
            .path
            .parent()
            .ok_or("output must have a parent directory")?;
        fs::create_dir_all(parent)?;
        let mut temporary = NamedTempFile::new_in(parent)?;
        if output.path.exists() {
            temporary
                .as_file()
                .set_permissions(fs::metadata(&output.path)?.permissions())?;
        }
        temporary.write_all(output.content.as_bytes())?;
        if *existed {
            temporary.persist(&output.path)?;
        } else {
            // Missing paths may alias after filesystem case/Unicode normalization.
            temporary.persist_noclobber(&output.path)?;
        }
    }
    Ok(changed
        .into_iter()
        .map(|(output, _)| output.path.clone())
        .collect())
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;
    use tempfile::tempdir;

    #[test]
    fn checks_without_writing_and_only_replaces_changed_files() {
        let temp = tempdir().unwrap();
        let path = temp.path().join("nested/result.md");
        let outputs = [PreparedOutput {
            path: path.clone(),
            content: "Hello\n".into(),
        }];
        assert!(update(&outputs, true).is_err());
        assert!(!path.exists());
        assert_eq!(
            update(&outputs, false).unwrap(),
            std::slice::from_ref(&path)
        );
        assert_eq!(fs::read_to_string(&path).unwrap(), "Hello\n");
        let modified = fs::metadata(&path).unwrap().modified().unwrap();
        assert!(update(&outputs, true).unwrap().is_empty());
        assert!(update(&outputs, false).unwrap().is_empty());
        assert_eq!(modified, fs::metadata(&path).unwrap().modified().unwrap());
        fs::write(&path, "Hello\r\n").unwrap();
        assert!(update(&outputs, true).unwrap().is_empty());
        assert_eq!(fs::read_to_string(&path).unwrap(), "Hello\r\n");
    }

    #[test]
    fn inspects_all_existing_targets_before_writing() {
        let temp = tempdir().unwrap();
        let good = temp.path().join("good.md");
        fs::write(&good, "Original").unwrap();
        let outputs = [
            PreparedOutput {
                path: good.clone(),
                content: "New".into(),
            },
            PreparedOutput {
                path: temp.path().to_path_buf(),
                content: "Cannot replace directory".into(),
            },
        ];
        assert!(update(&outputs, false).is_err());
        assert_eq!(fs::read_to_string(good).unwrap(), "Original");
    }

    #[test]
    fn never_overwrites_a_target_that_appeared_after_inspection() {
        let temp = tempdir().unwrap();
        let path = temp.path().join("new.md");
        // Two planned new paths can alias on a case-insensitive or normalizing filesystem.
        let outputs = [
            PreparedOutput {
                path: path.clone(),
                content: "First".into(),
            },
            PreparedOutput {
                path: path.clone(),
                content: "Second".into(),
            },
        ];
        assert!(update(&outputs, false).is_err());
        assert_eq!(fs::read_to_string(path).unwrap(), "First");
    }

    #[cfg(unix)]
    #[test]
    fn replacement_preserves_existing_permissions() {
        use std::os::unix::fs::PermissionsExt;
        let temp = tempdir().unwrap();
        let path = temp.path().join("private.md");
        fs::write(&path, "old").unwrap();
        fs::set_permissions(&path, fs::Permissions::from_mode(0o640)).unwrap();
        update(
            &[PreparedOutput {
                path: path.clone(),
                content: "new".into(),
            }],
            false,
        )
        .unwrap();
        assert_eq!(
            fs::metadata(path).unwrap().permissions().mode() & 0o777,
            0o640
        );
    }
}

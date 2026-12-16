// Each `tests/*.rs` file compiles as its own crate, so any helper not used by
// a particular file shows up as dead code in that crate. Allow it globally.
#![allow(dead_code)]

use assert_fs::prelude::*;
use predicates::prelude::*;
use std::{fs, io, path::Path};

pub fn create_test_file(
    name: &str,
    content: &str,
) -> Result<assert_fs::NamedTempFile, Box<dyn std::error::Error>> {
    let file = assert_fs::NamedTempFile::new(name)?;
    file.write_str(content)?;
    Ok(file)
}

pub fn create_working_dir() -> Result<assert_fs::TempDir, Box<dyn std::error::Error>> {
    Ok(assert_fs::TempDir::new()?)
}

pub fn assert_files_equal(file1: &std::path::Path, file2: &std::path::Path) {
    assert!(predicate::path::eq_file(file1).eval(file2));
}

/// Check the complete extracted tree, including empty directories and file types.
pub fn assert_manifest(root: &Path, dirs: &[&str], files: &[(&str, &[u8])]) -> io::Result<()> {
    fn walk(root: &Path, dir: &Path, dirs: &[&str], files: &[(&str, &[u8])]) -> io::Result<usize> {
        let mut count = 0;
        for entry in fs::read_dir(dir)? {
            let entry = entry?;
            let path = entry.path();
            let relative = path.strip_prefix(root).unwrap();
            let kind = entry.file_type()?;
            if kind.is_dir() {
                assert!(
                    dirs.iter().any(|name| relative == Path::new(name)),
                    "unexpected directory {relative:?}"
                );
                count += walk(root, &path, dirs, files)?;
            } else {
                assert!(kind.is_file(), "unexpected file type at {relative:?}");
                let (_, bytes) = files
                    .iter()
                    .find(|(name, _)| relative == Path::new(name))
                    .unwrap_or_else(|| panic!("unexpected file {relative:?}"));
                assert_eq!(fs::read(&path)?, *bytes, "bytes at {relative:?}");
            }
            count += 1;
        }
        Ok(count)
    }

    assert_eq!(
        walk(root, root, dirs, files)?,
        dirs.len() + files.len(),
        "missing entries under {root:?}; expected directories {dirs:?} and files {:?}",
        files.iter().map(|(name, _)| name).collect::<Vec<_>>()
    );
    Ok(())
}

pub fn assert_listing(stdout: &[u8], expected: &[&str]) -> Result<(), std::str::Utf8Error> {
    let mut names: Vec<_> = std::str::from_utf8(stdout)?.lines().collect();
    names.sort_unstable();
    let mut expected = expected.to_vec();
    expected.sort_unstable();
    assert_eq!(names, expected, "archive listing differs");
    Ok(())
}

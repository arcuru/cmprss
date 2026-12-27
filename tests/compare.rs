#![cfg(all(feature = "tar", feature = "cli"))]

mod compare {
    mod tar {
        use assert_cmd::prelude::*;
        use assert_fs::TempDir;
        use std::fs::{self, File, FileTimes};
        #[cfg(unix)]
        use std::os::unix::fs::PermissionsExt;
        use std::path::Path;
        use std::process::Command;
        use std::time::{Duration, UNIX_EPOCH};

        const MTIME_SECS: u64 = 1_700_000_000;
        const EXECUTABLE: &str = "orig/nested/file-513";

        fn set_mtime(path: &Path, seconds: u64) {
            File::options()
                .write(true)
                .open(path)
                .unwrap()
                .set_times(FileTimes::new().set_modified(UNIX_EPOCH + Duration::from_secs(seconds)))
                .unwrap();
        }

        fn create_fixture(root: &Path) {
            fs::create_dir_all(root.join("orig/nested/empty")).unwrap();
            // Exercise TAR block boundaries and larger binary payloads. Each
            // file can be regenerated independently from its name and length.
            for (relative, len) in [
                ("orig/file-0", 0),
                ("orig/file-1", 1),
                ("orig/nested/file-511", 511),
                ("orig/nested/file-512", 512),
                (EXECUTABLE, 513),
                ("orig/file-8191", 8191),
                ("orig/file-8192", 8192),
                ("orig/nested/file-8193", 8193),
            ] {
                let path = root.join(relative);
                let data: Vec<u8> = (0..len).map(|i| ((73 * i + 90) % 256) as u8).collect();
                fs::write(&path, data).unwrap();
                #[cfg(unix)]
                {
                    let mode = if relative == EXECUTABLE { 0o755 } else { 0o644 };
                    fs::set_permissions(&path, fs::Permissions::from_mode(mode)).unwrap();
                }
                set_mtime(&path, MTIME_SECS);
            }
        }

        fn assert_directory(case: &str, expected: &Path, actual: &Path, relative: &Path) {
            let sorted_names = |root: &Path| {
                let mut names: Vec<_> = fs::read_dir(root.join(relative))
                    .unwrap()
                    .map(|entry| entry.unwrap().file_name())
                    .collect();
                names.sort();
                names
            };
            let expected_names = sorted_names(expected);
            let actual_names = sorted_names(actual);
            assert_eq!(
                expected_names.len(),
                actual_names.len(),
                "{case}: entry count mismatch at {}: expected {expected_names:?}, got {actual_names:?}",
                relative.display()
            );
            for (expected_name, actual_name) in expected_names.into_iter().zip(actual_names) {
                let relative = relative.join(expected_name);
                assert_eq!(
                    relative,
                    relative.with_file_name(actual_name),
                    "{case}: relative path mismatch"
                );
                let expected_path = expected.join(&relative);
                let actual_path = actual.join(&relative);
                let expected_meta = fs::symlink_metadata(&expected_path).unwrap();
                let actual_meta = fs::symlink_metadata(&actual_path).unwrap();
                assert_eq!(
                    expected_meta.file_type(),
                    actual_meta.file_type(),
                    "{case}: entry type mismatch at {}",
                    relative.display()
                );
                if expected_meta.is_dir() {
                    assert_directory(case, expected, actual, &relative);
                } else {
                    assert!(
                        expected_meta.is_file(),
                        "unexpected fixture entry: {relative:?}"
                    );
                    let entry = format!(
                        "{case}: {} ({} bytes)",
                        relative.display(),
                        expected_meta.len()
                    );
                    assert!(
                        fs::read(expected_path).unwrap() == fs::read(actual_path).unwrap(),
                        "{entry}: file bytes mismatch (restored length: {})",
                        actual_meta.len()
                    );
                    #[cfg(unix)]
                    assert_eq!(
                        expected_meta.permissions().mode() & 0o111,
                        actual_meta.permissions().mode() & 0o111,
                        "{entry}: executable bits mismatch"
                    );
                    let mtime_secs = |meta: &fs::Metadata| {
                        meta.modified()
                            .unwrap()
                            .duration_since(UNIX_EPOCH)
                            .ok()
                            .map(|time| time.as_secs())
                    };
                    assert_eq!(
                        mtime_secs(&expected_meta),
                        mtime_secs(&actual_meta),
                        "{entry}: mtime seconds mismatch"
                    );
                }
            }
        }

        fn tar_dir(dir: &Path, archive: &Path) {
            // Run from the parent so the archive contains the source basename.
            let output = Command::new("tar")
                .arg("cf")
                .arg(archive)
                .arg(dir.file_name().unwrap())
                .current_dir(dir.parent().unwrap())
                .output()
                .expect("Failed to execute tar");
            assert!(
                output.status.success(),
                "tar cf failed: {}",
                String::from_utf8_lossy(&output.stderr)
            );
        }

        fn untar_archive(archive: &Path, output_dir: &Path) {
            let mut command = Command::new("tar");
            // Restore archived permissions even under a restrictive umask.
            #[cfg(unix)]
            command.arg("-p");
            let output = command
                .arg("-xf")
                .arg(archive)
                .arg("-C")
                .arg(output_dir)
                .output()
                .expect("Failed to execute tar");
            assert!(
                output.status.success(),
                "tar xf failed: {}",
                String::from_utf8_lossy(&output.stderr)
            );
        }

        fn cmprss_dir(dir: &Path, archive: &Path) {
            Command::cargo_bin("cmprss")
                .unwrap()
                .arg("tar")
                .arg(dir)
                .arg(archive)
                .assert()
                .success();
        }

        fn dcmprss_archive(archive: &Path, output_dir: &Path) {
            Command::cargo_bin("cmprss")
                .unwrap()
                .arg("tar")
                .arg("--extract")
                .arg(archive)
                .arg(output_dir)
                .assert()
                .success();
        }

        fn compare_pair(case: &str, pack: fn(&Path, &Path), unpack: fn(&Path, &Path)) {
            let temp = TempDir::new().unwrap();
            let expected = temp.path().join("expected");
            let actual = temp.path().join("actual");
            let archive = temp.path().join("archive.tar");
            create_fixture(&expected);
            fs::create_dir(&actual).unwrap();

            pack(&expected.join("orig"), &archive);
            unpack(&archive, &actual);
            assert_directory(case, &expected, &actual, Path::new("."));
        }

        #[test]
        fn tar_tar() {
            compare_pair("tar_tar", tar_dir, untar_archive);
        }

        #[test]
        fn cmprss_cmprss() {
            compare_pair("cmprss_cmprss", cmprss_dir, dcmprss_archive);
        }

        #[test]
        fn cmprss_tar() {
            compare_pair("cmprss_tar", cmprss_dir, untar_archive);
        }

        #[test]
        fn tar_cmprss() {
            compare_pair("tar_cmprss", tar_dir, dcmprss_archive);
        }

        fn compare_modified_fixture(case: &str, modify: impl FnOnce(&Path)) {
            let expected = TempDir::new().unwrap();
            let actual = TempDir::new().unwrap();
            create_fixture(expected.path());
            create_fixture(actual.path());
            modify(actual.path());
            assert_directory(case, expected.path(), actual.path(), Path::new("."));
        }

        #[test]
        #[should_panic(expected = "entry count mismatch")]
        fn assert_directory_fails_on_missing_entries() {
            compare_modified_fixture("missing entries", |root| {
                fs::remove_dir_all(root.join("orig")).unwrap();
            });
        }

        #[test]
        #[should_panic(expected = "entry count mismatch")]
        fn assert_directory_fails_on_extra_entries() {
            compare_modified_fixture("extra entries", |root| {
                fs::write(root.join("orig/extra"), []).unwrap();
            });
        }

        #[test]
        #[should_panic(expected = "file bytes mismatch")]
        fn assert_directory_fails_on_changed_bytes() {
            compare_modified_fixture("changed bytes", |root| {
                let path = root.join(EXECUTABLE);
                let mut data = fs::read(&path).unwrap();
                data[0] ^= 1;
                fs::write(&path, data).unwrap();
                set_mtime(&path, MTIME_SECS);
            });
        }

        #[cfg(unix)]
        #[test]
        #[should_panic(expected = "executable bits mismatch")]
        fn assert_directory_fails_on_lost_executable_bits() {
            compare_modified_fixture("lost executable bits", |root| {
                fs::set_permissions(root.join(EXECUTABLE), fs::Permissions::from_mode(0o644))
                    .unwrap();
            });
        }

        #[test]
        #[should_panic(expected = "mtime seconds mismatch")]
        fn assert_directory_fails_on_changed_mtime() {
            compare_modified_fixture("changed mtime", |root| {
                set_mtime(&root.join(EXECUTABLE), MTIME_SECS + 30);
            });
        }

        #[test]
        #[should_panic(expected = "tar cf failed")]
        fn tar_dir_fails_on_nonzero_tar_exit() {
            let working_dir = TempDir::new().unwrap();
            tar_dir(
                &working_dir.path().join("absent"),
                &working_dir.path().join("missing.tar"),
            );
        }

        #[test]
        #[should_panic(expected = "tar xf failed")]
        fn untar_archive_fails_on_nonzero_tar_exit() {
            let working_dir = TempDir::new().unwrap();
            let archive = working_dir.path().join("garbage.tar");
            fs::write(&archive, b"not a tar archive").unwrap();
            untar_archive(&archive, working_dir.path());
        }
    }
}

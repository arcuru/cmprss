#![cfg(all(feature = "tar", feature = "cli"))]

use assert_cmd::prelude::*;
use assert_fs::prelude::*;
use predicates::prelude::*;
use std::process::Command;

mod common;
use common::*;

mod tar {
    use super::*;

    mod roundtrip {
        use super::*;

        #[test]
        fn stdout_without_tempdir() -> Result<(), Box<dyn std::error::Error>> {
            let file = create_test_file("test.txt", "streamed content")?;
            let dir = create_working_dir()?;
            let output = Command::cargo_bin("cmprss")?
                .env("TMPDIR", dir.child("missing").path())
                .arg("tar")
                .arg(file.path())
                .assert()
                .success();
            ::tar::Archive::new(output.get_output().stdout.as_slice()).unpack(dir.path())?;
            assert_manifest(dir.path(), &[], &[("test.txt", b"streamed content")])?;
            Ok(())
        }

        /// Tar roundtrip with a single file
        ///
        /// ``` bash
        /// cmprss tar test.txt archive.tar
        /// cmprss tar --extract archive.tar .
        /// ```
        #[test]
        fn explicit() -> Result<(), Box<dyn std::error::Error>> {
            let file = create_test_file("test.txt", "garbage data for testing")?;
            let working_dir = create_working_dir()?;
            let archive = working_dir.child("archive.tar");
            archive.assert(predicate::path::missing());

            let mut compress = Command::cargo_bin("cmprss")?;
            compress.arg("tar").arg(file.path()).arg(archive.path());
            compress.assert().success();
            archive.assert(predicate::path::is_file());

            let extracted = create_working_dir()?;
            let mut extract = Command::cargo_bin("cmprss")?;
            extract
                .arg("tar")
                .arg("--extract")
                .arg(archive.path())
                .arg(extracted.path());
            extract.assert().success();

            assert_manifest(
                extracted.path(),
                &[],
                &[("test.txt", b"garbage data for testing")],
            )?;

            Ok(())
        }

        #[test]
        fn infer_extraction_to_existing_directory() -> Result<(), Box<dyn std::error::Error>> {
            let file = create_test_file("x", "hello")?;
            let working_dir = create_working_dir()?;
            let archive = working_dir.child("archive.tar");
            let extensionless = working_dir.child("payload");
            Command::cargo_bin("cmprss")?
                .arg("tar")
                .arg(file.path())
                .arg(archive.path())
                .assert()
                .success();
            std::fs::copy(archive.path(), extensionless.path())?;

            for (dir, flags, input) in [
                ("inferred", &["tar"][..], extensionless.path()),
                ("explicit", &["tar", "-e"][..], extensionless.path()),
                ("by_suffix", &[][..], archive.path()),
            ] {
                let output = working_dir.child(dir);
                output.create_dir_all()?;
                Command::cargo_bin("cmprss")?
                    .args(flags)
                    .arg("-o")
                    .arg(output.path())
                    .arg(input)
                    .assert()
                    .success();
                assert_manifest(output.path(), &[], &[("x", b"hello")])?;
            }

            let output = working_dir.child("unknown");
            output.create_dir_all()?;
            Command::cargo_bin("cmprss")?
                .arg("-o")
                .arg(output.path())
                .arg(extensionless.path())
                .assert()
                .failure()
                .stderr(predicate::str::contains("Could not determine compressor"));
            assert_manifest(output.path(), &[], &[])?;
            Ok(())
        }

        /// The explicit format wins even without an output suffix or -c.
        #[test]
        fn explicit_two() -> Result<(), Box<dyn std::error::Error>> {
            let working_dir = create_working_dir()?;
            working_dir.child("a").write_str("first input")?;
            working_dir.child("b").write_str("second input")?;
            for (name, flags) in [
                ("archive.zip", &[][..]),
                ("forced-action.zip", &["-c"][..]),
                ("archive", &[][..]),
                ("archive.tar", &[][..]),
            ] {
                Command::cargo_bin("cmprss")?
                    .current_dir(&working_dir)
                    .args(["tar", "--ignore-pipes"])
                    .args(flags)
                    .args(["a", "b", name])
                    .assert()
                    .success();

                let archive = working_dir.child(name);
                let bytes = std::fs::read(archive.path())?;
                assert_eq!(bytes.get(257..262), Some(&b"ustar"[..]), "{name}");

                let extracted = create_working_dir()?;
                Command::cargo_bin("cmprss")?
                    .args(["tar", "--extract"])
                    .arg(archive.path())
                    .arg(extracted.path())
                    .assert()
                    .success();
                assert_manifest(
                    extracted.path(),
                    &[],
                    &[("a", b"first input"), ("b", b"second input")],
                )?;
            }

            Ok(())
        }

        /// Tar roundtrip with a single file inferring output filename
        /// Compressing: output = './test.txt.tar'
        /// Extracting:  output = '.'
        ///
        /// ``` bash
        /// cmprss tar test.txt
        /// cmprss tar --extract test.txt.tar
        /// ```
        #[test]
        fn implicit() -> Result<(), Box<dyn std::error::Error>> {
            let file = create_test_file("test.txt", "garbage data for testing")?;
            let working_dir = create_working_dir()?;
            let archive = working_dir.child("test.txt.tar");
            archive.assert(predicate::path::missing());

            let mut compress = Command::cargo_bin("cmprss")?;
            compress
                .current_dir(&working_dir)
                .arg("tar")
                .arg("--ignore-pipes")
                .arg(file.path());
            compress.assert().success();
            archive.assert(predicate::path::is_file());

            let extracted = create_working_dir()?;
            let mut extract = Command::cargo_bin("cmprss")?;
            extract
                .current_dir(&extracted)
                .arg("tar")
                .arg("--ignore-pipes")
                .arg("--extract")
                .arg(archive.path());
            extract.assert().success();

            assert_manifest(
                extracted.path(),
                &[],
                &[("test.txt", b"garbage data for testing")],
            )?;

            Ok(())
        }

        /// Tar roundtrip with multiple files inferring output
        /// Uses the first file's name to generate the output filename
        /// Compressing: output = './test.txt.tar'
        /// Extracting:  output = '.'
        ///
        /// ``` bash
        /// cmprss tar test.txt test2.txt
        /// cmprss tar test.txt.tar
        /// ```
        #[test]
        fn implicit_two() -> Result<(), Box<dyn std::error::Error>> {
            let file = create_test_file("test.txt", "garbage data for testing")?;
            let file2 = create_test_file("test2.txt", "more garbage data for testing")?;
            let working_dir = create_working_dir()?;
            let archive = working_dir.child("test.txt.tar");
            archive.assert(predicate::path::missing());

            let mut compress = Command::cargo_bin("cmprss")?;
            compress
                .current_dir(&working_dir)
                .arg("tar")
                .arg("--ignore-pipes")
                .arg(file.path())
                .arg(file2.path());
            compress.assert().success();
            archive.assert(predicate::path::is_file());

            let extracted = create_working_dir()?;
            let mut extract = Command::cargo_bin("cmprss")?;
            extract
                .current_dir(&extracted)
                .arg("--ignore-pipes")
                .arg(archive.path());
            extract.assert().success();

            assert_manifest(
                extracted.path(),
                &[],
                &[
                    ("test.txt", b"garbage data for testing"),
                    ("test2.txt", b"more garbage data for testing"),
                ],
            )?;

            Ok(())
        }
    }
}

#[test]
fn bare_format_collision_does_not_write() -> Result<(), Box<dyn std::error::Error>> {
    let cwd = create_working_dir()?;
    cwd.child("tar").write_str("literal input")?;
    cwd.child("a").write_str("another input")?;
    let output = cwd.child("backup.tar");

    for flags in [&[][..], &["--force", "-c"][..]] {
        Command::cargo_bin("cmprss")?
            .current_dir(&cwd)
            .args(["tar", "--ignore-pipes"])
            .args(flags)
            .args(["a", "backup.tar"])
            .assert()
            .failure()
            .stderr(predicate::str::contains("Ambiguous format argument 'tar'"))
            .stderr(predicate::str::contains("./tar"));
        if flags.is_empty() {
            output.assert(predicate::path::missing());
            output.write_str("do not overwrite")?;
        } else {
            assert_eq!(std::fs::read(output.path())?, b"do not overwrite");
        }
    }

    Command::cargo_bin("cmprss")?
        .current_dir(&cwd)
        .args(["--ignore-pipes", "./tar", "a", "literal.tar"])
        .assert()
        .success();
    let extracted = create_working_dir()?;
    ::tar::Archive::new(std::fs::File::open(cwd.child("literal.tar").path())?)
        .unpack(extracted.path())?;
    assert_manifest(
        extracted.path(),
        &[],
        &[("tar", b"literal input"), ("a", b"another input")],
    )?;
    Ok(())
}

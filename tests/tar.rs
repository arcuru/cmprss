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
            assert_files_equal(file.path(), &dir.child("test.txt"));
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

            let mut extract = Command::cargo_bin("cmprss")?;
            extract
                .arg("tar")
                .arg("--extract")
                .arg(archive.path())
                .arg(working_dir.path());
            extract.assert().success();

            // Assert the files are identical
            assert_files_equal(file.path(), &working_dir.child("test.txt"));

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
                assert_files_equal(file.path(), &output.child("x"));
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
            Ok(())
        }

        /// Tar roundtrip with multiple files
        ///
        /// ``` bash
        /// cmprss tar test.txt test2.txt archive.tar
        /// cmprss tar --extract archive.tar .
        /// ```
        #[test]
        fn explicit_two() -> Result<(), Box<dyn std::error::Error>> {
            let file = create_test_file("test.txt", "garbage data for testing")?;
            let file2 = create_test_file("test2.txt", "more garbage data for testing")?;
            let working_dir = create_working_dir()?;
            let archive = working_dir.child("archive.tar");
            archive.assert(predicate::path::missing());

            let mut compress = Command::cargo_bin("cmprss")?;
            compress
                .arg("tar")
                .arg(file.path())
                .arg(file2.path())
                .arg(archive.path());
            compress.assert().success();
            archive.assert(predicate::path::is_file());

            let mut extract = Command::cargo_bin("cmprss")?;
            extract
                .arg("tar")
                .arg("--extract")
                .arg(archive.path())
                .arg(working_dir.path());
            extract.assert().success();

            // Assert the files are identical
            assert_files_equal(file.path(), &working_dir.child("test.txt"));
            assert_files_equal(file2.path(), &working_dir.child("test2.txt"));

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
            let working_dir = create_persistent_working_dir()?;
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

            let mut extract = Command::cargo_bin("cmprss")?;
            extract
                .current_dir(&working_dir)
                .arg("tar")
                .arg("--ignore-pipes")
                .arg("--extract")
                .arg(archive.path());
            extract.assert().success();

            // Assert the files are identical
            assert_files_equal(file.path(), &working_dir.child("test.txt"));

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
            let working_dir = create_persistent_working_dir()?;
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

            let mut extract = Command::cargo_bin("cmprss")?;
            extract
                .current_dir(&working_dir)
                .arg("--ignore-pipes")
                .arg(archive.path());
            extract.assert().success();

            // Assert the files are identical
            assert_files_equal(file.path(), &working_dir.child("test.txt"));
            assert_files_equal(file2.path(), &working_dir.child("test2.txt"));

            Ok(())
        }
    }
}

#![cfg(all(feature = "lz4", feature = "cli"))]

use assert_cmd::prelude::*;
use assert_fs::{TempDir, prelude::*};
use predicates::prelude::*;
use std::{fs::File, process::Stdio};

#[path = "support/stream_cli.rs"]
mod stream_cli;
use stream_cli::{PAYLOAD, command, roundtrip_input};

mod lz4 {
    use super::*;

    mod roundtrip {
        use super::*;

        /// LZ4 roundtrip using explicit filenames
        /// Compressing: input = test.txt, output = test.txt.lz4
        /// Extracting:  input = test.txt.lz4, output = test_extracted.txt
        ///
        /// ``` bash
        /// cmprss lz4 --compress test.txt test.txt.lz4 --progress=off
        /// cmprss lz4 --extract test.txt.lz4 test_extracted.txt --progress=off
        /// ```
        #[test]
        fn explicit() -> Result<(), Box<dyn std::error::Error>> {
            let file = roundtrip_input()?;
            let cwd = TempDir::new()?;
            let archive = cwd.child("test.txt.lz4");
            let extracted_file = cwd.child("test_extracted.txt");

            command("lz4", &cwd)?
                .arg("--compress")
                .arg(file.path())
                .arg(archive.path())
                .arg("--progress=off")
                .assert()
                .success();
            archive.assert(predicate::path::exists());

            command("lz4", &cwd)?
                .arg("--extract")
                .arg(archive.path())
                .arg(extracted_file.path())
                .arg("--progress=off")
                .assert()
                .success();
            extracted_file.assert(predicate::path::exists());

            extracted_file.assert(PAYLOAD);
            Ok(())
        }

        /// LZ4 roundtrip using stdin
        /// Compressing: input = stdin, output = test.txt.lz4
        /// Extracting:  input = test.txt.lz4, output = test_extracted.txt
        ///
        /// ``` bash
        /// cat test.txt | cmprss lz4 --compress --output test.txt.lz4 --progress=off
        /// cmprss lz4 --extract test.txt.lz4 test_extracted.txt --progress=off
        /// ```
        #[test]
        fn stdin() -> Result<(), Box<dyn std::error::Error>> {
            let file = roundtrip_input()?;
            let cwd = TempDir::new()?;
            let archive = cwd.child("test.txt.lz4");
            let extracted_file = cwd.child("test_extracted.txt");

            command("lz4", &cwd)?
                .arg("--compress")
                .arg("--output")
                .arg(archive.path())
                .arg("--progress=off")
                .stdin(Stdio::from(File::open(file.path())?))
                .assert()
                .success();
            archive.assert(predicate::path::exists());

            command("lz4", &cwd)?
                .arg("--extract")
                .arg(archive.path())
                .arg(extracted_file.path())
                .arg("--progress=off")
                .assert()
                .success();
            extracted_file.assert(predicate::path::exists());

            extracted_file.assert(PAYLOAD);
            Ok(())
        }

        /// LZ4 roundtrip using stdout
        /// Compressing: input = test.txt, output = stdout
        /// Extracting:  input = test.txt.lz4, output = stdout
        ///
        /// ``` bash
        /// cmprss lz4 --compress test.txt --progress=off > test.txt.lz4
        /// cmprss lz4 --extract test.txt.lz4 --progress=off > test_extracted.txt
        /// ```
        #[test]
        fn stdout() -> Result<(), Box<dyn std::error::Error>> {
            let file = roundtrip_input()?;
            let cwd = TempDir::new()?;
            let archive = cwd.child("test.txt.lz4");
            let extracted_file = cwd.child("test_extracted.txt");

            command("lz4", &cwd)?
                .arg("--compress")
                .arg(file.path())
                .arg("--progress=off")
                .stdout(Stdio::from(File::create(archive.path())?))
                .assert()
                .success();
            archive.assert(predicate::path::exists());

            command("lz4", &cwd)?
                .arg("--extract")
                .arg(archive.path())
                .arg("--progress=off")
                .stdout(Stdio::from(File::create(extracted_file.path())?))
                .assert()
                .success();
            extracted_file.assert(predicate::path::exists());

            extracted_file.assert(PAYLOAD);
            Ok(())
        }
    }
}

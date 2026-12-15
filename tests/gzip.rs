#![cfg(all(feature = "gzip", feature = "cli"))]

use assert_cmd::prelude::*;
use assert_fs::{TempDir, prelude::*};
use predicates::prelude::*;
use std::{fs::File, process::Stdio};

#[path = "support/stream_cli.rs"]
mod stream_cli;
use stream_cli::{PAYLOAD, command, roundtrip_input};

mod gzip {
    use super::*;

    #[test]
    fn rejects_invalid_chunk_size() -> Result<(), Box<dyn std::error::Error>> {
        let input = roundtrip_input()?;
        let cwd = TempDir::new()?;
        let archive = cwd.child("test.txt.gz");

        command("gzip", &cwd)?
            .args(["--chunk-size", "k", "--ignore-pipes"])
            .arg(input.path())
            .arg(archive.path())
            .assert()
            .code(2)
            .stderr(predicate::str::contains(
                "invalid value 'k' for '--chunk-size",
            ))
            .stdout(predicate::str::is_empty());
        archive.assert(predicate::path::missing());
        Ok(())
    }

    mod roundtrip {
        use super::*;

        /// Gzip roundtrip using stdin
        /// Compressing: input = stdin, output = test.txt.gz
        /// Extracting:  input = test.txt.gz, output = test.txt
        ///
        /// ``` bash
        /// cat test.txt | cmprss gzip test.txt.gz
        /// cmprss gzip --ignore-pipes --extract test.txt.gz
        /// ```
        #[test]
        fn stdin() -> Result<(), Box<dyn std::error::Error>> {
            let file = roundtrip_input()?;
            let cwd = TempDir::new()?;
            let archive = cwd.child("test.txt.gz");
            archive.assert(predicate::path::missing());

            command("gzip", &cwd)?
                .arg("test.txt.gz")
                .stdin(Stdio::from(File::open(file.path())?))
                .assert()
                .success();
            archive.assert(predicate::path::is_file());

            command("gzip", &cwd)?
                .arg("--ignore-pipes")
                .arg("--extract")
                .arg(archive.path())
                .assert()
                .success();

            cwd.child("test.txt").assert(PAYLOAD);
            Ok(())
        }

        /// Gzip roundtrip using filename inference
        /// Compressing: input = stdin, output = default filename (archive.gz)
        /// Extracting:  input = archive.gz, output = default filename (archive)
        ///
        /// ``` bash
        /// cat test.txt | cmprss gzip
        /// cmprss gzip --ignore-pipes --extract archive.gz
        /// ```
        #[test]
        fn inferred_output_filenames() -> Result<(), Box<dyn std::error::Error>> {
            let file = roundtrip_input()?;
            let cwd = TempDir::new()?;
            let archive = cwd.child("archive.gz"); // default filename
            archive.assert(predicate::path::missing());

            command("gzip", &cwd)?
                .arg("--ignore-stdout")
                .stdin(Stdio::from(File::open(file.path())?))
                .assert()
                .success();
            archive.assert(predicate::path::is_file());

            command("gzip", &cwd)?
                .arg("--ignore-pipes")
                .arg("--extract")
                .arg(archive.path())
                .assert()
                .success();

            cwd.child("archive").assert(PAYLOAD);
            Ok(())
        }
    }
}

#![cfg(all(feature = "brotli", feature = "cli"))]

use assert_cmd::prelude::*;
use assert_fs::{TempDir, prelude::*};
use predicates::prelude::*;
use std::{fs::File, process::Stdio};

#[path = "support/stream_cli.rs"]
mod stream_cli;
use stream_cli::{PAYLOAD, command, roundtrip_input};

mod brotli {
    use super::*;

    mod roundtrip {
        use super::*;

        /// Brotli roundtrip using explicit filenames
        /// Compressing: input = test.txt, output = test.txt.br
        /// Extracting:  input = test.txt.br, output = test.txt
        ///
        /// ``` bash
        /// cmprss brotli test.txt test.txt.br
        /// cmprss brotli --extract --ignore-pipes test.txt.br
        /// ```
        #[test]
        fn explicit() -> Result<(), Box<dyn std::error::Error>> {
            let file = roundtrip_input()?;
            let cwd = TempDir::new()?;
            let archive = cwd.child("test.txt.br");
            archive.assert(predicate::path::missing());

            command("brotli", &cwd)?
                .arg(file.path())
                .arg(archive.path())
                .assert()
                .success();
            archive.assert(predicate::path::is_file());

            command("brotli", &cwd)?
                .arg("--ignore-pipes")
                .arg("--extract")
                .arg(archive.path())
                .assert()
                .success();

            cwd.child("test.txt").assert(PAYLOAD);
            Ok(())
        }

        /// Brotli roundtrip using the `br` alias
        /// Compressing: input = test.txt, output = test.txt.br
        /// Extracting:  input = test.txt.br, output = out.txt
        ///
        /// ``` bash
        /// cmprss br test.txt test.txt.br
        /// cmprss br --extract test.txt.br out.txt
        /// ```
        #[test]
        fn alias() -> Result<(), Box<dyn std::error::Error>> {
            let file = roundtrip_input()?;
            let cwd = TempDir::new()?;
            let archive = cwd.child("test.txt.br");

            command("br", &cwd)?
                .arg(file.path())
                .arg(archive.path())
                .assert()
                .success();
            archive.assert(predicate::path::is_file());

            let output = cwd.child("out.txt");
            command("br", &cwd)?
                .arg("--extract")
                .arg(archive.path())
                .arg(output.path())
                .assert()
                .success();

            output.assert(PAYLOAD);
            Ok(())
        }

        /// Brotli roundtrip using stdin
        /// Compressing: input = stdin, output = test.txt.br
        /// Extracting:  input = stdin(test.txt.br), output = out.txt
        ///
        /// ``` bash
        /// cat test.txt | cmprss brotli test.txt.br
        /// cat test.txt.br | cmprss brotli --extract out.txt
        /// ```
        #[test]
        fn stdin() -> Result<(), Box<dyn std::error::Error>> {
            let file = roundtrip_input()?;
            let cwd = TempDir::new()?;
            let archive = cwd.child("test.txt.br");
            archive.assert(predicate::path::missing());

            command("brotli", &cwd)?
                .arg("test.txt.br")
                .stdin(Stdio::from(File::open(file.path())?))
                .assert()
                .success();
            archive.assert(predicate::path::is_file());

            command("brotli", &cwd)?
                .stdin(Stdio::from(File::open(archive.path())?))
                .arg("--extract")
                .arg("out.txt")
                .assert()
                .success();

            cwd.child("out.txt").assert(PAYLOAD);
            Ok(())
        }

        /// Brotli roundtrip using stdout
        /// Compressing: input = test.txt, output = stdout
        /// Extracting:  input = test.txt.br, output = stdout
        ///
        /// ``` bash
        /// cmprss brotli test.txt > test.txt.br
        /// cmprss brotli --extract test.txt.br > out.txt
        /// ```
        #[test]
        fn stdout() -> Result<(), Box<dyn std::error::Error>> {
            let file = roundtrip_input()?;
            let cwd = TempDir::new()?;
            let archive = cwd.child("test.txt.br");
            archive.assert(predicate::path::missing());

            command("brotli", &cwd)?
                .arg(file.path())
                .stdout(Stdio::from(File::create(archive.path())?))
                .assert()
                .success();
            archive.assert(predicate::path::is_file());

            let output = cwd.child("out.txt");
            output.assert(predicate::path::missing());

            command("brotli", &cwd)?
                .arg("--extract")
                .arg(archive.path())
                .stdout(Stdio::from(File::create(output.path())?))
                .assert()
                .success();
            output.assert(predicate::path::is_file());

            output.assert(PAYLOAD);
            Ok(())
        }

        /// Brotli roundtrip with compression level
        /// Compressing: input = test.txt, output = test.txt.br, level = 11
        /// Extracting:  input = test.txt.br, output = test.txt
        ///
        /// ``` bash
        /// cmprss brotli --level 11 test.txt test.txt.br
        /// cmprss brotli --extract test.txt.br test.txt
        /// ```
        #[test]
        fn with_level() -> Result<(), Box<dyn std::error::Error>> {
            let file = roundtrip_input()?;
            let cwd = TempDir::new()?;
            let archive = cwd.child("test.txt.br");
            archive.assert(predicate::path::missing());

            command("brotli", &cwd)?
                .arg("--level")
                .arg("11")
                .arg(file.path())
                .arg(archive.path())
                .assert()
                .success();
            archive.assert(predicate::path::is_file());

            let output = cwd.child("test.txt");

            command("brotli", &cwd)?
                .arg("--extract")
                .arg(archive.path())
                .arg(output.path())
                .assert()
                .success();

            output.assert(PAYLOAD);
            Ok(())
        }
    }
}

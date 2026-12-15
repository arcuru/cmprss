#![cfg(all(feature = "lzma", feature = "cli"))]

use assert_cmd::prelude::*;
use assert_fs::{TempDir, prelude::*};
use predicates::prelude::*;
use std::{fs::File, process::Stdio};

#[path = "support/stream_cli.rs"]
mod stream_cli;
use stream_cli::{PAYLOAD, command, roundtrip_input};

mod lzma {
    use super::*;

    mod roundtrip {
        use super::*;

        /// Lzma roundtrip using explicit filenames
        /// Compressing: input = test.txt, output = test.txt.lzma
        /// Extracting:  input = test.txt.lzma, output = test.txt
        ///
        /// ``` bash
        /// cmprss lzma test.txt test.txt.lzma
        /// cmprss lzma --extract --ignore-pipes test.txt.lzma
        /// ```
        #[test]
        fn explicit() -> Result<(), Box<dyn std::error::Error>> {
            let file = roundtrip_input()?;
            let cwd = TempDir::new()?;
            let archive = cwd.child("test.txt.lzma");
            archive.assert(predicate::path::missing());

            command("lzma", &cwd)?
                .arg(file.path())
                .arg(archive.path())
                .assert()
                .success();
            archive.assert(predicate::path::is_file());

            command("lzma", &cwd)?
                .arg("--ignore-pipes")
                .arg("--extract")
                .arg(archive.path())
                .assert()
                .success();

            cwd.child("test.txt").assert(PAYLOAD);
            Ok(())
        }

        /// Lzma roundtrip using stdin
        /// Compressing: input = stdin, output = test.txt.lzma
        /// Extracting:  input = stdin(test.txt.lzma), output = out.txt
        ///
        /// ``` bash
        /// cat test.txt | cmprss lzma test.txt.lzma
        /// cat test.txt.lzma | cmprss lzma --extract out.txt
        /// ```
        #[test]
        fn stdin() -> Result<(), Box<dyn std::error::Error>> {
            let file = roundtrip_input()?;
            let cwd = TempDir::new()?;
            let archive = cwd.child("test.txt.lzma");
            archive.assert(predicate::path::missing());

            command("lzma", &cwd)?
                .arg("test.txt.lzma")
                .stdin(Stdio::from(File::open(file.path())?))
                .assert()
                .success();
            archive.assert(predicate::path::is_file());

            command("lzma", &cwd)?
                .stdin(Stdio::from(File::open(archive.path())?))
                .arg("--extract")
                .arg("out.txt")
                .assert()
                .success();

            cwd.child("out.txt").assert(PAYLOAD);
            Ok(())
        }

        /// Lzma roundtrip using stdout
        /// Compressing: input = test.txt, output = stdout
        /// Extracting:  input = test.txt.lzma, output = stdout
        ///
        /// ``` bash
        /// cmprss lzma test.txt > test.txt.lzma
        /// cmprss lzma --extract test.txt.lzma > out.txt
        /// ```
        #[test]
        fn stdout() -> Result<(), Box<dyn std::error::Error>> {
            let file = roundtrip_input()?;
            let cwd = TempDir::new()?;
            let archive = cwd.child("test.txt.lzma");
            archive.assert(predicate::path::missing());

            command("lzma", &cwd)?
                .arg(file.path())
                .stdout(Stdio::from(File::create(archive.path())?))
                .assert()
                .success();
            archive.assert(predicate::path::is_file());

            let output = cwd.child("out.txt");
            output.assert(predicate::path::missing());

            command("lzma", &cwd)?
                .arg("--extract")
                .arg(archive.path())
                .stdout(Stdio::from(File::create(output.path())?))
                .assert()
                .success();
            output.assert(predicate::path::is_file());

            output.assert(PAYLOAD);
            Ok(())
        }

        /// Lzma roundtrip with compression level
        /// Compressing: input = test.txt, output = test.txt.lzma, level = 9
        /// Extracting:  input = test.txt.lzma, output = test.txt
        ///
        /// ``` bash
        /// cmprss lzma --level 9 test.txt test.txt.lzma
        /// cmprss lzma --extract test.txt.lzma test.txt
        /// ```
        #[test]
        fn with_level() -> Result<(), Box<dyn std::error::Error>> {
            let file = roundtrip_input()?;
            let cwd = TempDir::new()?;
            let archive = cwd.child("test.txt.lzma");
            archive.assert(predicate::path::missing());

            command("lzma", &cwd)?
                .arg("--level")
                .arg("9")
                .arg(file.path())
                .arg(archive.path())
                .assert()
                .success();
            archive.assert(predicate::path::is_file());

            let output = cwd.child("test.txt");

            command("lzma", &cwd)?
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

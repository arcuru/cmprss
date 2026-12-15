#![cfg(all(feature = "snappy", feature = "cli"))]

use assert_cmd::prelude::*;
use assert_fs::{TempDir, prelude::*};
use predicates::prelude::*;
use std::{fs::File, process::Stdio};

#[path = "support/stream_cli.rs"]
mod stream_cli;
use stream_cli::{PAYLOAD, command, roundtrip_input};

mod snappy {
    use super::*;

    mod roundtrip {
        use super::*;

        /// Snappy roundtrip using explicit filenames
        /// Compressing: input = test.txt, output = test.txt.sz
        /// Extracting:  input = test.txt.sz, output = test.txt
        ///
        /// ``` bash
        /// cmprss snappy test.txt test.txt.sz
        /// cmprss snappy --extract --ignore-pipes test.txt.sz
        /// ```
        #[test]
        fn explicit() -> Result<(), Box<dyn std::error::Error>> {
            let file = roundtrip_input()?;
            let cwd = TempDir::new()?;
            let archive = cwd.child("test.txt.sz");
            archive.assert(predicate::path::missing());

            command("snappy", &cwd)?
                .arg(file.path())
                .arg(archive.path())
                .assert()
                .success();
            archive.assert(predicate::path::is_file());

            command("snappy", &cwd)?
                .arg("--ignore-pipes")
                .arg("--extract")
                .arg(archive.path())
                .assert()
                .success();

            cwd.child("test.txt").assert(PAYLOAD);
            Ok(())
        }

        /// Snappy roundtrip via the `sz` alias
        /// Compressing: input = test.txt, output = test.txt.sz
        /// Extracting:  input = test.txt.sz, output = out.txt
        ///
        /// ``` bash
        /// cmprss sz test.txt test.txt.sz
        /// cmprss sz --extract test.txt.sz out.txt
        /// ```
        #[test]
        fn alias() -> Result<(), Box<dyn std::error::Error>> {
            let file = roundtrip_input()?;
            let cwd = TempDir::new()?;
            let archive = cwd.child("test.txt.sz");

            command("sz", &cwd)?
                .arg(file.path())
                .arg(archive.path())
                .assert()
                .success();
            archive.assert(predicate::path::is_file());

            let output = cwd.child("out.txt");
            command("sz", &cwd)?
                .arg("--extract")
                .arg(archive.path())
                .arg(output.path())
                .assert()
                .success();

            output.assert(PAYLOAD);
            Ok(())
        }

        /// Snappy roundtrip using stdin
        /// Compressing: input = stdin, output = test.txt.sz
        /// Extracting:  input = stdin(test.txt.sz), output = out.txt
        ///
        /// ``` bash
        /// cat test.txt | cmprss snappy test.txt.sz
        /// cat test.txt.sz | cmprss snappy --extract out.txt
        /// ```
        #[test]
        fn stdin() -> Result<(), Box<dyn std::error::Error>> {
            let file = roundtrip_input()?;
            let cwd = TempDir::new()?;
            let archive = cwd.child("test.txt.sz");
            archive.assert(predicate::path::missing());

            command("snappy", &cwd)?
                .arg("test.txt.sz")
                .stdin(Stdio::from(File::open(file.path())?))
                .assert()
                .success();
            archive.assert(predicate::path::is_file());

            command("snappy", &cwd)?
                .stdin(Stdio::from(File::open(archive.path())?))
                .arg("--extract")
                .arg("out.txt")
                .assert()
                .success();

            cwd.child("out.txt").assert(PAYLOAD);
            Ok(())
        }

        /// Snappy roundtrip using stdout
        /// Compressing: input = test.txt, output = stdout
        /// Extracting:  input = test.txt.sz, output = stdout
        ///
        /// ``` bash
        /// cmprss snappy test.txt > test.txt.sz
        /// cmprss snappy --extract test.txt.sz > out.txt
        /// ```
        #[test]
        fn stdout() -> Result<(), Box<dyn std::error::Error>> {
            let file = roundtrip_input()?;
            let cwd = TempDir::new()?;
            let archive = cwd.child("test.txt.sz");
            archive.assert(predicate::path::missing());

            command("snappy", &cwd)?
                .arg(file.path())
                .stdout(Stdio::from(File::create(archive.path())?))
                .assert()
                .success();
            archive.assert(predicate::path::is_file());

            let output = cwd.child("out.txt");
            output.assert(predicate::path::missing());

            command("snappy", &cwd)?
                .arg("--extract")
                .arg(archive.path())
                .stdout(Stdio::from(File::create(output.path())?))
                .assert()
                .success();
            output.assert(predicate::path::is_file());

            output.assert(PAYLOAD);
            Ok(())
        }
    }
}

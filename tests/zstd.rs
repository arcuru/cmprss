#![cfg(all(feature = "zstd", feature = "cli"))]

use assert_cmd::prelude::*;
use assert_fs::{TempDir, prelude::*};
use predicates::prelude::*;
use std::{fs::File, process::Stdio};

#[path = "support/stream_cli.rs"]
mod stream_cli;
use stream_cli::{PAYLOAD, command, roundtrip_input};

mod zstd {
    use super::*;

    mod roundtrip {
        use super::*;

        /// Zstd roundtrip using explicit filenames
        /// Compressing: input = test.txt, output = test.txt.zst
        /// Extracting:  input = test.txt.zst, output = test.txt
        ///
        /// ``` bash
        /// cmprss zstd test.txt test.txt.zst
        /// cmprss zstd --extract --ignore-pipes test.txt.zst
        /// ```
        #[test]
        fn explicit() -> Result<(), Box<dyn std::error::Error>> {
            let file = roundtrip_input()?;
            let cwd = TempDir::new()?;
            let archive = cwd.child("test.txt.zst");
            archive.assert(predicate::path::missing());

            command("zstd", &cwd)?
                .arg(file.path())
                .arg(archive.path())
                .assert()
                .success();
            archive.assert(predicate::path::is_file());

            command("zstd", &cwd)?
                .arg("--ignore-pipes")
                .arg("--extract")
                .arg(archive.path())
                .assert()
                .success();

            cwd.child("test.txt").assert(PAYLOAD);
            Ok(())
        }

        /// Zstd roundtrip using stdin
        /// Compressing: input = stdin, output = test.txt.zst
        /// Extracting:  input = stdin(test.txt.zst), output = test.txt
        ///
        /// ``` bash
        /// cat test.txt | cmprss zstd test.txt.zst
        /// cat test.txt.zst | cmprss zstd --extract out.txt
        /// ```
        #[test]
        fn stdin() -> Result<(), Box<dyn std::error::Error>> {
            let file = roundtrip_input()?;
            let cwd = TempDir::new()?;
            let archive = cwd.child("test.txt.zst");
            archive.assert(predicate::path::missing());

            command("zstd", &cwd)?
                .arg("test.txt.zst")
                .stdin(Stdio::from(File::open(file.path())?))
                .assert()
                .success();
            archive.assert(predicate::path::is_file());

            command("zstd", &cwd)?
                .stdin(Stdio::from(File::open(archive.path())?))
                .arg("--extract")
                .arg("out.txt")
                .assert()
                .success();

            cwd.child("out.txt").assert(PAYLOAD);
            Ok(())
        }

        /// Zstd roundtrip using stdout
        /// Compressing: input = test.txt, output = stdout
        /// Extracting:  input = test.txt.zst, output = stdout
        ///
        /// ``` bash
        /// cmprss zstd test.txt > test.txt.zst
        /// cmprss zstd --extract test.txt.zst > out.txt
        /// ```
        #[test]
        fn stdout() -> Result<(), Box<dyn std::error::Error>> {
            let file = roundtrip_input()?;
            let cwd = TempDir::new()?;
            let archive = cwd.child("test.txt.zst");
            archive.assert(predicate::path::missing());

            command("zstd", &cwd)?
                .arg(file.path())
                .stdout(Stdio::from(File::create(archive.path())?))
                .assert()
                .success();
            archive.assert(predicate::path::is_file());

            let output = cwd.child("out.txt");
            output.assert(predicate::path::missing());

            command("zstd", &cwd)?
                .arg("--extract")
                .arg(archive.path())
                .stdout(Stdio::from(File::create(output.path())?))
                .assert()
                .success();
            output.assert(predicate::path::is_file());

            output.assert(PAYLOAD);
            Ok(())
        }

        /// Zstd roundtrip with compression level
        /// Compressing: input = test.txt, output = test.txt.zst, level = 9
        /// Extracting:  input = test.txt.zst, output = test.txt
        ///
        /// ``` bash
        /// cmprss zstd --level 9 test.txt test.txt.zst
        /// cmprss zstd --extract test.txt.zst test.txt
        /// ```
        #[test]
        fn with_level() -> Result<(), Box<dyn std::error::Error>> {
            let file = roundtrip_input()?;
            let cwd = TempDir::new()?;
            let archive = cwd.child("test.txt.zst");
            archive.assert(predicate::path::missing());

            command("zstd", &cwd)?
                .arg("--level")
                .arg("9")
                .arg(file.path())
                .arg(archive.path())
                .assert()
                .success();
            archive.assert(predicate::path::is_file());

            let output = cwd.child("test.txt");

            command("zstd", &cwd)?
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

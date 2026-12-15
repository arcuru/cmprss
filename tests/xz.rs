#![cfg(all(feature = "xz", feature = "cli"))]

#[path = "support/stream_cli.rs"]
mod stream_cli;

mod xz {
    use super::stream_cli::{PAYLOAD, assert_extract_stdout};
    use std::io::Write;

    #[test]
    fn extract_to_stdout() -> Result<(), Box<dyn std::error::Error>> {
        let mut encoder = xz2::write::XzEncoder::new(Vec::new(), 1);
        encoder.write_all(PAYLOAD)?;
        assert_extract_stdout("xz", "sample.xz", &encoder.finish()?)
    }

    mod roundtrip {
        use crate::stream_cli::{PAYLOAD, command, roundtrip_input};
        use assert_cmd::prelude::*;
        use assert_fs::{TempDir, prelude::*};
        use predicates::prelude::*;
        use std::{fs::File, process::Stdio};

        #[test]
        fn explicit() -> Result<(), Box<dyn std::error::Error>> {
            let input = roundtrip_input()?;
            let cwd = TempDir::new()?;
            let archive = cwd.child("test.txt.xz");
            archive.assert(predicate::path::missing());

            command("xz", &cwd)?
                .arg(input.path())
                .arg(archive.path())
                .assert()
                .success();
            archive.assert(predicate::path::is_file());

            command("xz", &cwd)?
                .args(["--ignore-pipes", "--extract"])
                .arg(archive.path())
                .assert()
                .success();
            cwd.child("test.txt").assert(PAYLOAD);
            Ok(())
        }

        #[test]
        fn stdin() -> Result<(), Box<dyn std::error::Error>> {
            let input = roundtrip_input()?;
            let cwd = TempDir::new()?;
            let archive = cwd.child("test.txt.xz");
            archive.assert(predicate::path::missing());

            command("xz", &cwd)?
                .arg("test.txt.xz")
                .stdin(Stdio::from(File::open(input.path())?))
                .assert()
                .success();
            archive.assert(predicate::path::is_file());

            command("xz", &cwd)?
                .stdin(Stdio::from(File::open(archive.path())?))
                .args(["--extract", "out.txt"])
                .assert()
                .success();
            cwd.child("out.txt").assert(PAYLOAD);
            Ok(())
        }

        // The legacy stdout case redirects compression, then extracts to a positional file.
        #[test]
        fn stdout() -> Result<(), Box<dyn std::error::Error>> {
            let input = roundtrip_input()?;
            let cwd = TempDir::new()?;
            let archive = cwd.child("test.txt.xz");
            archive.assert(predicate::path::missing());

            command("xz", &cwd)?
                .arg(input.path())
                .stdout(Stdio::from(File::create(archive.path())?))
                .assert()
                .success();
            archive.assert(predicate::path::is_file());

            command("xz", &cwd)?
                .args(["--ignore-stdin", "--extract"])
                .arg(archive.path())
                .arg("out.txt")
                .assert()
                .success();
            cwd.child("out.txt").assert(PAYLOAD);
            Ok(())
        }
    }
}

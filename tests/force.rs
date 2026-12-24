#![cfg(all(feature = "gzip", feature = "cli"))]

use assert_cmd::prelude::*;
use assert_fs::prelude::*;
use predicates::prelude::*;
use std::process::Command;

mod common;
use common::*;

mod force {
    use super::*;

    /// Without --force, cmprss must refuse to overwrite an existing -o target.
    ///
    /// ``` bash
    /// echo 'sentinel' > output.gz
    /// cmprss gzip -o output.gz input.txt   # fails, output.gz untouched
    /// ```
    #[test]
    fn refuses_overwrite_without_force() -> Result<(), Box<dyn std::error::Error>> {
        let working_dir = create_working_dir()?;
        let input = working_dir.child("input.txt");
        input.write_str("the real payload")?;

        let output = working_dir.child("output.gz");
        output.write_str("sentinel — must not be clobbered")?;

        let mut cmd = Command::cargo_bin("cmprss")?;
        cmd.current_dir(&working_dir)
            .args(["gzip", "-o", "output.gz", "input.txt"]);
        cmd.assert()
            .failure()
            .stderr(predicate::str::contains("already exists"));

        // The existing file must be byte-for-byte unchanged.
        output.assert("sentinel — must not be clobbered");
        Ok(())
    }

    #[test]
    fn force_overwrites_inferred_compression_output() -> Result<(), Box<dyn std::error::Error>> {
        let working_dir = create_working_dir()?;
        let input = working_dir.child("input.txt");
        let archive = working_dir.child("input.txt.gz");
        input.write_str("the real payload")?;
        archive.write_str("sentinel archive")?;

        Command::cargo_bin("cmprss")?
            .current_dir(&working_dir)
            .args(["gzip", "--ignore-pipes", "input.txt"])
            .assert()
            .failure()
            .stderr(predicate::str::contains("already exists"));
        archive.assert("sentinel archive");

        for ignore_flags in [
            &["--ignore-pipes"][..],
            &["--ignore-stdin", "--ignore-stdout"],
        ] {
            archive.write_str("sentinel archive")?;
            assert_cmd::cargo::cargo_bin_cmd!("cmprss")
                .current_dir(&working_dir)
                .args(["gzip", "--force", "input.txt"])
                .args(ignore_flags)
                .write_stdin("not the disk payload")
                .assert()
                .success()
                .stdout("");
            input.assert("the real payload");
            Command::cargo_bin("cmprss")?
                .current_dir(&working_dir)
                .args(["gzip", "--extract", "-i", "input.txt.gz"])
                .assert()
                .success()
                .stdout("the real payload");
        }
        Ok(())
    }

    #[test]
    fn force_overwrites_inferred_extraction_output() -> Result<(), Box<dyn std::error::Error>> {
        let working_dir = create_working_dir()?;
        let input = working_dir.child("input.txt");
        input.write_str("the real payload")?;

        Command::cargo_bin("cmprss")?
            .current_dir(&working_dir)
            .args(["gzip", "--ignore-pipes", "input.txt"])
            .assert()
            .success();
        let archive = working_dir.child("input.txt.gz");
        let before = std::fs::read(archive.path())?;
        input.write_str("sentinel input")?;

        let mut extract = Command::cargo_bin("cmprss")?;
        extract
            .current_dir(&working_dir)
            .args(["--ignore-pipes", "-i", "input.txt.gz"]);
        extract
            .assert()
            .failure()
            .stderr(predicate::str::contains("already exists"));
        input.assert("sentinel input");
        assert_eq!(
            std::fs::read(archive.path())?,
            before,
            "rejected extraction changed archive"
        );

        std::fs::remove_file(&input)?;
        extract.assert().success();
        input.assert("the real payload");

        input.write_str("sentinel input")?;
        extract.arg("--force").assert().success();
        input.assert("the real payload");

        input.write_str("sentinel input")?;
        Command::cargo_bin("cmprss")?
            .current_dir(&working_dir)
            .args(["--ignore-pipes", "--force", "input.txt.gz"])
            .assert()
            .success();
        input.assert("the real payload");
        assert_eq!(std::fs::read(archive.path())?, before);
        Ok(())
    }

    #[test]
    #[cfg(feature = "xz")]
    fn refuses_overwrite_of_inferred_compound_output() -> Result<(), Box<dyn std::error::Error>> {
        let working_dir = create_working_dir()?;
        let output = working_dir.child("payload.txt");
        output.write_str("the real payload")?;

        Command::cargo_bin("cmprss")?
            .current_dir(&working_dir)
            .args(["payload.txt", "payload.txt.gz.xz"])
            .assert()
            .success();
        output.write_str("sentinel compound output")?;

        Command::cargo_bin("cmprss")?
            .current_dir(&working_dir)
            .args(["--ignore-pipes", "payload.txt.gz.xz"])
            .assert()
            .failure()
            .stderr(predicate::str::contains("already exists"));
        output.assert("sentinel compound output");
        Ok(())
    }

    /// With --force, cmprss overwrites an existing -o target.
    #[test]
    fn overwrites_with_force_explicit_output() -> Result<(), Box<dyn std::error::Error>> {
        let working_dir = create_working_dir()?;
        let input = working_dir.child("input.txt");
        input.write_str("the real payload")?;

        let output = working_dir.child("output.gz");
        output.write_str("sentinel — should be clobbered")?;

        let mut cmd = Command::cargo_bin("cmprss")?;
        cmd.current_dir(&working_dir)
            .args(["gzip", "--force", "-o", "output.gz", "input.txt"]);
        cmd.assert().success();

        // The file now contains real gzip output — confirm by round-tripping.
        let mut extract = Command::cargo_bin("cmprss")?;
        extract
            .current_dir(&working_dir)
            .args(["gzip", "--extract", "output.gz", "output.txt"]);
        extract.assert().success();
        working_dir.child("output.txt").assert("the real payload");
        Ok(())
    }

    /// With --force, a trailing existing file in the positional io_list is
    /// taken as the output and overwritten when preceded by an input.
    #[test]
    fn overwrites_with_force_positional_output() -> Result<(), Box<dyn std::error::Error>> {
        let working_dir = create_working_dir()?;
        let input = working_dir.child("input.txt");
        input.write_str("the real payload")?;

        let output = working_dir.child("input.txt.gz");
        output.write_str("stale archive")?;

        let mut cmd = Command::cargo_bin("cmprss")?;
        cmd.current_dir(&working_dir)
            .args(["gzip", "--force", "input.txt", "input.txt.gz"]);
        cmd.assert().success();

        // Round-trip the new archive to confirm it contains the fresh payload.
        let mut extract = Command::cargo_bin("cmprss")?;
        extract.current_dir(&working_dir).args([
            "gzip",
            "--extract",
            "input.txt.gz",
            "roundtrip.txt",
        ]);
        extract.assert().success();
        working_dir
            .child("roundtrip.txt")
            .assert("the real payload");
        Ok(())
    }

    #[test]
    fn force_keeps_stdin_to_existing_positional_output() -> Result<(), Box<dyn std::error::Error>> {
        let working_dir = create_working_dir()?;
        let archive = working_dir.child("output.gz");
        archive.write_str("stale archive")?;

        assert_cmd::cargo::cargo_bin_cmd!("cmprss")
            .current_dir(&working_dir)
            .args(["gzip", "--force", "output.gz"])
            .write_stdin("the pipe payload")
            .assert()
            .success()
            .stdout("");

        Command::cargo_bin("cmprss")?
            .current_dir(&working_dir)
            .args(["gzip", "--extract", "-i", "output.gz"])
            .assert()
            .success()
            .stdout("the pipe payload");
        Ok(())
    }
}

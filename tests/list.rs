#![cfg(all(
    feature = "cli",
    any(feature = "tar", feature = "zip", feature = "gzip")
))]

use assert_cmd::prelude::*;
use assert_fs::prelude::*;
#[cfg(feature = "gzip")]
use predicates::prelude::*;
use std::process::Command;

mod common;
use common::*;

mod list {
    use super::*;

    /// `cmprss --list archive.tar` prints every entry's path, one per line.
    #[test]
    #[cfg(feature = "tar")]
    fn tar_archive() -> Result<(), Box<dyn std::error::Error>> {
        let working_dir = create_working_dir()?;
        let a = working_dir.child("alpha.txt");
        a.write_str("alpha")?;
        let b = working_dir.child("beta.txt");
        b.write_str("beta")?;

        let mut pack = Command::cargo_bin("cmprss")?;
        pack.current_dir(&working_dir)
            .args(["tar", "alpha.txt", "beta.txt", "out.tar"]);
        pack.assert().success();

        let mut list = Command::cargo_bin("cmprss")?;
        list.current_dir(&working_dir).args(["--list", "out.tar"]);
        let output = list.assert().success();
        assert_listing(&output.get_output().stdout, &["alpha.txt", "beta.txt"])?;
        Ok(())
    }

    /// ZIP listing enumerates paths from disk and accepts valid reader input.
    #[test]
    #[cfg(feature = "zip")]
    fn zip_archive() -> Result<(), Box<dyn std::error::Error>> {
        use cmprss::{CmprssInput, Compressor, Zip, utils::ReadWrapper};
        use std::io::Cursor;

        let working_dir = create_working_dir()?;
        let a = working_dir.child("first.txt");
        a.write_str("first")?;
        let b = working_dir.child("second.txt");
        b.write_str("second")?;

        let mut pack = Command::cargo_bin("cmprss")?;
        pack.current_dir(&working_dir)
            .args(["zip", "first.txt", "second.txt", "out.zip"]);
        pack.assert().success();

        let mut list = Command::cargo_bin("cmprss")?;
        list.current_dir(&working_dir).args(["--list", "out.zip"]);
        let output = list.assert().success();
        assert_listing(&output.get_output().stdout, &["first.txt", "second.txt"])?;

        let reader = |bytes| CmprssInput::Reader(ReadWrapper(Box::new(Cursor::new(bytes))));
        let zip = Zip::default();
        zip.list(reader(std::fs::read(working_dir.child("out.zip").path())?))?;
        assert!(zip.list(reader(Vec::new())).is_err());
        Ok(())
    }

    /// Pipelines whose innermost layer is a container format list through
    /// the in-memory pipe plumbing shared with extract.
    #[test]
    #[cfg(all(feature = "zip", feature = "gzip"))]
    fn zip_gz_archive() -> Result<(), Box<dyn std::error::Error>> {
        let working_dir = create_working_dir()?;
        working_dir.child("first.txt").write_str("first")?;
        working_dir.child("second.txt").write_str("second")?;
        Command::cargo_bin("cmprss")?
            .current_dir(&working_dir)
            .args(["zip", "first.txt", "second.txt", "out.zip"])
            .assert()
            .success();
        Command::cargo_bin("cmprss")?
            .current_dir(&working_dir)
            .args(["gzip", "out.zip", "out.zip.gz"])
            .assert()
            .success();
        // The wrapper hands ZIP a Reader, unlike the on-disk ZIP listing.
        let listing = Command::cargo_bin("cmprss")?
            .current_dir(&working_dir)
            .args(["--list", "out.zip.gz"])
            .assert()
            .success();
        assert_listing(&listing.get_output().stdout, &["first.txt", "second.txt"])?;
        Ok(())
    }

    #[test]
    #[cfg(all(feature = "tar", feature = "gzip"))]
    fn tar_gz_archive() -> Result<(), Box<dyn std::error::Error>> {
        let working_dir = create_working_dir()?;
        let a = working_dir.child("inside.txt");
        a.write_str("inside")?;

        let mut pack = Command::cargo_bin("cmprss")?;
        pack.current_dir(&working_dir)
            .args(["tar", "inside.txt", "out.tar"]);
        pack.assert().success();

        let mut gz = Command::cargo_bin("cmprss")?;
        gz.current_dir(&working_dir)
            .args(["gzip", "out.tar", "out.tar.gz"]);
        gz.assert().success();

        let mut list = Command::cargo_bin("cmprss")?;
        list.current_dir(&working_dir)
            .args(["--list", "out.tar.gz"]);
        let output = list.assert().success();
        assert_listing(&output.get_output().stdout, &["inside.txt"])?;
        Ok(())
    }

    /// Stream codecs (gzip, xz, …) don't carry multiple entries — listing
    /// must fail loudly rather than silently doing nothing.
    #[test]
    #[cfg(feature = "gzip")]
    fn gzip_stream_rejects_list() -> Result<(), Box<dyn std::error::Error>> {
        let working_dir = create_working_dir()?;
        let a = working_dir.child("doc.txt");
        a.write_str("doc")?;

        let mut pack = Command::cargo_bin("cmprss")?;
        pack.current_dir(&working_dir)
            .args(["gzip", "doc.txt", "doc.txt.gz"]);
        pack.assert().success();

        let mut list = Command::cargo_bin("cmprss")?;
        list.current_dir(&working_dir)
            .args(["--list", "doc.txt.gz"]);
        list.assert()
            .failure()
            .stderr(predicate::str::contains("cannot be listed"));
        Ok(())
    }
}

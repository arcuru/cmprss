#![cfg(all(
    feature = "cli",
    any(feature = "tar", feature = "zip", feature = "gzip")
))]

use assert_cmd::prelude::*;
use assert_fs::prelude::*;
use predicates::prelude::*;
#[cfg(feature = "gzip")]
use std::fs;
use std::process::Command;

mod common;
use common::*;

#[cfg(any(feature = "tar", feature = "zip"))]
fn append_adds_entry(
    format: &str,
    explicit_output: bool,
) -> Result<(), Box<dyn std::error::Error>> {
    let original = create_test_file("original.txt", "original contents")?;
    let extra = create_test_file("extra.txt", "appended contents")?;
    let working_dir = create_working_dir()?;
    let archive = working_dir.child(format!("archive.{format}"));

    Command::cargo_bin("cmprss")?
        .arg(format)
        .arg(original.path())
        .arg(archive.path())
        .assert()
        .success();
    archive.assert(predicate::path::is_file());

    let mut append = Command::cargo_bin("cmprss")?;
    append.args([format, "--ignore-pipes", "--append"]);
    if explicit_output {
        append.arg("-o").arg(archive.path()).arg(extra.path());
    } else {
        append.arg(extra.path()).arg(archive.path());
    }
    append.assert().success();

    let listing = Command::cargo_bin("cmprss")?
        .arg("--list")
        .arg(archive.path())
        .assert()
        .success();
    assert_listing(&listing.get_output().stdout, &["original.txt", "extra.txt"])?;

    let extracted = create_working_dir()?;
    Command::cargo_bin("cmprss")?
        .arg(format)
        .arg("--extract")
        .arg(archive.path())
        .arg(extracted.path())
        .assert()
        .success();

    assert_manifest(
        extracted.path(),
        &[],
        &[
            ("original.txt", b"original contents"),
            ("extra.txt", b"appended contents"),
        ],
    )?;
    Ok(())
}

#[test]
#[cfg(feature = "tar")]
fn tar_append_adds_entry() -> Result<(), Box<dyn std::error::Error>> {
    append_adds_entry("tar", false)
}

#[test]
#[cfg(feature = "zip")]
fn zip_append_adds_entry() -> Result<(), Box<dyn std::error::Error>> {
    append_adds_entry("zip", false)
}

#[test]
#[cfg(feature = "tar")]
fn tar_append_with_explicit_output_adds_entry() -> Result<(), Box<dyn std::error::Error>> {
    append_adds_entry("tar", true)
}

#[test]
#[cfg(feature = "zip")]
fn zip_append_with_explicit_output_adds_entry() -> Result<(), Box<dyn std::error::Error>> {
    append_adds_entry("zip", true)
}

/// Appending to a stream codec (e.g. gzip) must fail cleanly — there's no
/// notion of "entries" in a stream format.
#[test]
#[cfg(feature = "gzip")]
fn gzip_append_fails() -> Result<(), Box<dyn std::error::Error>> {
    let working_dir = create_working_dir()?;
    let archive = working_dir.child("data.gz");
    let input = create_test_file("data.txt", "hello")?;

    // Create a valid .gz to append to.
    Command::cargo_bin("cmprss")?
        .arg("gzip")
        .arg(input.path())
        .arg(archive.path())
        .assert()
        .success();

    let before = fs::read(archive.path())?;
    let extra = create_test_file("extra.txt", "more")?;
    Command::cargo_bin("cmprss")?
        .arg("gzip")
        .arg("--append")
        .arg("-o")
        .arg(archive.path())
        .arg(extra.path())
        .assert()
        .failure()
        .stderr(predicate::str::contains("do not support --append"));
    assert_eq!(
        fs::read(archive.path())?,
        before,
        "rejected append changed gzip archive"
    );
    Ok(())
}

/// Appending to a compound pipeline like `tar.gz` must fail — it would
/// require decompressing and recompressing the whole archive.
#[test]
#[cfg(all(feature = "tar", feature = "gzip"))]
fn tar_gz_append_fails() -> Result<(), Box<dyn std::error::Error>> {
    let working_dir = create_working_dir()?;
    let archive = working_dir.child("archive.tar.gz");
    let input = create_test_file("data.txt", "hello")?;

    Command::cargo_bin("cmprss")?
        .arg("tar.gz")
        .arg(input.path())
        .arg(archive.path())
        .assert()
        .success();

    let before = fs::read(archive.path())?;
    let extra = create_test_file("extra.txt", "more")?;
    Command::cargo_bin("cmprss")?
        .arg("tar.gz")
        .arg("--append")
        .arg("-o")
        .arg(archive.path())
        .arg(extra.path())
        .assert()
        .failure()
        .stderr(predicate::str::contains("compound archive"));
    assert_eq!(
        fs::read(archive.path())?,
        before,
        "rejected append changed compound archive"
    );
    Ok(())
}

/// `--append` with a non-existent target must error rather than create a new
/// archive.
#[test]
#[cfg(feature = "tar")]
fn tar_append_missing_target_errors() -> Result<(), Box<dyn std::error::Error>> {
    let working_dir = create_working_dir()?;
    let missing = working_dir.child("missing.tar");
    let extra = create_test_file("extra.txt", "x")?;

    // Non-existent trailing path is normally treated as the output to create;
    // --append should reject it instead.
    Command::cargo_bin("cmprss")?
        .arg("tar")
        .arg("--append")
        .arg(extra.path())
        .arg(missing.path())
        .assert()
        .failure()
        .stderr(predicate::str::contains("target must be an existing file"));
    missing.assert(predicate::path::missing());

    Command::cargo_bin("cmprss")?
        .args(["tar", "--append", "-o"])
        .arg(missing.path())
        .arg(extra.path())
        .assert()
        .failure()
        .stderr(predicate::str::contains("target must be an existing file"));
    missing.assert(predicate::path::missing());
    Ok(())
}

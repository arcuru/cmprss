use assert_cmd::prelude::*;
use assert_fs::{NamedTempFile, TempDir, fixture::FixtureError, prelude::*};
use std::{
    fs, io,
    process::{Command, Stdio},
};

pub const PAYLOAD: &[u8] = b"cmprss\0\xff\x80\nend\0\xfe";

pub fn roundtrip_input() -> Result<NamedTempFile, FixtureError> {
    let file = NamedTempFile::new("test.txt")?;
    file.write_binary(PAYLOAD)?;
    Ok(file)
}

pub fn command(codec: &str, cwd: &TempDir) -> Result<Command, assert_cmd::cargo::CargoError> {
    let mut cmd = Command::cargo_bin("cmprss")?;
    cmd.current_dir(cwd)
        .arg(codec)
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());
    Ok(cmd)
}

// Only the xz and bzip2 targets use the independent-archive stdout check.
#[allow(dead_code)]
pub fn assert_extract_stdout(
    codec: &str,
    archive_name: &str,
    encoded: &[u8],
) -> Result<(), Box<dyn std::error::Error>> {
    let cwd = TempDir::new()?;
    let archive = cwd.child(archive_name);
    archive.write_binary(encoded)?;

    command(codec, &cwd)?
        .args(["--ignore-stdin", "--extract", archive_name])
        .assert()
        .code(0)
        .stdout(PAYLOAD)
        .stderr("");

    let entries = fs::read_dir(cwd.path())?
        .map(|entry| entry.map(|entry| entry.file_name()))
        .collect::<io::Result<Vec<_>>>()?;
    assert_eq!(entries, [archive_name], "extraction changed cwd entries");
    assert_eq!(fs::read(archive.path())?, encoded, "archive changed");
    Ok(())
}

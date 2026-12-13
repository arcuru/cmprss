#![cfg(any(feature = "zip", feature = "sevenz"))]

use cmprss::{CmprssInput, CmprssOutput, Compressor, ReadWrapper, Result};
use std::fs;
use std::io::{self, Cursor, Read};

const CONTENT: &[u8] = b"archive payload\0\xff\x80\r\n";

#[cfg(all(feature = "cli", feature = "gzip"))]
fn wrapped_roundtrip(ext: &str) -> Result {
    let dir = tempfile::tempdir()?;
    fs::write(dir.path().join("payload.bin"), CONTENT)?;
    let archive = format!("archive.{ext}.gz");

    assert_cmd::cargo::cargo_bin_cmd!("cmprss")
        .current_dir(dir.path())
        .args(["--compress", "payload.bin", &archive])
        .assert()
        .success();
    assert_cmd::cargo::cargo_bin_cmd!("cmprss")
        .current_dir(dir.path())
        .args(["--extract", &archive, "extracted"])
        .assert()
        .success();

    assert_eq!(fs::read(dir.path().join("extracted/payload.bin"))?, CONTENT);
    Ok(())
}

#[cfg(all(feature = "cli", feature = "gzip", feature = "zip"))]
#[test]
fn wrapped_zip_roundtrip() -> Result {
    wrapped_roundtrip("zip")
}

#[cfg(all(feature = "cli", feature = "gzip", feature = "sevenz"))]
#[test]
fn wrapped_sevenz_roundtrip() -> Result {
    wrapped_roundtrip("7z")
}

#[cfg(feature = "cli")]
fn standalone_roundtrip(ext: &str) -> Result {
    let dir = tempfile::tempdir()?;
    fs::write(dir.path().join("payload.bin"), CONTENT)?;
    let archive = format!("archive.{ext}");

    assert_cmd::cargo::cargo_bin_cmd!("cmprss")
        .current_dir(dir.path())
        .args(["--compress", "payload.bin", &archive])
        .assert()
        .success();
    assert_cmd::cargo::cargo_bin_cmd!("cmprss")
        .current_dir(dir.path())
        .env("TMPDIR", dir.path().join("missing"))
        .args(["--extract", &archive, "from-path"])
        .assert()
        .success();
    assert_cmd::cargo::cargo_bin_cmd!("cmprss")
        .current_dir(dir.path())
        .args([ext, "--extract", "-o", "from-stdin"])
        .write_stdin(fs::read(dir.path().join(archive))?)
        .assert()
        .success();

    for out in ["from-path", "from-stdin"] {
        assert_eq!(fs::read(dir.path().join(out).join("payload.bin"))?, CONTENT);
    }
    Ok(())
}

#[cfg(all(feature = "cli", feature = "zip"))]
#[test]
fn standalone_zip_path_and_stdin() -> Result {
    standalone_roundtrip("zip")
}

#[cfg(all(feature = "cli", feature = "sevenz"))]
#[test]
fn standalone_sevenz_path_and_stdin() -> Result {
    standalone_roundtrip("7z")
}

fn failing_reader_does_not_extract(compressor: &dyn Compressor) -> Result {
    struct FailingReader;
    impl Read for FailingReader {
        fn read(&mut self, _: &mut [u8]) -> io::Result<usize> {
            Err(io::Error::other("injected read error"))
        }
    }

    let dir = tempfile::tempdir()?;
    let payload = dir.path().join("payload.bin");
    let archive = dir.path().join("archive");
    let output = dir.path().join("extracted");
    fs::write(&payload, CONTENT)?;
    compressor.compress(
        CmprssInput::Path(vec![payload]),
        CmprssOutput::Path(archive.clone()),
    )?;

    // The copied bytes form a valid archive, but the final read fails instead of reporting EOF.
    let reader = Cursor::new(fs::read(archive)?).chain(FailingReader);
    let error = compressor
        .extract(
            CmprssInput::Reader(ReadWrapper(Box::new(reader))),
            CmprssOutput::Path(output.clone()),
        )
        .unwrap_err();
    assert_eq!(
        error.downcast_ref::<io::Error>().unwrap().to_string(),
        "injected read error"
    );
    assert!(!output.join("payload.bin").exists());
    Ok(())
}

#[cfg(feature = "zip")]
#[test]
fn zip_propagates_reader_error() -> Result {
    failing_reader_does_not_extract(&cmprss::Zip::default())
}

#[cfg(feature = "sevenz")]
#[test]
fn sevenz_propagates_reader_error() -> Result {
    failing_reader_does_not_extract(&cmprss::SevenZ::default())
}

#![cfg(any(feature = "gzip", feature = "bzip2", feature = "xz"))]

use cmprss::{CmprssInput, CmprssOutput, Compressor, ReadWrapper, Result};
use std::fs;

fn check_members(
    codec: &dyn Compressor,
    check: impl Fn(&dyn Compressor, &str, Vec<u8>, Option<&[u8]>) -> Result,
) -> Result {
    let dir = tempfile::tempdir()?;
    let path = dir.path().join("member");
    let encode = |payload: &'static [u8]| -> Result<Vec<u8>> {
        codec.compress(
            CmprssInput::Reader(ReadWrapper(Box::new(payload))),
            CmprssOutput::Path(path.clone()),
        )?;
        Ok(fs::read(&path)?)
    };
    let first = encode(b"first\n")?;
    let second = encode(b"second\n")?;
    let joined = Some(b"first\nsecond\n".as_slice());

    check(codec, "single member", first.clone(), Some(b"first\n"))?;
    check(codec, "two members", [&first[..], &second].concat(), joined)?;
    check(codec, "junk tail", [&first[..], b"junk"].concat(), None)?;
    check(
        codec,
        "truncated second member",
        [&first[..], &second[..second.len() - 1]].concat(),
        None,
    )?;
    let mut corrupt = second.clone();
    let trailer_byte = corrupt.len() - 4;
    corrupt[trailer_byte] ^= 1;
    check(
        codec,
        "corrupt second member",
        [&first[..], &corrupt].concat(),
        None,
    )?;

    if codec.name() == "xz" {
        check(
            codec,
            "valid padding between and after streams",
            [&first[..], &[0; 4], &second, &[0; 8]].concat(),
            joined,
        )?;
        check(
            codec,
            "invalid padding between streams",
            [&first[..], &[0; 3], &second].concat(),
            None,
        )?;
        check(
            codec,
            "invalid trailing padding",
            [&first[..], &[0; 5]].concat(),
            None,
        )?;
    } else {
        check(
            codec,
            "unexpected zero tail",
            [&first[..], &[0; 4]].concat(),
            None,
        )?;
    }
    Ok(())
}

fn check_library(
    codec: &dyn Compressor,
    case: &str,
    input: Vec<u8>,
    expected: Option<&[u8]>,
) -> Result {
    let dir = tempfile::tempdir()?;
    let output = dir.path().join("decoded");
    let result = codec.extract(
        CmprssInput::Reader(ReadWrapper(Box::new(std::io::Cursor::new(input)))),
        CmprssOutput::Path(output.clone()),
    );
    if let Some(expected) = expected {
        result?;
        assert_eq!(fs::read(output)?, expected, "{case}");
    } else {
        assert!(result.is_err(), "{case}: extraction unexpectedly succeeded");
    }
    Ok(())
}

#[cfg(feature = "cli")]
fn check_cli(
    codec: &dyn Compressor,
    case: &str,
    input: Vec<u8>,
    expected: Option<&[u8]>,
) -> Result {
    let assert = assert_cmd::cargo::cargo_bin_cmd!("cmprss")
        .args([codec.name(), "--extract"])
        .write_stdin(input)
        .assert();
    if let Some(expected) = expected {
        assert_eq!(assert.success().get_output().stdout, expected, "{case}");
    } else {
        assert.failure();
    }
    Ok(())
}

#[cfg(feature = "gzip")]
#[test]
fn gzip_library() -> Result {
    check_members(&cmprss::Gzip::default(), check_library)
}

#[cfg(all(feature = "gzip", feature = "cli"))]
#[test]
fn gzip_cli() -> Result {
    check_members(&cmprss::Gzip::default(), check_cli)
}

#[cfg(feature = "bzip2")]
#[test]
fn bzip2_library() -> Result {
    check_members(&cmprss::Bzip2::default(), check_library)
}

#[cfg(all(feature = "bzip2", feature = "cli"))]
#[test]
fn bzip2_cli() -> Result {
    check_members(&cmprss::Bzip2::default(), check_cli)
}

#[cfg(feature = "xz")]
#[test]
fn xz_library() -> Result {
    check_members(&cmprss::Xz::default(), check_library)
}

#[cfg(all(feature = "xz", feature = "cli"))]
#[test]
fn xz_cli() -> Result {
    check_members(&cmprss::Xz::default(), check_cli)
}

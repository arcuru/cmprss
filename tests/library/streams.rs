use super::io::{binary_payload, compress_bytes, extract_bytes, path_input, reader};
use cmprss::{CmprssOutput, Compressor, Result};
use std::fs;

fn round_trip(codec: &dyn Compressor) -> Result {
    let dir = tempfile::tempdir()?;
    let source = dir.path().join("source.bin");
    let archive = dir.path().join(codec.default_compressed_filename(&source));
    let restored = dir.path().join("restored.bin");
    let payload = binary_payload();
    fs::write(&source, &payload)?;

    codec.compress(path_input(&source), CmprssOutput::Path(archive.clone()))?;
    assert_ne!(fs::read(&archive)?, payload);
    codec.extract(path_input(&archive), CmprssOutput::Path(restored.clone()))?;
    assert_eq!(fs::read(restored)?, payload);

    let encoded = compress_bytes(codec, reader(payload.clone()))?;
    assert_ne!(encoded, payload);
    assert_eq!(extract_bytes(codec, reader(encoded))?, payload);
    Ok(())
}

#[cfg(feature = "gzip")]
#[test]
fn gzip_path_and_stream() -> Result {
    round_trip(&cmprss::Gzip::default())
}

#[cfg(all(feature = "gzip", target_os = "linux"))]
#[test]
fn gzip_extract_reports_final_file_write_failure() -> Result {
    use std::io::{BufWriter, Error, ErrorKind, Write};
    use std::os::unix::fs::{FileTypeExt, MetadataExt};
    use std::path::Path;

    let full = Path::new("/dev/full");
    let metadata = match fs::symlink_metadata(full) {
        // Some Linux environments don't provide this device.
        Err(err) if err.kind() == ErrorKind::NotFound => return Ok(()),
        metadata => metadata?,
    };
    // Linux /dev/full is character device major 1, minor 7.
    assert!(metadata.file_type().is_char_device() && metadata.rdev() == 0x107);

    let payload = b"0123456789abcdefghijklmnopqrstuv";
    // Opening succeeds and the bytes fit in memory; only flushing fails.
    let mut sink = BufWriter::new(fs::OpenOptions::new().write(true).open(full)?);
    sink.write_all(payload)?;
    assert_eq!(sink.flush().unwrap_err().kind(), ErrorKind::StorageFull);

    let codec = cmprss::Gzip::default();
    let encoded = compress_bytes(&codec, reader(payload.to_vec()))?;
    let dir = tempfile::tempdir()?;
    let archive = dir.path().join("source.gz");
    let restored = dir.path().join("restored.bin");
    fs::write(&archive, &encoded)?;

    codec.extract(
        reader(encoded.clone()),
        CmprssOutput::Path(restored.clone()),
    )?;
    assert_eq!(fs::read(restored)?, payload);

    for (source, input) in [("Path", path_input(&archive)), ("Reader", reader(encoded))] {
        let result = codec.extract(input, CmprssOutput::Path(full.to_path_buf()));
        let kind = result
            .as_ref()
            .err()
            .and_then(|err| err.downcast_ref::<Error>())
            .map(Error::kind);
        assert_eq!(
            kind,
            Some(ErrorKind::StorageFull),
            "{source} -> /dev/full: {result:?}"
        );
    }
    Ok(())
}

#[cfg(feature = "xz")]
#[test]
fn xz_path_and_stream() -> Result {
    round_trip(&cmprss::Xz::default())
}

#[cfg(feature = "lzma")]
#[test]
fn lzma_path_and_stream() -> Result {
    round_trip(&cmprss::Lzma::default())
}

#[cfg(feature = "bzip2")]
#[test]
fn bzip2_path_and_stream() -> Result {
    round_trip(&cmprss::Bzip2::default())
}

#[cfg(feature = "zstd")]
#[test]
fn zstd_path_and_stream() -> Result {
    round_trip(&cmprss::Zstd::default())
}

#[cfg(feature = "lz4")]
#[test]
fn lz4_path_and_stream() -> Result {
    round_trip(&cmprss::Lz4::default())
}

#[cfg(feature = "brotli")]
#[test]
fn brotli_path_and_stream() -> Result {
    round_trip(&cmprss::Brotli::default())
}

#[cfg(feature = "snappy")]
#[test]
fn snappy_path_and_stream() -> Result {
    round_trip(&cmprss::Snappy::default())
}

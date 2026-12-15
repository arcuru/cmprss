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

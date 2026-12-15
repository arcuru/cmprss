use super::io::{binary_payload, compress_bytes, extract_bytes, path_input, reader};
use cmprss::{CmprssOutput, Compressor, Result};
use std::{fs, path::Path};

pub(super) fn write_tree(root: &Path) -> Result {
    fs::create_dir_all(root.join("nested/empty"))?;
    fs::write(root.join("nested/data.bin"), binary_payload())?;
    fs::write(root.join("other.bin"), b"\xff\0other")?;
    Ok(())
}

pub(super) fn assert_tree(output: &Path) -> Result {
    let root = output.join("source");
    let nested = root.join("nested");
    let empty = nested.join("empty");
    assert_eq!(fs::read(nested.join("data.bin"))?, binary_payload());
    assert_eq!(fs::read(root.join("other.bin"))?, b"\xff\0other");
    for (dir, count) in [(output, 1), (&root, 2), (&nested, 2), (&empty, 0)] {
        assert_eq!(
            fs::read_dir(dir)?
                .collect::<std::io::Result<Vec<_>>>()?
                .len(),
            count,
            "{dir:?}"
        );
    }
    Ok(())
}

fn archive_io(codec: &dyn Compressor, seekable_error: Option<&str>) -> Result {
    let dir = tempfile::tempdir()?;
    let source = dir.path().join("source");
    write_tree(&source)?;
    let archive = dir.path().join(codec.default_compressed_filename(&source));
    let restored = dir.path().join("restored");
    codec.compress(path_input(&source), CmprssOutput::Path(archive.clone()))?;
    codec.extract(path_input(&archive), CmprssOutput::Path(restored.clone()))?;
    assert_tree(&restored)?;

    let bytes = compress_bytes(codec, path_input(&source))?;
    assert!(!bytes.is_empty());
    codec.list(reader(bytes.clone()))?;
    // A nonzero full block is malformed even for tar, which can list an empty stream.
    assert!(codec.list(reader(vec![0xff; 512])).is_err());
    assert_eq!(extract_bytes(codec, reader(bytes.clone()))?, bytes);

    let restored = dir.path().join("from-reader");
    let result = codec.extract(reader(bytes), CmprssOutput::Path(restored.clone()));
    if let Some(format) = seekable_error {
        let error = result.expect_err("Reader should require seekable input for this archive");
        assert!(error.to_string().contains(format), "{error:#}");
        assert!(
            error.to_string().contains("requires seekable input"),
            "{error:#}"
        );
    } else {
        result?;
        assert_tree(&restored)?;
    }
    Ok(())
}

#[cfg(feature = "tar")]
#[test]
fn tar_path_and_reader_unpack() -> Result {
    archive_io(&cmprss::Tar::default(), None)
}

#[cfg(feature = "zip")]
#[test]
fn zip_path_unpack_reader_needs_seek() -> Result {
    archive_io(&cmprss::Zip::default(), Some("zip extraction"))
}

#[cfg(feature = "sevenz")]
#[test]
fn sevenz_path_unpack_reader_needs_seek() -> Result {
    archive_io(&cmprss::SevenZ::default(), Some("7z extraction"))
}

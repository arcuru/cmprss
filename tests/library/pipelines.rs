use super::io::Capture;
use cmprss::{CmprssInput, CmprssOutput, Compressor, Pipeline, WriteWrapper};
use std::io::{self, Write};

const FLUSH_ERROR: &str = "test sink rejected final flush";

struct FailOnFlush {
    capture: Capture,
    allowed_flushes: usize,
}

impl Write for FailOnFlush {
    fn write(&mut self, bytes: &[u8]) -> io::Result<usize> {
        self.capture.write(bytes)
    }

    fn flush(&mut self) -> io::Result<()> {
        if self.allowed_flushes == 0 {
            return Err(io::Error::other(FLUSH_ERROR));
        }
        self.allowed_flushes -= 1;
        Ok(())
    }
}

fn bytes_before_flush_error(
    pipeline: &Pipeline,
    input: CmprssInput,
    allowed_flushes: usize,
) -> Vec<u8> {
    let capture = Capture::default();
    let sink = FailOnFlush {
        capture: capture.clone(),
        allowed_flushes,
    };
    let error = pipeline
        .compress(input, CmprssOutput::Writer(WriteWrapper(Box::new(sink))))
        .expect_err("pipeline should report the sink's flush failure");
    let io_error = error.downcast_ref::<io::Error>().expect("I/O error");
    assert_eq!(io_error.to_string(), FLUSH_ERROR);
    capture.take()
}

#[test]
fn stream_pipeline_propagates_finish_error() -> cmprss::Result {
    use crate::io::{binary_payload, extract_bytes, reader};
    use cmprss::Gzip;

    let pipeline = Pipeline::from_format_str("gz.gz").expect("gzip enabled");
    let payload = binary_payload();
    // The stream copy flushes once before the encoder chain finishes.
    let bytes = bytes_before_flush_error(&pipeline, reader(payload.clone()), 1);
    let inner = extract_bytes(&Gzip::default(), reader(bytes))?;
    assert_eq!(extract_bytes(&Gzip::default(), reader(inner))?, payload);
    Ok(())
}

#[cfg(feature = "xz")]
#[test]
fn gzip_xz_pipeline_wire_order() -> cmprss::Result {
    use crate::io::{binary_payload, compress_bytes, extract_bytes, reader};
    use cmprss::{ExtractedTarget, Gzip, Xz};
    use std::path::Path;

    let manual = Pipeline::new(vec![Box::new(Gzip::default()), Box::new(Xz::default())])?;
    let parsed = Pipeline::from_format_str("gz.xz").expect("gzip and xz enabled");
    let payload = binary_payload();
    for (encoder, decoder) in [(&manual, &parsed), (&parsed, &manual)] {
        let name = encoder.default_compressed_filename(Path::new("input.bin"));
        assert_eq!(name, "input.bin.gz.xz");
        assert_eq!(encoder.default_extracted_target(), ExtractedTarget::File);
        assert_eq!(
            encoder.default_extracted_filename(Path::new(&name)),
            "input.bin"
        );
        let encoded = compress_bytes(encoder, reader(payload.clone()))?;
        let gzip_bytes = extract_bytes(&Xz::default(), reader(encoded.clone()))?;
        assert_eq!(
            extract_bytes(&Gzip::default(), reader(gzip_bytes))?,
            payload
        );
        assert_eq!(extract_bytes(decoder, reader(encoded))?, payload);
    }
    Ok(())
}

#[cfg(feature = "tar")]
mod tar_gzip {
    use super::{Pipeline, bytes_before_flush_error};
    use crate::archives::{assert_tree, write_tree};
    use crate::io::{compress_bytes, extract_bytes, path_input, reader};
    use cmprss::{CmprssOutput, Compressor, ExtractedTarget, Gzip, Result, Tar};

    #[test]
    fn manual_and_shortcut_pipeline_unpack_reader() -> Result {
        let manual = Pipeline::new(vec![Box::new(Tar::default()), Box::new(Gzip::default())])?;
        let shortcut = Pipeline::from_format_str("tgz").expect("gzip and tar enabled");
        let dir = tempfile::tempdir()?;
        let source = dir.path().join("source");
        write_tree(&source)?;
        for (encoder, decoder, expected) in [
            (&manual, &shortcut, "source.tar.gz"),
            (&shortcut, &manual, "source.tgz"),
        ] {
            let name = encoder.default_compressed_filename(&source);
            assert_eq!(name, expected);
            let archive = dir.path().join(name);
            assert_eq!(
                encoder.default_extracted_target(),
                ExtractedTarget::Directory
            );
            assert_eq!(encoder.default_extracted_filename(&archive), ".");
            let bytes = compress_bytes(encoder, path_input(&source))?;
            let restored = dir.path().join(format!("{expected}-restored"));
            decoder.extract(reader(bytes), CmprssOutput::Path(restored.clone()))?;
            assert_tree(&restored)?;
        }
        Ok(())
    }

    #[test]
    fn non_innermost_container_resolves_but_cannot_run() -> Result {
        let pipeline = Pipeline::from_format_str("gz.tar").expect("gzip and tar enabled");
        let dir = tempfile::tempdir()?;
        let source = dir.path().join("source");
        write_tree(&source)?;
        let input = source.join("other.bin");
        let output = dir.path().join("invalid.tar");
        let error = pipeline
            .compress(path_input(&input), CmprssOutput::Path(output.clone()))
            .expect_err("a container outside the innermost position must be rejected");
        assert!(
            error
                .to_string()
                .contains("non-stream stage (tar) outside the innermost position"),
            "{error:#}"
        );
        assert!(!output.exists());
        Ok(())
    }

    #[test]
    fn container_pipeline_propagates_finish_error() -> Result {
        let pipeline = Pipeline::from_format_str("tgz").expect("gzip and tar enabled");
        let dir = tempfile::tempdir()?;
        let source = dir.path().join("source");
        write_tree(&source)?;
        let bytes = bytes_before_flush_error(&pipeline, path_input(&source), 0);
        let tar_bytes = extract_bytes(&Gzip::default(), reader(bytes))?;
        let restored = dir.path().join("restored");
        Tar::default().extract(reader(tar_bytes), CmprssOutput::Path(restored.clone()))?;
        assert_tree(&restored)
    }
}

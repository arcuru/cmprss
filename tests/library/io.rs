use cmprss::{CmprssInput, CmprssOutput, Compressor, ReadWrapper, Result, WriteWrapper};
use std::io::{self, Cursor, Write};
use std::path::Path;
use std::sync::{Arc, Mutex};

pub(super) fn binary_payload() -> Vec<u8> {
    let mut bytes = b"\0\xffcmprss\x80".repeat(2048);
    bytes.extend_from_slice(b"\xff\x00tail");
    bytes
}

pub(super) fn path_input(path: &Path) -> CmprssInput {
    CmprssInput::Path(vec![path.to_path_buf()])
}

pub(super) fn reader(bytes: Vec<u8>) -> CmprssInput {
    CmprssInput::Reader(ReadWrapper(Box::new(Cursor::new(bytes))))
}

#[derive(Clone, Default)]
pub(super) struct Capture(Arc<Mutex<Vec<u8>>>);

impl Capture {
    fn output(&self) -> CmprssOutput {
        CmprssOutput::Writer(WriteWrapper(Box::new(self.clone())))
    }

    pub(super) fn take(self) -> Vec<u8> {
        std::mem::take(&mut *self.0.lock().unwrap())
    }
}

impl Write for Capture {
    fn write(&mut self, bytes: &[u8]) -> io::Result<usize> {
        self.0.lock().unwrap().write(bytes)
    }

    fn flush(&mut self) -> io::Result<()> {
        Ok(())
    }
}

pub(super) fn compress_bytes(codec: &dyn Compressor, input: CmprssInput) -> Result<Vec<u8>> {
    let capture = Capture::default();
    codec.compress(input, capture.output())?;
    Ok(capture.take())
}

pub(super) fn extract_bytes(codec: &dyn Compressor, input: CmprssInput) -> Result<Vec<u8>> {
    let capture = Capture::default();
    codec.extract(input, capture.output())?;
    Ok(capture.take())
}

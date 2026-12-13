use super::containers::total_input_bytes;
use crate::progress::{OutputTarget, ProgressArgs, ProgressReader, create_progress_bar};
use crate::utils::{
    CmprssInput, CmprssOutput, CompressionLevelValidator, Compressor, DefaultCompressionValidator,
    ExtractedTarget, Result,
};
#[cfg(feature = "cli")]
use crate::utils::{CommonArgs, LevelArgs};
use anyhow::{anyhow, bail};
#[cfg(feature = "cli")]
use clap::Args;
use indicatif::ProgressBar;
use std::fs::{File, OpenOptions};
use std::io::{self, Seek, SeekFrom, Write};
use std::path::Path;
use tempfile::tempfile;
use zip::read::ZipArchive;
use zip::write::FileOptions;
use zip::{CompressionMethod, ZipWriter};

#[cfg(feature = "cli")]
#[derive(Args, Debug)]
pub struct ZipArgs {
    #[clap(flatten)]
    pub common_args: CommonArgs,

    #[clap(flatten)]
    pub level_args: LevelArgs,
}

#[derive(Clone)]
pub struct Zip {
    pub compression_level: i32,
    pub progress_args: ProgressArgs,
}

impl Default for Zip {
    fn default() -> Self {
        Zip {
            compression_level: DefaultCompressionValidator.default_level(),
            progress_args: ProgressArgs::default(),
        }
    }
}

#[cfg(feature = "cli")]
impl Zip {
    pub fn new(args: &ZipArgs) -> Zip {
        Zip {
            compression_level: args.level_args.resolve(&DefaultCompressionValidator),
            progress_args: args.common_args.progress_args,
        }
    }
}

impl Zip {
    fn file_options(&self) -> FileOptions<'static, 'static, ()> {
        FileOptions::<()>::default()
            .compression_method(CompressionMethod::Deflated)
            .compression_level(Some(self.compression_level as i64))
            .large_file(true)
    }

    fn extract_seekable<R: std::io::Read + Seek>(
        &self,
        reader: R,
        size: u64,
        out_dir: &Path,
    ) -> Result {
        let bar = create_progress_bar(Some(size), self.progress_args.progress, OutputTarget::File);
        let reader = ProgressReader::new(reader, bar.clone());
        let mut archive = ZipArchive::new(reader)?;
        archive.extract(out_dir)?;
        if let Some(b) = bar {
            b.finish();
        }
        Ok(())
    }

    fn compress_to_file<W: Write + Seek>(
        &self,
        input: CmprssInput,
        writer: W,
        bar: Option<&ProgressBar>,
    ) -> Result {
        let mut zip_writer = ZipWriter::new(writer);
        self.add_entries(&mut zip_writer, input, bar)?;
        zip_writer.finish()?;
        Ok(())
    }

    /// Add the given input as entries to an existing `ZipWriter`. Shared by
    /// `compress_to_file` and the append path, which respectively initialize
    /// the writer via `ZipWriter::new` and `ZipWriter::new_append`.
    fn add_entries<W: Write + Seek>(
        &self,
        zip_writer: &mut ZipWriter<W>,
        input: CmprssInput,
        bar: Option<&ProgressBar>,
    ) -> Result {
        let options = self.file_options();
        match input {
            CmprssInput::Path(paths) => {
                for path in paths {
                    if path.is_file() {
                        let name = path
                            .file_name()
                            .ok_or_else(|| anyhow!("input path has no file name: {:?}", path))?
                            .to_string_lossy();
                        zip_writer.start_file(name, options)?;
                        let f = File::open(&path)?;
                        let mut reader = ProgressReader::new(f, bar.cloned());
                        io::copy(&mut reader, zip_writer)?;
                    } else if path.is_dir() {
                        // Use the directory as the base and add its contents
                        let base = path.parent().unwrap_or(&path);
                        if add_directory_contents(zip_writer, base, &path, options, bar)?
                            && let Some(name) = path.file_name()
                        {
                            zip_writer
                                .add_directory(format!("{}/", name.to_string_lossy()), options)?;
                        }
                    } else {
                        bail!("zip does not support this file type");
                    }
                }
            }
            CmprssInput::Pipe(mut pipe) => {
                // For pipe input, we'll create a single file named "archive"
                zip_writer.start_file("archive", options)?;
                io::copy(&mut pipe, zip_writer)?;
            }
            CmprssInput::Reader(_) => {
                bail!("zip does not accept an in-memory reader input");
            }
        }
        Ok(())
    }
}

impl Compressor for Zip {
    fn name(&self) -> &str {
        "zip"
    }

    /// Zip extracts to a directory by default
    fn default_extracted_target(&self) -> ExtractedTarget {
        ExtractedTarget::Directory
    }

    fn progress_args(&self) -> Option<&ProgressArgs> {
        Some(&self.progress_args)
    }

    fn compress(&self, input: CmprssInput, output: CmprssOutput) -> Result {
        match output {
            CmprssOutput::Path(ref path) => {
                let total = match &input {
                    CmprssInput::Path(paths) => Some(total_input_bytes(paths)),
                    _ => None,
                };
                let bar =
                    create_progress_bar(total, self.progress_args.progress, OutputTarget::File);
                let file = File::create(path)?;
                self.compress_to_file(input, file, bar.as_ref())?;
                if let Some(b) = bar {
                    b.finish();
                }
                Ok(())
            }
            CmprssOutput::Pipe(mut pipe) => {
                // Create a temporary file to write the zip to
                let mut temp_file = tempfile()?;
                self.compress_to_file(input, &mut temp_file, None)?;

                // Reset the file position to the beginning
                temp_file.seek(SeekFrom::Start(0))?;

                // Copy the temporary file to the pipe
                io::copy(&mut temp_file, &mut pipe)?;
                Ok(())
            }
            CmprssOutput::Writer(mut writer) => {
                let mut temp_file = tempfile()?;
                self.compress_to_file(input, &mut temp_file, None)?;
                temp_file.seek(SeekFrom::Start(0))?;
                io::copy(&mut temp_file, &mut writer)?;
                Ok(())
            }
        }
    }

    fn extract(&self, input: CmprssInput, output: CmprssOutput) -> Result {
        match output {
            CmprssOutput::Path(ref out_dir) => {
                // Create the output directory if it doesn't exist
                if !out_dir.exists() {
                    std::fs::create_dir_all(out_dir)?;
                } else if !out_dir.is_dir() {
                    bail!("zip extraction output must be a directory");
                }

                match input {
                    CmprssInput::Path(paths) => {
                        if paths.len() != 1 {
                            bail!("zip extraction expects exactly one archive file");
                        }
                        let file = File::open(&paths[0])?;
                        let size = file.metadata()?.len();
                        self.extract_seekable(file, size, out_dir)
                    }
                    CmprssInput::Pipe(mut pipe) => {
                        // Create a temporary file to store the zip content
                        let mut temp_file = tempfile()?;

                        // Copy from pipe to temporary file
                        io::copy(&mut pipe, &mut temp_file)?;

                        // Reset the file position to the beginning
                        temp_file.seek(SeekFrom::Start(0))?;
                        let size = temp_file.metadata()?.len();
                        self.extract_seekable(temp_file, size, out_dir)
                    }
                    CmprssInput::Reader(_) => {
                        bail!(
                            "zip extraction does not accept an in-memory reader input (requires seekable input)"
                        )
                    }
                }
            }
            CmprssOutput::Pipe(_) => bail!("zip extraction to stdout is not supported"),
            CmprssOutput::Writer(mut writer) => match input {
                CmprssInput::Path(paths) => {
                    if paths.len() != 1 {
                        bail!("zip extraction expects exactly one archive file");
                    }
                    let mut file = File::open(&paths[0])?;
                    io::copy(&mut file, &mut writer)?;
                    Ok(())
                }
                CmprssInput::Pipe(mut pipe) => {
                    io::copy(&mut pipe, &mut writer)?;
                    Ok(())
                }
                CmprssInput::Reader(mut reader) => {
                    io::copy(&mut reader, &mut writer)?;
                    Ok(())
                }
            },
        }
    }

    fn append(&self, input: CmprssInput, output: CmprssOutput) -> Result {
        let path = match output {
            CmprssOutput::Path(p) => p,
            _ => bail!("zip append requires the archive path as the output target"),
        };
        if !path.is_file() {
            bail!("zip append target must be an existing file: {:?}", path);
        }

        let total = match &input {
            CmprssInput::Path(paths) => Some(total_input_bytes(paths)),
            _ => None,
        };
        let bar = create_progress_bar(total, self.progress_args.progress, OutputTarget::File);

        let file = OpenOptions::new().read(true).write(true).open(&path)?;
        let mut zip_writer = ZipWriter::new_append(file)?;
        self.add_entries(&mut zip_writer, input, bar.as_ref())?;
        zip_writer.finish()?;
        if let Some(b) = bar {
            b.finish();
        }
        Ok(())
    }

    fn list(&self, input: CmprssInput) -> Result {
        // ZipArchive requires a seekable reader. For non-path inputs we must
        // buffer into a tempfile first.
        let stdout = io::stdout();
        let mut out = stdout.lock();
        match input {
            CmprssInput::Path(paths) => {
                if paths.len() != 1 {
                    bail!("zip listing expects exactly one archive file");
                }
                let archive = ZipArchive::new(File::open(&paths[0])?)?;
                for name in archive.file_names() {
                    writeln!(out, "{}", name?)?;
                }
            }
            CmprssInput::Pipe(mut pipe) => {
                let mut temp = tempfile()?;
                io::copy(&mut pipe, &mut temp)?;
                temp.seek(SeekFrom::Start(0))?;
                let archive = ZipArchive::new(temp)?;
                for name in archive.file_names() {
                    writeln!(out, "{}", name?)?;
                }
            }
            CmprssInput::Reader(mut reader) => {
                let mut temp = tempfile()?;
                io::copy(&mut reader, &mut temp)?;
                temp.seek(SeekFrom::Start(0))?;
                let archive = ZipArchive::new(temp)?;
                for name in archive.file_names() {
                    writeln!(out, "{}", name?)?;
                }
            }
        }
        Ok(())
    }
}

/// Add a directory's children and report whether the directory was empty.
fn add_directory_contents<W: Write + Seek>(
    zip: &mut ZipWriter<W>,
    base: &Path,
    path: &Path,
    options: FileOptions<'static, 'static, ()>,
    bar: Option<&ProgressBar>,
) -> Result<bool> {
    let mut entries = std::fs::read_dir(path)?.peekable();
    let is_empty = entries.peek().is_none();
    for entry in entries {
        let entry = entry?;
        let entry_path = entry.path();
        // Get relative path for archive entry
        // `entry_path` is a direct child of `path`, which itself sits under
        // `base`, so stripping always succeeds.
        let name = entry_path
            .strip_prefix(base)
            .expect("entry path is under base")
            .to_string_lossy()
            .replace('\\', "/");
        if entry_path.is_file() {
            zip.start_file(name, options)?;
            let f = File::open(&entry_path)?;
            let mut reader = ProgressReader::new(f, bar.cloned());
            io::copy(&mut reader, zip)?;
        } else if entry_path.is_dir() {
            // Ensure directory entry ends with '/'
            let dir_name = name.clone() + "/";
            zip.add_directory(dir_name, options)?;
            add_directory_contents(zip, base, &entry_path, options, bar)?;
        }
    }
    Ok(is_empty)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::test_utils::*;
    use assert_fs::prelude::*;
    use predicates::prelude::*;
    use std::path::PathBuf;

    /// Test the basic interface of the Zip compressor
    #[test]
    fn test_zip_interface() {
        let compressor = Zip::default();
        test_compressor_interface(&compressor, "zip", Some("zip"));
    }

    /// Test the default compression level
    #[test]
    fn test_zip_default_compression() -> Result {
        let compressor = Zip::default();
        test_compression(&compressor)
    }

    /// Test fast compression level
    #[test]
    fn test_zip_fast_compression() -> Result {
        let fast_compressor = Zip {
            compression_level: 1,
            progress_args: ProgressArgs::default(),
        };
        test_compression(&fast_compressor)
    }

    /// Test best compression level
    #[test]
    fn test_zip_best_compression() -> Result {
        let best_compressor = Zip {
            compression_level: 9,
            progress_args: ProgressArgs::default(),
        };
        test_compression(&best_compressor)
    }

    /// Append new entries into an existing zip and confirm both old and new
    /// entries extract correctly.
    #[test]
    fn test_append_adds_entries() -> Result {
        let compressor = Zip::default();
        let working_dir = assert_fs::TempDir::new()?;

        let original = working_dir.child("original.txt");
        original.write_str("original contents")?;
        let extra = working_dir.child("extra.txt");
        extra.write_str("appended contents")?;

        let archive = working_dir.child("archive.zip");
        compressor.compress(
            CmprssInput::Path(vec![original.path().to_path_buf()]),
            CmprssOutput::Path(archive.path().to_path_buf()),
        )?;
        let size_before = std::fs::metadata(archive.path())?.len();

        compressor.append(
            CmprssInput::Path(vec![extra.path().to_path_buf()]),
            CmprssOutput::Path(archive.path().to_path_buf()),
        )?;
        let size_after = std::fs::metadata(archive.path())?.len();
        assert!(
            size_after > size_before,
            "archive did not grow after append: {size_before} -> {size_after}",
        );

        let extract_dir = working_dir.child("extracted");
        std::fs::create_dir_all(extract_dir.path())?;
        compressor.extract(
            CmprssInput::Path(vec![archive.path().to_path_buf()]),
            CmprssOutput::Path(extract_dir.path().to_path_buf()),
        )?;
        extract_dir
            .child("original.txt")
            .assert(predicate::path::eq_file(original.path()));
        extract_dir
            .child("extra.txt")
            .assert(predicate::path::eq_file(extra.path()));
        Ok(())
    }

    #[cfg(unix)]
    mod extraction_security {
        use super::*;
        use std::io::Cursor;
        use std::os::unix::fs::PermissionsExt;

        #[test]
        fn rejects_external_symlink_targets() -> Result {
            let workspace = assert_fs::TempDir::new()?;
            let outside = workspace.child("outside.txt");
            outside.write_str("unchanged")?;
            std::fs::set_permissions(outside.path(), std::fs::Permissions::from_mode(0o600))?;

            for (index, target) in [
                "../outside.txt".to_owned(),
                outside.path().to_string_lossy().into_owned(),
            ]
            .into_iter()
            .enumerate()
            {
                let mut writer = ZipWriter::new(Cursor::new(Vec::new()));
                writer.add_symlink("link", target, FileOptions::<()>::default())?;
                let reader = writer.finish()?;
                let size = reader.get_ref().len() as u64;
                let out_dir = workspace.child(format!("extracted-{index}"));

                assert!(
                    Zip::default()
                        .extract_seekable(reader, size, out_dir.path())
                        .is_err()
                );
                assert!(std::fs::symlink_metadata(out_dir.child("link").path()).is_err());
                outside.assert("unchanged");
                assert_eq!(
                    std::fs::metadata(outside.path())?.permissions().mode() & 0o777,
                    0o600
                );
            }
            Ok(())
        }

        #[test]
        fn strips_privileged_permission_bits() -> Result {
            let mut writer = ZipWriter::new(Cursor::new(Vec::new()));
            writer.start_file(
                "file.txt",
                FileOptions::<()>::default().unix_permissions(0o755),
            )?;
            writer.write_all(b"harmless test data")?;
            let mut bytes = writer.finish()?.into_inner();
            let header = ZipArchive::new(Cursor::new(&bytes))?
                .by_index(0)?
                .central_header_start() as usize;
            // The writer masks these bits, so inject hostile Unix mode metadata
            // into the central directory's external file attributes.
            bytes[header + 38..header + 42].copy_from_slice(&(0o107755_u32 << 16).to_le_bytes());

            let size = bytes.len() as u64;
            let out_dir = assert_fs::TempDir::new()?;
            Zip::default().extract_seekable(Cursor::new(bytes), size, out_dir.path())?;
            out_dir.child("file.txt").assert("harmless test data");
            let mode = std::fs::metadata(out_dir.child("file.txt").path())?
                .permissions()
                .mode();
            assert_eq!(mode & 0o7000, 0);
            assert_eq!(mode & 0o777, 0o755);
            Ok(())
        }

        #[test]
        fn preserves_internal_symlinks() -> Result {
            let mut writer = ZipWriter::new(Cursor::new(Vec::new()));
            writer.start_file("file.txt", FileOptions::<()>::default())?;
            writer.write_all(b"internal target")?;
            writer.add_symlink("link", "file.txt", FileOptions::<()>::default())?;
            let reader = writer.finish()?;
            let size = reader.get_ref().len() as u64;
            let out_dir = assert_fs::TempDir::new()?;
            Zip::default().extract_seekable(reader, size, out_dir.path())?;

            let link = out_dir.child("link");
            assert!(std::fs::symlink_metadata(link.path())?.is_symlink());
            assert_eq!(std::fs::read_link(link.path())?, Path::new("file.txt"));
            link.assert("internal target");
            Ok(())
        }
    }

    /// Test zip-specific functionality: directory handling
    #[test]
    fn test_directory_handling() -> Result {
        let compressor = Zip::default();
        let dir = assert_fs::TempDir::new()?;
        let file_path = dir.child("file.txt");
        file_path.write_str("directory test data")?;
        let working_dir = assert_fs::TempDir::new()?;
        let archive = working_dir.child("dir_archive.zip");
        archive.assert(predicate::path::missing());

        compressor.compress(
            CmprssInput::Path(vec![dir.path().to_path_buf()]),
            CmprssOutput::Path(archive.path().to_path_buf()),
        )?;
        archive.assert(predicate::path::is_file());

        let extract_dir = working_dir.child("extracted");
        std::fs::create_dir_all(extract_dir.path())?;
        compressor.extract(
            CmprssInput::Path(vec![archive.path().to_path_buf()]),
            CmprssOutput::Path(extract_dir.path().to_path_buf()),
        )?;
        // When extracting a directory from a zip, the directory name is included in the path
        // Since the archive stores the entire directory, the extracted file is contained in the directory
        let dir_name: PathBuf = dir.path().file_name().unwrap().into();
        extract_dir
            .child(dir_name)
            .child("file.txt")
            .assert(predicate::path::eq_file(file_path.path()));
        Ok(())
    }
}

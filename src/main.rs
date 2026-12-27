use clap::{CommandFactory, FromArgMatches, Parser, Subcommand};
use clap_complete::Shell;
use cmprss::job::{Action, get_job};
use cmprss::{CommonArgs, Compressor, Result};
use std::{ffi::OsString, path::Path};

#[cfg(feature = "brotli")]
use cmprss::{Brotli, BrotliArgs};
#[cfg(feature = "bzip2")]
use cmprss::{Bzip2, Bzip2Args};
#[cfg(feature = "gzip")]
use cmprss::{Gzip, GzipArgs};
#[cfg(feature = "lz4")]
use cmprss::{Lz4, Lz4Args};
#[cfg(feature = "lzma")]
use cmprss::{Lzma, LzmaArgs};
#[cfg(feature = "sevenz")]
use cmprss::{SevenZ, SevenZArgs};
#[cfg(feature = "snappy")]
use cmprss::{Snappy, SnappyArgs};
#[cfg(feature = "tar")]
use cmprss::{Tar, TarArgs};
#[cfg(feature = "xz")]
use cmprss::{Xz, XzArgs};
#[cfg(feature = "zip")]
use cmprss::{Zip, ZipArgs};
#[cfg(feature = "zstd")]
use cmprss::{Zstd, ZstdArgs};

/// A compression multi-tool
#[derive(Parser, Debug)]
#[command(author, version, about, long_about = None)]
struct CmprssArgs {
    /// Format
    #[command(subcommand)]
    format: Option<Format>,

    // Base arguments for the non-subcommand behavior
    #[clap(flatten)]
    pub base_args: CommonArgs,
}

#[derive(Subcommand, Debug)]
enum Format {
    /// tar archive format
    #[cfg(feature = "tar")]
    Tar(TarArgs),

    /// gzip compression
    #[cfg(feature = "gzip")]
    #[clap(visible_alias = "gz")]
    Gzip(GzipArgs),

    /// xz compression
    #[cfg(feature = "xz")]
    Xz(XzArgs),

    /// bzip2 compression
    #[cfg(feature = "bzip2")]
    #[clap(visible_alias = "bz2")]
    Bzip2(Bzip2Args),

    /// zip archive format
    #[cfg(feature = "zip")]
    Zip(ZipArgs),

    /// zstd compression
    #[cfg(feature = "zstd")]
    #[clap(visible_alias = "zst")]
    Zstd(ZstdArgs),

    /// lz4 compression
    #[cfg(feature = "lz4")]
    Lz4(Lz4Args),

    /// brotli compression
    #[cfg(feature = "brotli")]
    #[clap(visible_alias = "br")]
    Brotli(BrotliArgs),

    /// snappy framed compression
    #[cfg(feature = "snappy")]
    #[clap(visible_alias = "sz")]
    Snappy(SnappyArgs),

    /// lzma (legacy LZMA1) compression
    #[cfg(feature = "lzma")]
    Lzma(LzmaArgs),

    /// 7-Zip archive format
    #[cfg(feature = "sevenz")]
    #[clap(name = "7z", visible_alias = "sevenz")]
    SevenZ(SevenZArgs),

    /// Print a shell completion script to stdout.
    #[clap(hide = true)]
    Completions {
        /// Shell to generate completions for.
        #[arg(value_enum)]
        shell: Shell,
    },

    /// Print the cmprss(1) man page (in troff format) to stdout.
    #[clap(hide = true)]
    Manpage,
}

fn check_format_collision(cli: &clap::Command, raw_args: &[OsString], format: &str) -> Result {
    let Some(subcommand) = cli.find_subcommand(format) else {
        return Ok(());
    };
    let spellings = || std::iter::once(format).chain(subcommand.get_all_aliases());
    if !spellings().any(|name| Path::new(name).is_file()) {
        return Ok(());
    }

    // Clap reports the canonical subcommand name, not its spelling or position.
    // On a potential collision, let Clap find the first prefix that selects
    // this codec, so a token consumed as an option value isn't mistaken for it.
    let selected = raw_args.iter().enumerate().skip(1).find_map(|(i, arg)| {
        let token = arg.to_str()?;
        (spellings().any(|name| token == name)
            && cli
                .clone()
                .try_get_matches_from(&raw_args[..=i])
                .is_ok_and(|m| m.subcommand_name() == Some(format)))
        .then_some(token)
    });
    if let Some(token) = selected
        && Path::new(token).is_file()
    {
        anyhow::bail!(
            "Ambiguous format argument '{token}': a file has the same name. Use './{token}' to select the file as input."
        );
    }
    Ok(())
}

fn write_completions(shell: Shell) -> Result {
    let mut cmd = CmprssArgs::command();
    clap_complete::generate(shell, &mut cmd, "cmprss", &mut std::io::stdout());
    Ok(())
}

fn write_manpage() -> Result {
    let cmd = CmprssArgs::command();
    clap_mangen::Man::new(cmd).render(&mut std::io::stdout())?;
    Ok(())
}

fn command(compressor: Option<Box<dyn Compressor>>, args: &CommonArgs) -> Result {
    let job = get_job(compressor, args)?;
    match job.action {
        Action::Compress => job.compressor.compress(job.input, job.output),
        Action::Extract => job.compressor.extract(job.input, job.output),
        Action::List => job.compressor.list(job.input),
        Action::Append => job.compressor.append(job.input, job.output),
    }
}

fn run() -> Result {
    let raw_args: Vec<_> = std::env::args_os().collect();
    let mut cli = CmprssArgs::command();
    let matches = cli
        .try_get_matches_from_mut(&raw_args)
        .unwrap_or_else(|err| err.exit());
    let args = CmprssArgs::from_arg_matches(&matches).unwrap_or_else(|err| err.exit());
    if let Some(format) = matches.subcommand_name()
        && !matches!(
            args.format,
            Some(Format::Completions { .. } | Format::Manpage)
        )
    {
        check_format_collision(&cli, &raw_args, format)?;
    }
    match args.format {
        #[cfg(feature = "tar")]
        Some(Format::Tar(a)) => command(Some(Box::new(Tar::new(&a))), &a.common_args),
        #[cfg(feature = "gzip")]
        Some(Format::Gzip(a)) => command(Some(Box::new(Gzip::new(&a))), &a.common_args),
        #[cfg(feature = "xz")]
        Some(Format::Xz(a)) => command(Some(Box::new(Xz::new(&a))), &a.common_args),
        #[cfg(feature = "bzip2")]
        Some(Format::Bzip2(a)) => command(Some(Box::new(Bzip2::new(&a))), &a.common_args),
        #[cfg(feature = "zip")]
        Some(Format::Zip(a)) => command(Some(Box::new(Zip::new(&a))), &a.common_args),
        #[cfg(feature = "zstd")]
        Some(Format::Zstd(a)) => command(Some(Box::new(Zstd::new(&a))), &a.common_args),
        #[cfg(feature = "lz4")]
        Some(Format::Lz4(a)) => command(Some(Box::new(Lz4::new(&a))), &a.common_args),
        #[cfg(feature = "brotli")]
        Some(Format::Brotli(a)) => command(Some(Box::new(Brotli::new(&a))), &a.common_args),
        #[cfg(feature = "snappy")]
        Some(Format::Snappy(a)) => command(Some(Box::new(Snappy::new(&a))), &a.common_args),
        #[cfg(feature = "lzma")]
        Some(Format::Lzma(a)) => command(Some(Box::new(Lzma::new(&a))), &a.common_args),
        #[cfg(feature = "sevenz")]
        Some(Format::SevenZ(a)) => command(Some(Box::new(SevenZ::new(&a))), &a.common_args),
        Some(Format::Completions { shell }) => write_completions(shell),
        Some(Format::Manpage) => write_manpage(),
        None => command(None, &args.base_args),
    }
}

fn main() {
    run().unwrap_or_else(|e| {
        eprintln!("ERROR(cmprss): {}", e);
        std::process::exit(1);
    });
}

#[cfg(all(test, feature = "gzip"))]
#[test]
fn inferred_outer_layer_uses_cli_progress_settings() {
    use cmprss::progress::ProgressDisplay;

    let dir = tempfile::tempdir().unwrap();
    for (input, output, action) in [
        ("wrap.gz", "wrap.gz.gz", Action::Compress),
        ("unwrap.gz.gz", "unwrap.gz", Action::Extract),
    ] {
        let input = dir.path().join(input);
        let output = dir.path().join(output);
        std::fs::write(&input, []).unwrap();
        let args = CmprssArgs::try_parse_from([
            "cmprss",
            "--ignore-pipes",
            "--progress=off",
            "--chunk-size=16kib",
            input.to_str().unwrap(),
            output.to_str().unwrap(),
        ])
        .unwrap();
        let job = get_job(None, &args.base_args).unwrap();
        assert_eq!(job.action, action);
        // Outer-layer inference selects the codec directly, not a pipeline.
        let progress = job.compressor.progress_args().unwrap();
        assert!(
            matches!(progress.progress, ProgressDisplay::Off),
            "{action:?}: {progress:?}"
        );
        assert_eq!(progress.chunk_size.size_in_bytes, 16 * 1024, "{action:?}");
    }
}

#[cfg(all(
    test,
    feature = "zstd",
    feature = "brotli",
    feature = "gzip",
    feature = "bzip2"
))]
mod tests {
    use super::*;

    #[test]
    fn cli_levels_resolve_for_each_codec() {
        let cases = [
            ("zstd", Some("--level=none"), -7),
            ("zstd", Some("--level=-7"), -7),
            ("zstd", Some("--level=best"), 22),
            ("zstd", Some("--level=22"), 22),
            ("zstd", Some("--level=9"), 9),
            ("zstd", Some("--level=0"), 0),
            ("zstd", None, 1),
            ("brotli", Some("--level=BeSt"), 11),
            ("brotli", Some("--level=11"), 11),
            ("brotli", Some("--level=9"), 9),
            ("brotli", Some("--level=99"), 11),
            ("brotli", None, 1),
            ("gzip", Some("--level=none"), 0),
            ("gzip", Some("--level=best"), 9),
            ("gzip", None, 1),
            ("bzip2", Some("--level=none"), 1),
            ("bzip2", Some("--level=best"), 9),
            ("bzip2", None, 1),
        ];

        for (codec, flag, expected) in cases {
            let args =
                CmprssArgs::try_parse_from(["cmprss", codec].into_iter().chain(flag)).unwrap();
            let actual = match args.format {
                Some(Format::Zstd(a)) => Zstd::new(&a).compression_level,
                Some(Format::Brotli(a)) => Brotli::new(&a).compression_level,
                Some(Format::Gzip(a)) => Gzip::new(&a).compression_level,
                Some(Format::Bzip2(a)) => Bzip2::new(&a).level,
                other => panic!("unexpected format for {codec}: {other:?}"),
            };
            assert_eq!(actual, expected, "{codec} {flag:?}");
        }
    }
}

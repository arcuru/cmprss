//! Public library smoke tests using only crate-root exports, without `cli`.

#[cfg(any(feature = "tar", feature = "zip", feature = "sevenz"))]
#[path = "library/archives.rs"]
mod archives;

#[cfg(any(
    feature = "brotli",
    feature = "bzip2",
    feature = "gzip",
    feature = "lz4",
    feature = "lzma",
    feature = "sevenz",
    feature = "snappy",
    feature = "tar",
    feature = "xz",
    feature = "zip",
    feature = "zstd",
))]
#[path = "library/io.rs"]
mod io;

#[cfg(feature = "gzip")]
#[path = "library/pipelines.rs"]
mod pipelines;

#[cfg(any(
    feature = "brotli",
    feature = "bzip2",
    feature = "gzip",
    feature = "lz4",
    feature = "lzma",
    feature = "snappy",
    feature = "xz",
    feature = "zstd",
))]
#[path = "library/streams.rs"]
mod streams;

mod registration {
    use cmprss::{
        Compressor, Pipeline, chain_from_ext, chain_from_format_str, compressor_from_str,
    };

    fn stage_pairs(chain: &[Box<dyn Compressor>]) -> Vec<(&str, &str)> {
        chain
            .iter()
            .map(|stage| (stage.name(), stage.extension()))
            .collect()
    }

    #[test]
    fn gz_requires_gzip_feature() {
        for alias in ["gz", "gzip"] {
            if cfg!(feature = "gzip") {
                let codec = compressor_from_str(alias)
                    .unwrap_or_else(|| panic!("compressor_from_str({alias:?}) should resolve"));
                assert_eq!(
                    (codec.name(), codec.extension()),
                    ("gzip", "gz"),
                    "{alias:?}"
                );

                let ext_chain = chain_from_ext(alias)
                    .unwrap_or_else(|| panic!("chain_from_ext({alias:?}) should resolve"));
                assert_eq!(stage_pairs(&ext_chain), [("gzip", "gz")], "{alias:?}");

                let fmt_chain = chain_from_format_str(alias)
                    .unwrap_or_else(|| panic!("chain_from_format_str({alias:?}) should resolve"));
                assert_eq!(stage_pairs(&fmt_chain), [("gzip", "gz")], "{alias:?}");

                let pipeline = Pipeline::from_format_str(alias).unwrap_or_else(|| {
                    panic!("Pipeline::from_format_str({alias:?}) should resolve")
                });
                assert_eq!(
                    (pipeline.name(), pipeline.extension()),
                    ("gzip", "gz"),
                    "{alias:?}"
                );
            } else {
                assert!(compressor_from_str(alias).is_none(), "{alias:?}");
                assert!(chain_from_ext(alias).is_none(), "{alias:?}");
                assert!(chain_from_format_str(alias).is_none(), "{alias:?}");
                assert!(Pipeline::from_format_str(alias).is_none(), "{alias:?}");
            }
        }
    }

    #[test]
    fn tgz_requires_tar_and_gzip_features() {
        // Compound shortcuts expand into chains and never match single-codec lookup.
        assert!(compressor_from_str("tgz").is_none());

        if cfg!(all(feature = "tar", feature = "gzip")) {
            let ext_chain = chain_from_ext("tgz").expect("chain_from_ext(\"tgz\") should resolve");
            assert_eq!(stage_pairs(&ext_chain), [("tar", "tar"), ("gzip", "gz")]);

            let fmt_chain = chain_from_format_str("tgz")
                .expect("chain_from_format_str(\"tgz\") should resolve");
            assert_eq!(stage_pairs(&fmt_chain), [("tar", "tar"), ("gzip", "gz")]);

            let pipeline = Pipeline::from_format_str("tgz")
                .expect("Pipeline::from_format_str(\"tgz\") should resolve");
            assert_eq!((pipeline.name(), pipeline.extension()), ("gzip", "gz"));
        } else {
            assert!(chain_from_ext("tgz").is_none());
            assert!(chain_from_format_str("tgz").is_none());
            assert!(Pipeline::from_format_str("tgz").is_none());
        }
    }

    #[test]
    fn tar_gz_requires_tar_and_gzip_features() {
        for format in ["tar.gz", "tar.gzip"] {
            assert!(compressor_from_str(format).is_none(), "{format:?}");
            assert!(chain_from_ext(format).is_none(), "{format:?}");

            if cfg!(all(feature = "tar", feature = "gzip")) {
                let chain = chain_from_format_str(format)
                    .unwrap_or_else(|| panic!("chain_from_format_str({format:?}) should resolve"));
                assert_eq!(
                    stage_pairs(&chain),
                    [("tar", "tar"), ("gzip", "gz")],
                    "{format:?}"
                );

                let pipeline = Pipeline::from_format_str(format).unwrap_or_else(|| {
                    panic!("Pipeline::from_format_str({format:?}) should resolve")
                });
                assert_eq!(
                    (pipeline.name(), pipeline.extension()),
                    ("gzip", "gz"),
                    "{format:?}"
                );
            } else {
                assert!(chain_from_format_str(format).is_none(), "{format:?}");
                assert!(Pipeline::from_format_str(format).is_none(), "{format:?}");
            }
        }
    }

    #[test]
    fn unknown_formats_return_none() {
        for input in ["unknown", "rar", "GZ", "TAR.GZ", "", "."] {
            assert!(compressor_from_str(input).is_none(), "{input:?}");
            assert!(chain_from_ext(input).is_none(), "{input:?}");
            assert!(chain_from_format_str(input).is_none(), "{input:?}");
            assert!(Pipeline::from_format_str(input).is_none(), "{input:?}");
        }
    }

    #[test]
    fn partial_and_disabled_chains_return_none() {
        let mut rejected = vec![
            "tar.unknown",
            "unknown.gz",
            "tgz.unknown",
            "tar..gz",
            ".gz",
            "gz.",
        ];
        if !cfg!(feature = "tar") {
            rejected.push("tar");
        }
        if !cfg!(feature = "xz") {
            rejected.extend(["xz", "txz", "tar.xz", "gz.xz"]);
        }

        for input in rejected {
            assert!(compressor_from_str(input).is_none(), "{input:?}");
            assert!(chain_from_ext(input).is_none(), "{input:?}");
            assert!(chain_from_format_str(input).is_none(), "{input:?}");
            assert!(Pipeline::from_format_str(input).is_none(), "{input:?}");
        }
    }
}

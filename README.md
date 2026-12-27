# cmprss

[![build](https://img.shields.io/github/actions/workflow/status/arcuru/cmprss/nix.yml?style=flat-square)](https://github.com/arcuru/cmprss/actions/workflows/nix.yml)
[![crates.io](https://img.shields.io/crates/v/cmprss.svg?style=flat-square)](https://crates.io/crates/cmprss)
[![coverage](https://img.shields.io/codecov/c/github/arcuru/cmprss)](https://codecov.io/gh/arcuru/cmprss)
![license](https://img.shields.io/github/license/arcuru/cmprss)

**Mirrored on [GitHub](https://github.com/arcuru/cmprss) and [Codeberg](https://codeberg.org/arcuru/cmprss). GitHub is the official repo, but use either repo to contribute. Issues can't be synced so there may be some duplicates.**

A compression multi-tool for the command line.
Replace `tar` with something you can remember.
[Relevant XKCD](https://xkcd.com/1168/).

The default build includes these formats; you don't need separate compressor programs:

Currently supports:

- 7z (sevenz)
- brotli
- bzip2
- gzip
- lz4
- lzma (legacy LZMA1)
- snappy (framed)
- tar
- xz
- zip
- zstd

## Install

For the released CLI, run `cargo install cmprss`. This README describes the repository version; to install that CLI from a checkout, run `cargo install --path .`.

For Nix users, the repository contains a flake and an overlay. `nix run github:arcuru/cmprss`

A fully static musl-linked binary is also available for Linux: `nix build github:arcuru/cmprss#cmprss-static`

The flake supports Linux (`x86_64-linux` and `aarch64-linux`) and Apple Silicon Macs (`aarch64-darwin`). It no longer targets Intel Macs (`x86_64-darwin`) because nixpkgs 26.11 dropped support for that platform.

### Shell Completions

The Nix package installs Bash, Fish, and Zsh completions automatically.

For other installations, add the matching snippet to your shell profile. Supported shells: `bash`, `elvish`, `fish`, `powershell`, `zsh`.

Bash (`~/.bashrc`):

```bash
source <(cmprss completions bash)
```

Zsh (`~/.zshrc`):

```bash
source <(cmprss completions zsh)
```

Fish (`~/.config/fish/config.fish`):

```fish
cmprss completions fish | source
```

## Usage

`cmprss` supports being very explicit about the inputs and outputs for scripting, but will also try to behave intelligently when you leave out info.

All commands read from left to right, input is always either piped from `stdin` or the first filename(s) specified, and output is either `stdout` or the last filename/directory.

The easiest way to understand is to look at some examples.

```bash
cmprss file.txt file.txt.gz       # compress with gzip
cmprss file.txt.gz restored.txt   # extract to a file
cmprss file.txt.gz > streamed.txt # extract to stdout
```

If neither name identifies a format, specify it. For example, `cmprss file.txt backup` can't choose a codec; `cmprss gzip file.txt backup` writes gzip data even though `backup` has no extension. Read it back with `cmprss gzip -e backup -o unpacked.txt`.

If a bare format command or alias also names a regular file in the current directory, cmprss reports the ambiguity before writing anything, even with `--force`. Use `./tar` (or `-i tar`) to pass a file named `tar` as input instead.

### Inputs and destinations

```bash
cmprss file.xz < file.txt          # output extension selects xz
cmprss xz -e < file.xz > copy.txt  # no filenames: select xz explicitly
```

With stdin and an extensionless output name, a codec alone selects extraction. To **compress** in that case, use `cmprss gzip --compress -o compressed < file.txt`.

With `--force` and a single existing file as a positional argument, cmprss treats that file as the destination if stdin is not a terminal and is not ignored. With `--ignore-pipes`, `cmprss gzip --force --ignore-pipes file.txt` instead reads `file.txt` and writes the inferred `file.txt.gz`, replacing it if it exists. Use `-i` or `-o` to explicitly mark a path as the source or destination when stdin is redirected.

When extracting a gzip, bzip2, or xz file to a byte stream, cmprss reads through EOF and writes every member in order. Xz allows zero padding between streams and at EOF, in multiples of four bytes. Invalid padding, trailing junk, and corrupt or truncated members cause an error. Output may already contain decoded bytes when extraction fails.

### Directories and archives

Use a container to pack several paths or a directory tree. Here `notes/` contains `draft.txt`:

```bash
cmprss notes photo.jpg bundle.tar
cmprss --list bundle.tar
cmprss -e bundle.tar unpacked      # unpacked/notes/draft.txt and unpacked/photo.jpg
```

When packing multiple inputs into a file, an explicit archive format takes precedence over the output suffix. `cmprss tar notes photo.jpg backup.zip` writes TAR, with or without `-c`; `cmprss tar -e backup.zip -o restored` reads it back. The same command with an extensionless destination, such as `backup`, also writes TAR.

If you omit `bundle.tar`, specify the format: `cmprss tar notes photo.jpg` at a terminal names the archive after its first input (`notes.tar`). To add entries to an existing tar or zip, put the new paths first and the archive last:

```bash
cmprss tar --append new_file.txt bundle.tar
cmprss zip --append new_file.txt extra_dir/ archive.zip
```

`--append` doesn't work for stream codecs, 7z or compound formats like `tar.gz`.

### Multi-level Compression

Extensions run from the inside out: `.tar.gz` packs the paths with tar, then compresses the archive with gzip. A container can only be the innermost layer. You can also stack stream codecs, for example `.gz.xz` for a single file... you probably shouldn't do that but I won't tell you what to do.

```bash
cmprss notes notes.tar.gz
cmprss -e notes.tar.gz restored    # restored/notes/draft.txt
cmprss notes notes.zip.gz
cmprss -e notes.zip.gz restored-zip
cmprss notes notes.7z.gz
cmprss -e notes.7z.gz restored-7z
```

Wrapped ZIP and 7z extraction writes the entire decoded inner archive to an automatically cleaned-up temporary file because those formats need seekable input. Allow disk space for that temporary file in addition to the extracted output. Standalone ZIP and 7z archives opened by filename are read directly.

To add or strip **just the outer layer** of an existing archive, keep the same basename on both sides. These commands wrap `bundle.tar` in gzip, then recover the original tar bytes without unpacking them:

```bash
cmprss bundle.tar bundle.tar.gz
mkdir raw
cmprss bundle.tar.gz raw/bundle.tar
```

| Shortcut       | Equivalent to |
| -------------- | ------------- |
| `.tgz`         | `.tar.gz`     |
| `.tbz`/`.tbz2` | `.tar.bz2`    |
| `.txz`         | `.tar.xz`     |
| `.tzst`        | `.tar.zst`    |

A leading compound format works too: `cmprss tgz notes` writes `notes.tgz` at a terminal. Run these commands where there is no path named `tgz`: an existing path takes precedence over the format name.

To restore a gzip-compressed tar stream from stdin without a temporary tar file:

```bash
set -o pipefail  # Bash: report failure from either side of the pipe
cat bundle.tar.gz | cmprss tgz -e -o from_pipe
```

Replace `cat bundle.tar.gz` with a command that emits gzip-compressed tar bytes. Check the producer's exit status as well as cmprss's; extraction success does not guarantee that bytes after the tar archive ends were validated. In contrast, `cmprss gzip -e | cmprss tar -e -o from_pipe` stages the decoded tar from stdin in a temporary file before extracting.

## Using as a library

The [0.4.0 package on crates.io](https://crates.io/crates/cmprss/0.4.0) contains the CLI, not a library target. To use the library from this repository, point Cargo at your checkout. For a project next to a checkout named `cmprss`, this enables just the two formats used below:

```toml
[dependencies]
cmprss = { path = "../cmprss", default-features = false, features = ["gzip", "tar"] }
```

With `input.txt` and `my_dir/` in the working directory:

```rust
use cmprss::{CmprssInput, CmprssOutput, Compressor, Gzip, Pipeline};

fn main() -> cmprss::Result {
    let gz = Gzip { compression_level: 9, ..Gzip::default() };
    gz.compress(
        CmprssInput::Path(vec!["input.txt".into()]),
        CmprssOutput::Path("input.txt.gz".into()),
    )?;

    let pipeline = Pipeline::from_format_str("tar.gz").expect("tar and gzip enabled");
    pipeline.compress(
        CmprssInput::Path(vec!["my_dir".into()]),
        CmprssOutput::Path("my_dir.tar.gz".into()),
    )
}
```

### Cargo features

The default features are `cli` and `full`. Use `full` for every codec, or enable individual features: `brotli`, `bzip2`, `gzip`, `lz4`, `lzma`, `snappy`, `xz`, `zstd`, `tar`, `zip`, `sevenz`. With defaults off and no codecs selected, none are registered. A format string returns `None` if it needs a disabled codec. The binary, clap argument types, and `job` module require `cli`; the example above uses none of them.

See [`examples/`](./examples/) for the single-codec, parsed-pipeline and manual-pipeline versions. From the checkout, run `cargo doc --open --lib` for the API, or try an example with a real input file:

```bash
cargo run --no-default-features --features gzip --example compress_file -- input.txt output.gz
```

## Contributing

### Development Environment

The primary supported developer environment is defined in the `flake.nix` file.
This is a [Nix Flake](https://nixos.wiki/wiki/Flakes) that pins versions of all packages used by `cmprss`.
It includes a `devShell` that can be used with [direnv](https://direnv.net/) to use the tools each time you enter the directory.

That being said, `cmprss` is a very standard Rust application and should work with recent Rust toolchains.

The CI runs on both a stable Rust toolchain and the pinned Nix versions to verify correctness of both.

If you run into any issues developing with either the Nix environment or a stable Rust environment, please open a Github issue with the details.

### Conventional Commits

Commits should conform to the [Conventional Commits](https://www.conventionalcommits.org/en/v1.0.0/) standard.

A script to help create conforming commits is provided in `bin/commit.sh`, or via `just commit`.

### Test Coverage

PRs that improve the test coverage are encouraged.

`nix build .#test` runs the default nextest suite. `nix flake check` reuses that build and checks six other feature combinations, including explicit `cli,full`. Run `cargo test --doc` separately to check the three `no_run` snippets in `src/lib.rs`; this does not build the binaries in `examples/`. Build those with `cargo build --no-default-features --features gzip,tar --examples`.

For local interoperability tests against external tools, run `just test full` in the Nix development shell; this runs [`bin/test.sh`](bin/test.sh) instead of nextest. To run selected groups, use `bin/test.sh gzip tar_gz`.

Run the public library smoke tests without the CLI using `cargo nextest run --no-default-features --features full --test library`. Replace `full` with `gzip,tar` to test the feature set used in the library example above.

Test coverage can be measured using `cargo llvm-cov report` and `cargo tarpaulin`.

Run a stream CLI routing suite in isolation by using the codec for both the feature and the test target:

```bash
cargo nextest run --no-default-features --features cli,xz --test xz
cargo nextest run --no-default-features --features cli,bzip2 --test bzip2
cargo nextest run --no-default-features --features cli,gzip --test gzip
```

Use `-E 'test(extract_to_stdout)'` with `xz` or `bzip2` to select captured-stdout extraction only.
Those codecs' `roundtrip::stdout` cases redirect compression to a file and extract to a positional output path.
The `brotli`, `lz4`, `lzma`, `snappy` and `zstd` cases with that name redirect stdout in both directions.
Use `-E 'test(gzip::roundtrip::concurrent_pipe)'` with `--test gzip` for the live pipe between two CLI processes.
The `magic::roundtrip::tar_gz_pipes` case checks the separate staged file-redirection route, not a live pipe.

Run the tar/gzip archive and routing cases without `full` (includes `tgz`, append, list and compound pipelines):

```bash
cargo nextest run --no-default-features --features cli,tar,gzip \
  --test append --test force --test gzip --test list --test magic --test pipeline --test shortcuts --test tar
```

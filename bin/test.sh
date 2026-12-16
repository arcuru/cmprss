#!/usr/bin/env bash
set -Eeuo pipefail

# In the Nix dev shell: just test full (all groups), or bin/test.sh gzip tar_gz
# (selected groups). The script uses its own checkout, even without direnv.
# Cargo resolves CARGO_TARGET_DIR as usual from that checkout. Test data lives
# under TMPDIR (or /tmp); set KEEP_TMP=1 to retain it for inspection.
groups=(gzip xz bzip2 zstd lz4 lzma brotli snappy tar zip 7z
  tar_gz tar_xz tar_bz2 tar_zst tar_lzma tar_br tar_lz4 tar_sz)

if [[ $# -eq 0 ]]; then
  set -- "${groups[@]}"
fi
for group in "$@"; do
  # Validate every argument before building or running any cases.
  valid=false
  for known in "${groups[@]}"; do
    if [[ $group == "$known" ]]; then
      valid=true
      break
    fi
  done
  if ! "$valid"; then
    printf 'Unknown group: %s\nUsage: %s [%s]\n' "$group" "$0" "${groups[*]}" >&2
    exit 2
  fi
done

current_case=setup
trap 'printf "FAIL %s (exit %s): %s\n" "$current_case" "$?" "$BASH_COMMAND" >&2' ERR

run_root=$(mktemp -d -- "${TMPDIR:-/tmp}/cmprss-interop.XXXXXX")
cleanup() {
  if [[ ${KEEP_TMP:-0} == 1 ]]; then
    printf 'Retained test data: %s\n' "$run_root" >&2
  else
    rm -rf -- "$run_root"
  fi
}
trap cleanup EXIT
trap 'exit 130' INT
trap 'exit 143' TERM
# Resolve a relative TMPDIR before changing directories.
absolute_root=$(realpath -- "$run_root")
run_root="$absolute_root"

# Use Cargo's artifact path rather than guessing where it put the binary.
current_case=build
CDPATH='' cd -- "$(dirname -- "${BASH_SOURCE[0]}")/.."
cmprss_bin=$(cargo build --release --bin cmprss --message-format=json-render-diagnostics |
  jq --slurp --exit-status --raw-output '[.[] | select(.reason == "compiler-artifact" and .target.name == "cmprss"
    and .executable != null) | .executable]
    | if length == 1 then .[0] else error("expected exactly one cmprss executable") end')
if [[ $cmprss_bin != /* || ! -f $cmprss_bin || ! -x $cmprss_bin ]]; then
  printf 'FAIL build: not an absolute executable path: %s\n' "$cmprss_bin" >&2
  exit 1
fi

current_case=fixtures
# One million bytes, with NUL and high bytes in every 1,000-byte block.
printf -v text '0123456789%.0s' {1..99}
for ((i = 0; i < 1000; i++)); do
  printf '%s\000\377\200\001\376\002\375\003\374\004' "$text"
done >"$run_root/file"

expected="$run_root/expected"
mkdir -p "$expected/indir/nested/empty"
for i in {1..10}; do
  printf 'entry %02d\000\377\200%-117s' "$i" '' >"$expected/indir/$i"
done
printf 'nested\000\377\200\n' >"$expected/indir/nested/file"

cmprss() {
  "$cmprss_bin" "$1" --ignore-pipes "${@:2}"
}

start_case() {
  current_case="$1"
  printf 'START %s\n' "$current_case"
  case_dir=$(mktemp -d -- "$run_root/$current_case.XXXXXX")
  cd -- "$case_dir"
}

pass_case() {
  printf 'PASS %s\n' "$current_case"
}

# Each stream checks both self decodes and both cross decodes. The reference
# decoder's argv is supplied by the codec case so its flags stay visible.
check_stream() {
  local codec="$1" ext="$2"
  shift 2
  stat -c 'SIZE %n %s bytes' "reference.$ext" "cmprss.$ext"
  "$@" "reference.$ext" >reference_self
  "$@" "cmprss.$ext" >reference_cross
  cmprss "$codec" --extract "cmprss.$ext" cmprss_self --progress=off
  cmprss "$codec" --extract "reference.$ext" cmprss_cross --progress=off
  local output
  for output in reference_self reference_cross cmprss_self cmprss_cross; do
    diff -q ../file "$output"
  done
  pass_case
}

test_gzip() {
  local level
  for level in 1 6 9; do
    start_case "gzip-$level"
    gzip -"$level" -c ../file >reference.gz
    cmprss gzip --level "$level" ../file cmprss.gz --progress=off
    check_stream gzip gz gzip -c -d
  done
}

test_xz() {
  local level
  for level in 0 1 6 9; do
    start_case "xz-$level"
    xz -"$level" --stdout ../file >reference.xz
    cmprss xz --level "$level" ../file cmprss.xz --progress=off
    check_stream xz xz xz --stdout --decompress
  done
}

test_bzip2() {
  local level
  for level in 1 6 9; do
    start_case "bzip2-$level"
    bzip2 -"$level" --stdout ../file >reference.bz2
    cmprss bzip2 --level "$level" ../file cmprss.bz2 --progress=off
    check_stream bzip2 bz2 bzip2 --stdout --decompress
  done
}

test_zstd() {
  local level
  for level in 1 3 6 9; do
    start_case "zstd-$level"
    zstd -"$level" -c ../file >reference.zst
    cmprss zstd --level "$level" ../file cmprss.zst --progress=off
    check_stream zstd zst zstd -d -c
  done
}

test_lz4() {
  start_case lz4
  lz4 -c ../file >reference.lz4
  cmprss lz4 ../file cmprss.lz4 --progress=off
  check_stream lz4 lz4 lz4 -d -c
}

test_lzma() {
  local level
  for level in 1 6 9; do
    start_case "lzma-$level"
    lzma --stdout -"$level" ../file >reference.lzma
    cmprss lzma --level "$level" ../file cmprss.lzma --progress=off
    check_stream lzma lzma lzma --stdout --decompress
  done
}

test_brotli() {
  local level
  for level in 1 6 11; do
    start_case "brotli-$level"
    brotli --quality="$level" --stdout ../file >reference.br
    cmprss brotli --level "$level" ../file cmprss.br --progress=off
    check_stream brotli br brotli --decompress --stdout
  done
}

# snzip defaults to the same framing format that cmprss uses for .sz.
test_snappy() {
  start_case snappy
  snzip -c ../file >reference.sz
  cmprss snappy ../file cmprss.sz --progress=off
  check_stream snappy sz snzip -d -c
}

start_archive() {
  start_case "$1"
  mkdir reference_cross cmprss_cross
  # Pack indir without accidentally archiving an absolute path or its parent.
  cd -- "$expected"
}

check_archive() {
  # Compare the whole extraction root, including any unexpected siblings.
  diff -qr --no-dereference "$expected" reference_cross
  diff -qr --no-dereference "$expected" cmprss_cross
  pass_case
}

test_zip() {
  start_archive zip
  zip -qr "$case_dir/reference.zip" indir
  cmprss zip indir "$case_dir/cmprss.zip"
  cd -- "$case_dir"
  unzip -q cmprss.zip -d reference_cross
  cmprss zip --extract reference.zip cmprss_cross
  check_archive
}

test_7z() {
  start_archive 7z
  7z a -bso0 -bsp0 "$case_dir/reference.7z" indir
  cmprss 7z indir "$case_dir/cmprss.7z"
  cd -- "$case_dir"
  7z x -bso0 -bsp0 -oreference_cross cmprss.7z
  cmprss 7z --extract reference.7z cmprss_cross
  check_archive
}

test_tar() {
  start_archive tar
  tar -cf "$case_dir/reference.tar" indir
  cmprss tar indir "$case_dir/cmprss.tar"
  cd -- "$case_dir"
  tar -xf cmprss.tar -C reference_cross
  cmprss tar --extract reference.tar cmprss_cross
  check_archive
}

# For tar pipelines, GNU tar is told which reference codec to use while
# cmprss infers the pipeline from the compound extension.
test_tar_archive() {
  local ext="$1"
  shift
  start_archive "$ext"
  tar "$@" -cf "$case_dir/reference.$ext" indir
  cmprss indir "$case_dir/cmprss.$ext"
  cd -- "$case_dir"
  tar "$@" -xf "cmprss.$ext" -C reference_cross
  cmprss --extract "reference.$ext" cmprss_cross
  check_archive
}

test_tar_gz() { test_tar_archive tar.gz -z; }
test_tar_xz() { test_tar_archive tar.xz -J; }
test_tar_bz2() { test_tar_archive tar.bz2 -j; }
test_tar_zst() { test_tar_archive tar.zst --zstd; }
test_tar_lzma() { test_tar_archive tar.lzma -I lzma; }
test_tar_br() { test_tar_archive tar.br -I brotli; }
test_tar_lz4() { test_tar_archive tar.lz4 -I lz4; }
test_tar_sz() { test_tar_archive tar.sz -I snzip; }

for group in "$@"; do
  test_"$group"
done

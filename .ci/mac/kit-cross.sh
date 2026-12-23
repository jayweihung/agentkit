#!/bin/bash
# kit-rs of CI_SHA for x86_64 Linux and x86_64 Windows, built on an Apple-silicon Mac, and the Windows tests' own runner
# (rs/tests/e2e: the Windows machine has no cargo). Left in CI_OUT with their sha256: kit-rs-linux-x86_64,
# kit-rs-windows-x86_64, kit-e2e-windows-x86_64.exe. What is built can't run here: CI runs it before a release takes it.
# The same commit gives the same bytes: the folders are out of the paths, no time stamp, no PDB. No dependencies.
# Rust is rustup's; Zig (it links the Linux one, against its stubs of glibc $GLIBC) is unpacked anew each time from PyPI's file and
# Microsoft's libraries, installed on the Mac by its administrator (a step can't fetch them: cargo-xwin's TLS asks trustd, which
# its sandbox refuses), are used only when every file is the one XWIN names: nothing left behind by another build gets in.
# /bin/bash 3.2
set -uo pipefail
cd "$(dirname "$0")/../.." || exit 1
fail() { echo "NOTE: $*"; exit 1; }
get() { curl -fsSL --retry 3 -m 900 -o "$1.part" "$2" && mv "$1.part" "$1" || fail "could not download $2"; }
sum() { shasum -a 256 "$1" | cut -c1-64; }
RUST=1.99.1 GLIBC=2.34 LIN=x86_64-unknown-linux-gnu WIN=x86_64-pc-windows-msvc
ZV=0.16.0 ZS=b61e5413c49508d9d62e5dcea543e3af491594154d74a00ff52f84ed508260cc
XWIN=d1135d3c0bf8582340278ea1a5bd2add7a6f39f9512effa2725e1dabb018aeb7   # Microsoft's CRT and SDK as cargo-xwin 0.24.2 unpacks them, links left out (xsum below)
export PATH=$HOME/.cargo/bin:$PATH RUSTUP_TOOLCHAIN=$RUST
[ "$(uname -sm)" = "Darwin arm64" ] || fail "only on an Apple-silicon Mac"
[ "$(git rev-parse HEAD)" = "$CI_SHA" ] && [ -z "$(git status --porcelain --untracked-files=no)" ] || fail "the tree is not $CI_SHA"
K=$HOME/.cache/mac-cross; mkdir -p "$K" && t=$(mktemp -d "${TMPDIR:-/tmp}/kit-cross.XXXXXX") || fail "no folder to work in"
trap 'rm -rf "$t"' EXIT
s=$SECONDS

R=${RUSTUP_HOME:-$HOME/.rustup}/toolchains/$RUST-aarch64-apple-darwin/lib/rustlib LLD=$R/aarch64-apple-darwin/bin/rust-lld
[ -d "$R/$LIN/lib" ] && [ -d "$R/$WIN/lib" ] && [ -x "$LLD" ] ||
  rustup toolchain install $RUST --profile minimal --target $LIN,$WIN --no-self-update >"$t/log" 2>&1 || fail "no Rust $RUST for Linux and Windows: $(tail -n 1 "$t/log")"

z=$K/ziglang-$ZV.whl
[ -f "$z" ] && [ "$(sum "$z")" = $ZS ] || get "$z" "https://files.pythonhosted.org/packages/cd/59/012f0c2800f7428b87bb16c5c78db7ef806efed274491998155955c02558/ziglang-$ZV-py3-none-macosx_12_0_arm64.whl"
[ "$(sum "$z")" = $ZS ] && /usr/bin/unzip -q "$z" -d "$t/z" && chmod 755 "$t/z/ziglang/zig" || fail "zig $ZV is not the pinned one"
printf '#!/bin/bash\nexec "%s" cc -target x86_64-linux-gnu.%s "$@"\n' "$t/z/ziglang/zig" $GLIBC > "$t/cc" && chmod 755 "$t/cc"

# names in lower case (the Mac's disk takes either)
xsum() { (cd "$1" && find crt sdk -type f -print0 | xargs -0 shasum -a 256 | tr 'A-Z' 'a-z' | LC_ALL=C sort | shasum -a 256 | cut -c1-64); }
x=${XWIN_DIR:-/usr/local/share/xwin-14.44.17.14-10.0.26100}
[ -d "$x/crt" ] || fail "this Mac has no Windows CRT and SDK ($x)"
n=$(xsum "$x"); [ "$n" = "$XWIN" ] || fail "$x is not the pinned one (${n:0:12})"

T=$PWD/rs/target
same="--remap-path-prefix=$PWD=/kitrs --remap-path-prefix=$HOME/.cargo=/kitrs/cargo-home"
lib="-Lnative=$x/crt/lib/x86_64 -Lnative=$x/sdk/lib/um/x86_64 -Lnative=$x/sdk/lib/ucrt/x86_64"
build() {   # <target> <cargo's arguments>: nothing of the account's environment gets in
  local g=$1; shift
  (cd rs && exec env -i HOME="$HOME" PATH="$PATH" LANG=C.UTF-8 TMPDIR="$t" RUSTUP_TOOLCHAIN=$RUST ${RUSTUP_HOME:+RUSTUP_HOME="$RUSTUP_HOME"} KIT_COMMIT="$CI_SHA" CARGO_TARGET_DIR="$T" ZIG_GLOBAL_CACHE_DIR="$t/zc" ZIG_LOCAL_CACHE_DIR="$t/zc" \
    CARGO_TARGET_X86_64_UNKNOWN_LINUX_GNU_LINKER="$t/cc" CARGO_TARGET_X86_64_UNKNOWN_LINUX_GNU_RUSTFLAGS="$same" \
    CARGO_TARGET_X86_64_PC_WINDOWS_MSVC_LINKER="$LLD" CARGO_TARGET_X86_64_PC_WINDOWS_MSVC_RUSTFLAGS="-C linker-flavor=lld-link $lib $same -C link-arg=/Brepro -C link-arg=/DEBUG:NONE" \
    nice -n 10 cargo "$@" --release --locked --offline -q --target "$g") >"$t/$g.log" 2>&1 || { grep -A 30 -m1 '^error' "$t/$g.log" | cut -c1-300; fail "$g did not build"; }
}
rm -rf "$T/$LIN" "$T/$WIN"
build $LIN build & a=$!
build $WIN build; b=$?; wait $a && [ $b = 0 ] || exit 1
build $WIN test --no-run --test e2e
set -- "$T/$WIN"/release/deps/e2e-*.exe; [ $# = 1 ] && [ -f "$1" ] || fail "not one test runner but $#"
l=$T/$LIN/release/kit-rs w=$T/$WIN/release/kit-rs.exe
case $(file -b "$l") in "ELF 64-bit LSB "*x86-64*) ;; *) fail "not a Linux x86_64 program" ;; esac
case $(file -b "$w") in PE32+*x86-64*) ;; *) fail "not a Windows x86_64 program" ;; esac
LC_ALL=C grep -aqF "$CI_SHA" "$l" && LC_ALL=C grep -aqF "$CI_SHA" "$w" || fail "what was built does not name $CI_SHA"
g=$(LC_ALL=C grep -aoE 'GLIBC_2\.[0-9]+' "$l" | cut -d. -f2 | sort -n | tail -n 1); [ -n "$g" ] && [ "$g" -le "${GLIBC#2.}" ] || fail "it asks for glibc 2.${g:-?}, more than $GLIBC"
cp "$l" "$CI_OUT/kit-rs-linux-x86_64" && cp "$w" "$CI_OUT/kit-rs-windows-x86_64" && cp "$1" "$CI_OUT/kit-e2e-windows-x86_64.exe" &&
  (cd "$CI_OUT" && shasum -a 256 kit-rs-linux-x86_64 kit-rs-windows-x86_64 kit-e2e-windows-x86_64.exe > sha256.txt) || fail "could not write CI_OUT"
echo "NOTE: kit-rs ${CI_SHA:0:7} for Linux (glibc 2.$g on) and Windows, $((SECONDS - s)) s; sha256 $(cut -c1-12 "$CI_OUT/sha256.txt" | head -n 2 | paste -sd' ' -)"

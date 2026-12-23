# Sourced by the steps that build kit-rs on the Mac, at the repo's root, after fail(): Rust $RUST from $C, a folder the Mac's administrator
# made, where no build can write. Nothing another build left behind gets in: HOME (cargo's folder with it) and rs/target are new each time.
RUST=1.99.1 C=${CI_TOOLS:-/usr/local/lib/ci-tools}
# have <"sha256  file" lines>: $C was made from these files. A new version: put there first, then named here
have() { local l; while read -r l; do grep -qxF "$l" "$C/SHA256SUMS" 2>/dev/null || fail "this Mac's $C has no ${l#*  }, or another one"; done <<<"$1"; }
have "23948a0a9c162fd2952defb3fb0462c44e8fcfd1a4ab8a274a1e1bdb2cf810a3  rustc-1.99.1-aarch64-apple-darwin.tar.xz
685e563d94db1f003ffa5f5831439eec02569b9950b69867953c8213269c1eaf  cargo-1.99.1-aarch64-apple-darwin.tar.xz
fe79d6ab5a0321de26463999d8c112b8ad3eafbcbcf822d66a2300b45dde1031  rust-std-1.99.1-aarch64-apple-darwin.tar.xz"
[ "$(git rev-parse HEAD)" = "$CI_SHA" ] && [ -z "$(git status --porcelain --untracked-files=no)" ] || fail "the tree is not $CI_SHA"
# cargo reads .cargo/config.toml here and in every folder above; this repo has none
d=$(pwd -P)/rs
while :; do
  for f in "$d/.cargo/config" "$d/.cargo/config.toml"; do
    if [ -e "$f" ] || [ -L "$f" ]; then fail "$f is not this commit's, and cargo would read it: remove it first"; fi
  done
  [ "$d" != / ] || break; d=$(dirname "$d")
done
t=$(mktemp -d "${TMPDIR:-/tmp}/kit-rs.XXXXXX") && mkdir "$t/home" || fail "no folder to work in"
trap 'rm -rf "$t"' EXIT
unset CARGO_HOME CARGO_TARGET_DIR RUSTUP_HOME RUSTUP_TOOLCHAIN
export HOME=$t/home PATH=$C/rust-$RUST/bin:/usr/bin:/bin:/usr/sbin:/sbin
rm -rf rs/target || fail "could not remove what was built before"

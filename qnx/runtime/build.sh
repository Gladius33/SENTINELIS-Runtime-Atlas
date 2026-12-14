#!/bin/sh
# Requires the owner's licensed QNX SDK and a Rust nightly with rust-src.
set -eu
cd "$(dirname "$0")/../.."
: "${QNX_HOST:?source the QNX SDK environment}"
: "${QNX_TARGET:?source the QNX SDK environment}"
# Preserve lexical aliases; never resolve SDK paths through a volume name with spaces.
for sdk_path in "$QNX_HOST" "$QNX_TARGET" "${QCC_CONF_PATH:-$QNX_HOST/etc/qcc}"; do
    case "$sdk_path" in
      *[[:space:]]*) echo "QNX SDK path contains whitespace: $sdk_path; source SDK through a whitespace-free alias" >&2; exit 2 ;;
    esac
done
test -x "$QNX_HOST/usr/bin/qcc"
QCC="$QNX_HOST/usr/bin/qcc"
command -v rustup >/dev/null
# QNX 8 target name changed in recent Rust; explicitly select a supported tuple.
TARGET=${AEGIS_QNX_RUST_TARGET:-x86_64-pc-qnx}
case "$TARGET" in x86_64-pc-qnx|x86_64-pc-nto-qnx800) QCC_VARIANT=gcc_ntox86_64 ;; aarch64-unknown-qnx|aarch64-unknown-nto-qnx800) QCC_VARIANT=gcc_ntoaarch64le ;; *) echo "Unsupported QNX 8 tuple" >&2;exit 2;; esac
rustc +nightly --version
cargo +nightly --version
"$QCC" -V 2>&1 || true
rustc +nightly --print target-list | grep -Fx "$TARGET" >/dev/null
unset CARGO_ENCODED_RUSTFLAGS
export RUSTFLAGS='--cfg curve25519_dalek_backend="serial"'
cargo +nightly build --locked -Z build-std=core,alloc --release --target "$TARGET" -p aegis-runtime-ffi
OUT="target/$TARGET/release"
"$QCC" -V"$QCC_VARIANT" -std=c11 -D_QNX_SOURCE -O2 -Wall -Wextra -Werror -I qnx/runtime qnx/runtime/server.c "$OUT/libaegis_runtime_ffi.a" -lsecpol -o "$OUT/aegis-server"
"$QCC" -V"$QCC_VARIANT" -std=c11 -D_QNX_SOURCE -O2 -Wall -Wextra -Werror -I qnx/runtime qnx/runtime/client.c -lsecpol -o "$OUT/aegis-client"
printf 'Native build output: %s\nAEGIS_NATIVE_OUTPUT=%s\n' "$OUT" "$OUT"

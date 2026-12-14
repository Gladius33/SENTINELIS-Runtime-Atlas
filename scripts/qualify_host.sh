#!/bin/sh
# Run from a clone on the selected mounted volume. No mount, format, sudo or guest mutation.
set -eu
[ "$#" -ge 1 ] && [ "$#" -le 2 ] || { echo "usage: $0 NEW_REPORT_DIRECTORY [--build-native]" >&2;exit 2; }
report=$1
case "$report" in /*) ;; *) report="$(pwd)/$report";; esac
native=${2:-}
[ -z "$native" ] || [ "$native" = "--build-native" ] || exit 2
cd "$(dirname "$0")/.."
umask 077
mkdir "$report"
# Missing tools or any failed check leaves an incomplete report, no successful marker.
unset CARGO_ENCODED_RUSTFLAGS CARGO_TARGET_DIR
export RUSTFLAGS='--cfg curve25519_dalek_backend="serial"'
export CARGO_BUILD_JOBS=${CARGO_BUILD_JOBS:-2}
git rev-parse HEAD > "$report/revision.txt"
git status --porcelain > "$report/worktree.txt"
[ ! -s "$report/worktree.txt" ] || { echo "Clean checkout required; inspect worktree.txt" >&2;exit 2; }
rustc -V > "$report/rustc.txt"
cargo -V > "$report/cargo.txt"
node -v > "$report/node.txt"
npm -v > "$report/npm.txt"
python3 --version > "$report/python.txt"
df -Pk . > "$report/storage.txt"
python3 scripts/check_boundary.py > "$report/boundary.txt"
python3 scripts/audit_history.py > "$report/history.txt"
cargo test --locked --workspace > "$report/rust-tests.txt" 2>&1
cargo test --locked --manifest-path modules/deadline-inspector/Cargo.toml > "$report/deadline-inspector-rust-tests.txt" 2>&1
node --test modules/deadline-inspector/tests/ui/*.test.js studio/chain-analysis.test.cjs studio/tests/*.test.mjs > "$report/deadline-inspector-ui-tests.txt" 2>&1
python3 -m unittest discover -s tests > "$report/python-tests.txt" 2>&1
python3 tests/deployment_e2e.py > "$report/deployment-tests.txt" 2>&1
python3 tests/native_oracle_test.py > "$report/oracle-tests.txt" 2>&1
python3 tests/rc_candidate_test.py > "$report/candidate-tests.txt" 2>&1
python3 tests/contract_e2e.py > "$report/contract-tests.txt" 2>&1
python3 tests/verification_metrics.py > "$report/model-metrics.txt"
cargo run --locked --release -p aegis-runtime --example benchmark > "$report/host-benchmark.json"
cargo build --locked --release -p aegis-runtime-ffi
python3 tests/runtime_abi.py > "$report/c-abi.txt"
(cd studio && npm ci --ignore-scripts --no-audit --no-fund && npm run build) > "$report/studio-build.txt" 2>&1
python3 scripts/dependency_review.py --output "$report/dependencies" > "$report/dependency-summary.txt"
if [ "$native" = "--build-native" ];then
  qcc -V > "$report/qcc.txt" 2>&1 || true
  sh qnx/runtime/build.sh > "$report/native-build.txt" 2>&1
  echo "SDK build completed; target execution not established" > "$report/native-build-status.txt"
else
  echo "Not requested" > "$report/native-build-status.txt"
fi
printf 'HOST CHECKS COMPLETED; advisory report and native gates require review\n' > "$report/HOST-CHECKS-COMPLETE.txt"
printf 'Reports: %s\n' "$report"

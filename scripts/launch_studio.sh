#!/bin/sh
set -eu
cd "$(dirname "$0")/.."
if [ "${1:-}" = "--offline" ]; then
    shift
    [ -x target/debug/aegis-core ] && [ -f studio/dist/index.html ] || {
        echo "Offline launch requires previously built Studio and Rust core." >&2
        exit 2
    }
    # A previous build may still contain the retired UI. Require a rebuild.
    grep -Fq '<title>SENTINELIS Runtime Atlas</title>' studio/dist/index.html || {
        echo "Stale Studio build; run sh scripts/launch_studio.sh without --offline." >&2
        exit 2
    }
else
    cargo build --locked -p aegis-core
    (cd studio && npm ci --ignore-scripts --no-audit --no-fund && npm run build)
fi
exec python3 scripts/studio_server.py "$@"

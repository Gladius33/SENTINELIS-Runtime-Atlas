#!/bin/sh
# Read-only custom audit for the disposable factory lab. No control actions.
set -eu
[ "$(uname -s)" = QNX ] || exit 2
case "$(uname -r)" in 8|8.*) ;; *) exit 2;; esac
lab="$HOME/.aegis-factory-lab"
test -f "$lab/manifest" || { echo "Factory manifest unavailable"; exit 3; }
echo "=== DECLARED LAB INVENTORY ==="
awk -F'|' 'NR>1 {n++;k[$3]++;if($8=="Ethernet"||$8=="PROFINET")ip++} END {for(i in k)print i,k[i];print "records",n;print "declared IP endpoints",ip}' "$lab/manifest"
echo "=== FIRST LIVE SAMPLES ==="
for f in "$lab"/*.live; do [ -f "$f" ] && cat "$f"; done
sleep 6
echo "=== SECOND LIVE SAMPLES ==="
for f in "$lab"/*.live; do [ -f "$f" ] && cat "$f"; done
echo "=== QNX PROCESSES ==="
pidin -F '%a %N'
echo "=== QNX NETWORK INTERFACES ==="
ifconfig -a
echo "=== LOOPBACK LISTENERS (OBSERVED, IF AVAILABLE) ==="
if command -v netstat >/dev/null 2>&1; then
 netstat -an
else
 echo "netstat unavailable; socket state not verified"
fi
echo "Read-only audit complete; reported synthetic values are not physical measurements."

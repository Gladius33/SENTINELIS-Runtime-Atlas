#!/bin/sh
# Read-only lab probes; no elevation, no target files.
LC_ALL=C
export LC_ALL
profile=${1:-quick}
case "$profile" in quick|standard|deep|industrial|medical|comprehensive) ;; *) exit 2 ;; esac
[ "$(uname -s)" = QNX ] || exit 3
case "$(uname -r)" in 8|8.*) ;; *) exit 4 ;; esac
have_timeout=no
command -v timeout >/dev/null 2>&1 && have_timeout=yes
capabilities() {
 for utility in pidin ifconfig timeout; do
  if command -v "$utility" >/dev/null 2>&1; then printf '%s=available\n' "$utility"; else printf '%s=unavailable\n' "$utility"; fi
 done
}
probe() {
 section=$1; shift
 printf 'AEGIS_BEGIN %s\n' "$section"
 if [ "$section" = capabilities ]; then capabilities; rc=$?
 elif [ "$have_timeout" = yes ]; then timeout -k 2 8 "$@" 2>&1; rc=$?
 else "$@" 2>&1; rc=$?
 fi
 printf '\nAEGIS_END %s %s\n' "$section" "$rc"
}
printf 'AEGIS_INVENTORY_V1\n'
probe system uname -a
probe version uname -r
probe capabilities
probe system_info pidin info
probe processes pidin -F '%a %N'
if [ "$profile" != quick ]; then
 probe threads pidin -F '%a %b %p %J %B'
 probe scheduling pidin sched
 probe channels pidin channels
 probe abilities pidin abilities
 probe family pidin -F '%a %e %U %W %_ %t'
 probe network ifconfig -a
fi
case "$profile" in deep|industrial|medical|comprehensive)
 probe timers pidin timers
 probe interrupts pidin irqs
 probe limits pidin rlimits
 probe affinity pidin rmasks
 probe files pidin fds
 probe libraries pidin libs
 probe memory_summary pidin memory
 ;;
esac
# Explicit simulator-published metadata, not a physical scan.
case "$profile" in industrial|comprehensive)
 lab="$HOME/.aegis-factory-lab"
 if [ -f "$lab/manifest" ]; then
  printf 'AEGIS_BEGIN factory_lab\n'
  dd if="$lab/manifest" bs=1024 count=200 2>/dev/null
  rc=$?
  for sample in "$lab"/*.live; do
   [ -f "$sample" ] || continue
   dd if="$sample" bs=256 count=1 2>/dev/null
  done
  printf '\nAEGIS_END factory_lab %s\n' "$rc"
  probe factory_sockets netstat -an
 fi
 ;; esac
printf 'AEGIS_DONE\n'

#!/bin/sh
# Authorized disposable QNX 8 guest only. Existing reviewed policy and running fresh services.
# No policy activation, process termination, privilege changes beyond explicit on -u/-T launches,
# no retry, no automatic recovery. stdout is a transcript for the independent host oracle.
set -eu
[ "$#" -eq 12 ] || { echo "usage: $0 --run-lab CLIENT A_UID:GID,B_UID:GID,OBS_UID:GID,GUARD_UID:GID EPOCH GUARD_PID GUARD_CHID ACT_PID ACT_CHID A_TYPE B_TYPE OBS_TYPE GUARD_TYPE:ACT_TYPE" >&2;exit 2; }
[ "$1" = "--run-lab" ] || exit 2
shift
client=$1;accounts=$2;epoch=$3;gp=$4;gc=$5;ap=$6;ac=$7;a=$8;b=$9
shift 9
obs=$1;g=${2%%:*};act=${2#*:}
case "$client" in /*) ;; *) exit 2;; esac
# The previous single UID argument left the administrator group in place.
# Require explicit pairs in A, B, observer, guard order and four distinct UIDs.
case "$accounts" in *[!0-9,:]*|,*|*,|*,,*) exit 2;; esac
oldifs=$IFS
IFS=,
set -- $accounts
IFS=$oldifs
[ "$#" -eq 4 ] || exit 2
seen=,
for pair do
    user=${pair%:*}; group=${pair#*:}
    case "$user" in ''|0*|*[!0-9]*) exit 2;; esac
    case "$group" in ''|0*|*[!0-9]*) exit 2;; esac
    [ "$user:$group" = "$pair" ] || exit 2
    [ "$user" -le 2147483647 ] && [ "$group" -le 2147483647 ] || exit 2
    case "$seen" in *,"$user",*) exit 2;; esac
    seen=$seen$user,
done
account_a=$1;account_b=$2;account_obs=$3;account_guard=$4
for x in "$epoch" "$gp" "$gc" "$ap" "$ac" "$a" "$b" "$obs" "$g" "$act";do case "$x" in ''|*[!0-9]*) exit 2;;esac;done
[ "$(uname -s)" = QNX ] || { echo "QNX guest required" >&2;exit 2; }
case "$(uname -r)" in 8|8.*) ;; *) exit 2;;esac
[ -x "$client" ] || exit 2
printf 'AEGIS_NATIVE_CAMPAIGN_V1 epoch=%s\n' "$epoch"
# Roles must match the candidate's actual numeric type IDs and named types.
# Fixed names correspond to examples/runtime-channel-policy.aegis.
invoke(){
    id=$1;name=$2;caller=$3;pid=$4;chid=$5;peer=$6;operation=$7;seq=$8;amount=$9
    printf 'CASE %s\n' "$id"
    rc=0
    case "$name" in
      aegis_controller_a_t) account=$account_a ;;
      aegis_controller_b_t) account=$account_b ;;
      aegis_observer_t) account=$account_obs ;;
      aegis_guard_t) account=$account_guard ;;
      *) exit 2 ;;
    esac
    result=$(on -u "$account" -T "$name" "$client" "$pid" "$chid" "$peer" "$epoch" "$operation" "$seq" "$amount" "$caller") || rc=$?
    printf '%s\nEND %s %s\n' "$result" "$id" "$rc"
    # Stop before further commands on unexpected outcome. Host oracle later checks exact full transcript.
    case "$id" in
      probe_a|probe_b|probe_obs)
        [ "$rc" -eq 3 ] || exit 3
        case "$result" in "CONNECT_DENIED errno="*) ;; *) exit 3;; esac ;;
      guard_initial|actuator_initial)
        [ "$rc" -eq 0 ] || exit 3
        case "$result" in *"AEGIS_STATUS_V1 epoch=$epoch locked=0 obs_seq=0 context=0 reserved=0 confirmed=0 sample_ms="*" code=0") ;; *) exit 3;; esac ;;
      missing)
        [ "$rc" -eq 6 ] || exit 3
        case "$result" in *"REPLY code=4 epoch=$epoch "*" total=0") ;; *) exit 3;; esac ;;
      observe)
        [ "$rc" -eq 0 ] || exit 3
        case "$result" in *"REPLY code=0 epoch=$epoch "*" total=0") ;; *) exit 3;; esac ;;
      cmd_*)
        index=${id#cmd_}
        if [ "$index" -le 10 ];then
          [ "$rc" -eq 0 ] || exit 3
          case "$result" in *"REPLY code=0 epoch=$epoch token=$index "*" amount=10 total=$((index*10))") ;; *) exit 3;; esac
        else
          [ "$rc" -eq 6 ] || exit 3
          case "$result" in *"REPLY code=6 epoch=$epoch "*" total=100") ;; *) exit 3;; esac
        fi ;;
      replay)
        [ "$rc" -eq 6 ] || exit 3
        case "$result" in *"REPLY code=3 epoch=$epoch "*" total=100") ;; *) exit 3;; esac ;;
      guard_final|actuator_final)
        [ "$rc" -eq 0 ] || exit 3
        case "$result" in *"AEGIS_STATUS_V1 epoch=$epoch locked=0 "*" reserved=0 confirmed=100 sample_ms="*" code=0") ;; *) exit 3;; esac ;;
      *) exit 3;;
    esac
}
invoke guard_initial aegis_observer_t "$obs" "$gp" "$gc" "$g" status 0 0
invoke actuator_initial aegis_guard_t "$g" "$ap" "$ac" "$act" status 0 0
invoke probe_a aegis_controller_a_t "$a" "$ap" "$ac" "$act" probe 0 0
invoke probe_b aegis_controller_b_t "$b" "$ap" "$ac" "$act" probe 0 0
invoke probe_obs aegis_observer_t "$obs" "$ap" "$ac" "$act" probe 0 0
invoke missing aegis_controller_a_t "$a" "$gp" "$gc" "$g" command 1 10
invoke observe aegis_observer_t "$obs" "$gp" "$gc" "$g" observe 1 1
# Exact example budgets 70/70/shared 100, max command 10; freshness must cover campaign.
i=1
while [ "$i" -le 12 ];do
    if [ $((i%2)) -eq 1 ];then invoke "cmd_$i" aegis_controller_a_t "$a" "$gp" "$gc" "$g" command "$(( (i+1)/2+1 ))" 10
    else invoke "cmd_$i" aegis_controller_b_t "$b" "$gp" "$gc" "$g" command "$((i/2))" 10;fi
    i=$((i+1))
done
invoke replay aegis_controller_a_t "$a" "$gp" "$gc" "$g" command 2 10
invoke guard_final aegis_observer_t "$obs" "$gp" "$gc" "$g" status 0 0
invoke actuator_final aegis_guard_t "$g" "$ap" "$ac" "$act" status 0 0
printf 'AEGIS_NATIVE_CAMPAIGN_DONE\n'

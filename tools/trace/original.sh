#!/bin/sh
# Runs an original game under Wine with the agent and writes its trace.
# Takes the agent's options (tools/trace/agent, docs/trace.md) with Linux
# paths; they are turned into Wine paths here.
#
#   tools/trace/original.sh --exe /g/bs/ButterflySeeker.exe --spec bs.json \
#       --out orig.json --speed 8 --ctrl --plan bs-plan.json --seconds 600
#
# Run tools/trace/wine-setup.sh once first.
set -eu
here=$(cd "$(dirname "$0")" && pwd)
prefix=${WINEPREFIX:-/tmp/claude-0/wp}
display=${DISPLAY:-:78}
agent="$here/agent/target/i686-pc-windows-gnu/release/silky-agent.exe"
[ -f "$agent" ] || { echo "original.sh: build the agent first (tools/trace/wine-setup.sh)" >&2; exit 2; }

run() { env -i HOME="$HOME" PATH=/usr/bin:/bin DISPLAY="$display" WINEPREFIX="$prefix" WINEDEBUG=-all \
    LANG=ja_JP.UTF-8 LC_ALL=ja_JP.UTF-8 "$@"; }
winpath() { run winepath -w "$(realpath -m "$1")"; }

n=$#
i=0
while [ $i -lt $n ]; do
    a=$1
    shift
    i=$((i + 1))
    case $a in
    --exe | --cwd | --spec | --plan | --out | --shots | --live)
        [ $i -lt $n ] || { echo "original.sh: $a needs a value" >&2; exit 2; }
        v=$1
        shift
        i=$((i + 1))
        [ "$a" = --shots ] && mkdir -p "$v"
        set -- "$@" "$a" "$(winpath "$v")"
        ;;
    *) set -- "$@" "$a" ;;
    esac
done
# Wine's own chatter (ALSA, fixme lines) is dropped; the agent's summary stays.
run wine "$agent" "$@" 2>&1 | grep -v -e '^ALSA lib' -e ':fixme:' -e 'MIDIMAP' || true

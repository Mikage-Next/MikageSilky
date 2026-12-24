#!/bin/sh
# Sets up Wine, a virtual screen and the agent for tracing original games
# (docs/trace.md). Safe to run again: each step is skipped once done.
#
#   tools/trace/wine-setup.sh            # everything
#   SKIP_APT=1 tools/trace/wine-setup.sh # packages already there
#
# Environment: WINEPREFIX (default /tmp/claude-0/wp), DISPLAY (default :78).
set -eu
here=$(cd "$(dirname "$0")" && pwd)
prefix=${WINEPREFIX:-/tmp/claude-0/wp}
display=${DISPLAY:-:78}
say() { printf '%s\n' "wine-setup: $*"; }

if [ -z "${SKIP_APT:-}" ] && ! command -v wine >/dev/null 2>&1; then
    say "installing packages"
    dpkg --add-architecture i386
    apt-get update -qq
    DEBIAN_FRONTEND=noninteractive apt-get install -y -qq \
        wine wine32:i386 wine64 xvfb xdotool imagemagick mingw-w64 locales \
        fonts-ipafont-gothic gstreamer1.0-plugins-good:i386 \
        gstreamer1.0-plugins-bad:i386 gstreamer1.0-plugins-ugly:i386 \
        gstreamer1.0-libav:i386 >/dev/null
fi
locale -a 2>/dev/null | grep -qi '^ja_JP.utf8$' || { locale-gen ja_JP.UTF-8 >/dev/null 2>&1 || true; }

# No sound card: a null ALSA device keeps DirectSound from failing.
[ -f "$HOME/.asoundrc" ] || printf 'pcm.!default { type null }\nctl.!default { type hw card 0 }\n' >"$HOME/.asoundrc"

# The socket of a server that was killed stays behind, so ask its process.
n=${display#:}
screen_up() { pid=$(cat "/tmp/.X$n-lock" 2>/dev/null) && kill -0 $pid 2>/dev/null; }
if ! screen_up; then
    say "starting Xvfb on $display"
    rm -f "/tmp/.X11-unix/X$n" "/tmp/.X$n-lock"
    (setsid Xvfb "$display" -screen 0 1600x1200x24 >/dev/null 2>&1 &)
    sleep 1
fi

run() { env -i HOME="$HOME" PATH=/usr/bin:/bin DISPLAY="$display" WINEPREFIX="$prefix" WINEDEBUG=-all \
    LANG=ja_JP.UTF-8 LC_ALL=ja_JP.UTF-8 "$@"; }

if [ ! -f "$prefix/system.reg" ]; then
    say "creating the Wine prefix $prefix"
    run wineboot -i >/dev/null 2>&1
    # A crash ends the program instead of opening the debugger window.
    run wine reg add 'HKLM\Software\Microsoft\Windows NT\CurrentVersion\AeDebug' /v Debugger /d '' /f >/dev/null 2>&1
    # Japanese UI fonts: map the names games ask for to IPAGothic.
    reg=$(mktemp --suffix=.reg)
    {
        printf 'Windows Registry Editor Version 5.00\r\n\r\n[HKEY_CURRENT_USER\\Software\\Wine\\Fonts\\Replacements]\r\n'
        for n in "MS Gothic" "MS PGothic" "MS UI Gothic" "MS Shell Dlg" "MS Shell Dlg 2" \
            "ＭＳ ゴシック" "ＭＳ Ｐゴシック" "Meiryo" "メイリオ"; do
            printf '"%s"="IPAGothic"\r\n' "$n"
        done
    } | iconv -f utf-8 -t utf-16 >"$reg"
    run wine regedit /S "$(run winepath -w "$reg")" >/dev/null 2>&1
    rm -f "$reg"
fi

out="$here/agent/target/i686-pc-windows-gnu/release"
if [ ! -f "$out/silky-agent.exe" ] || [ -n "$(find "$here/agent/src" -newer "$out/silky-agent.exe" -name '*.rs')" ]; then
    say "building the agent"
    rustup target list --installed 2>/dev/null | grep -q i686-pc-windows-gnu || rustup target add i686-pc-windows-gnu >/dev/null
    (cd "$here/agent" && cargo build --release -q)
fi
say "ready (prefix $prefix, display $display, agent $out)"

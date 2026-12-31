#!/bin/bash
# Tries the AppImage on another Linux, in a container that is thrown away afterwards:
#
#   packaging/appimage/try.sh packages/previewplusplus-x86_64.AppImage docker.io/library/archlinux:latest
#
# It opens documents like a user would, and says what the app has made of them. A picture of its window is in
# `packages`, if ImageMagick is there to make one.
set -euo pipefail
cd "$(dirname "$0")/../.."

if [ "${1:-}" != inside ]; then
    file="$(realpath "$1")" image="$2"
    name="$(echo "${image#docker.io/}" | tr -c 'a-z0-9.\n' '-')"
    looks="$(mktemp -d)"
    # An AppImage mounts itself, which containers normally may not.
    docker run --rm --network "${NETWORK:-bridge}" --device /dev/fuse --cap-add SYS_ADMIN --security-opt apparmor=unconfined \
        --volume "$file:/opt/given.AppImage:ro" --volume "$PWD/packaging:/source/packaging:ro" \
        --volume "$looks:/looks" "$image" bash /source/packaging/appimage/try.sh inside
    if command -v convert > /dev/null; then
        convert "xwd:$looks/Xvfb_screen0" "packages/appimage-$name.png"
        colors="$(identify -format %k "packages/appimage-$name.png")"
        # An empty window has one or two.
        [ "$colors" -gt 100 ] || { echo "Failed: the window is empty, it has $colors colors"; exit 1; }
        echo "ok   the window shows something, in $colors colors"
    fi
    exit
fi

. /etc/os-release
echo "== $PRETTY_NAME"

# What every desktop has, and containers do not.
if command -v apt-get; then
    apt-get update && DEBIAN_FRONTEND=noninteractive apt-get install -y --no-install-recommends \
        curl dbus desktop-file-utils fuse3 libegl1 libgbm1 libgl1 libharfbuzz0b libfontconfig1 libx11-xcb1 \
        libxkbcommon0 libwayland-client0 fonts-dejavu-core xvfb
elif command -v dnf; then
    dnf install -y --setopt=install_weak_deps=False \
        curl dbus-daemon desktop-file-utils fuse3 mesa-libEGL mesa-libGL mesa-libgbm harfbuzz fontconfig libX11-xcb \
        libxkbcommon libwayland-client dejavu-sans-fonts xorg-x11-server-Xvfb
elif command -v pacman; then
    pacman -Syu --noconfirm --needed \
        curl dbus desktop-file-utils fuse3 mesa libglvnd harfbuzz fontconfig libx11 libxkbcommon wayland ttf-dejavu \
        xorg-server-xvfb
elif command -v zypper; then
    zypper --non-interactive install --no-recommends \
        curl dbus-1-daemon desktop-file-utils fuse3 Mesa-libEGL1 Mesa-libGL1 libgbm1 libharfbuzz0 fontconfig \
        libX11-xcb1 libxkbcommon0 libwayland-client0 dejavu-fonts xorg-x11-server-Xvfb
fi > /tmp/install.log 2>&1 || { tail -20 /tmp/install.log; exit 1; }

export HOME=/tmp/home PREVIEWPLUSPLUS_DATA=/tmp/home/data DISPLAY=:7
# A folder like that of a user, with a space in its name.
app="$HOME/My Apps/previewplusplus-x86_64.AppImage"
mkdir -p "$HOME/My Apps" "$HOME/notes" "$HOME/bin"
cp /opt/given.AppImage "$app"
ln -s "$app" "$HOME/bin/ppp"

check() {
    local what="$1"
    shift
    if "$@"; then echo "ok   $what"; else echo "Failed: $what"; exit 1; fi
}

# What the running app answers.
ask() {
    local port token
    port="$(sed 's/.*"port": *\([0-9]*\).*/\1/' "$PREVIEWPLUSPLUS_DATA/running.json")"
    token="$(sed 's/.*"token": *"\([^"]*\)".*/\1/' "$PREVIEWPLUSPLUS_DATA/running.json")"
    curl --silent --fail --header "Authorization: Bearer $token" --header 'Content-Type: application/json' \
        "http://127.0.0.1:$port/api/$1" "${@:2}"
}

wait_until() {
    local what="$1" second
    shift
    for second in $(seq 60); do
        if "$@" 2> /dev/null; then echo "ok   $what (after $second s)"; return; fi
        sleep 1
    done
    echo "Failed: $what"
    cat /tmp/app.log
    exit 1
}

shows() { ask recents | grep --quiet --fixed-strings "$1"; }

check "it starts" "$app" --version
check "it is ppp when it is called like that" sh -c "'$HOME/bin/ppp' --version | grep --quiet '^ppp '"
printf '# Lecture\n\nThe area is $\\pi r^2$.\n\n- [ ] Read chapter 2\n' > "$HOME/notes/Lecture.md"
printf 'def hello(name):\n    print(f"Hello {name}")\n' > "$HOME/notes/hello.py"
cd "$HOME/notes"
check "ppp finds words" sh -c "'$HOME/bin/ppp' search chapter . | grep --quiet '\"line\": *5'"

Xvfb "$DISPLAY" -screen 0 1280x800x24 -fbdir /looks > /dev/null 2>&1 &
sleep 2
export "$(dbus-daemon --session --fork --print-address | sed 's/^/DBUS_SESSION_BUS_ADDRESS=/')"
# The page itself tells what is open, so this only holds once the web view works. The paths are ones from here.
# First as if the graphics card had not worked with this version.
mkdir -p "$PREVIEWPLUSPLUS_DATA"
"$app" --version | sed 's/.* //' | tr -d '\n' > "$PREVIEWPLUSPLUS_DATA/graphics.txt"
"$app" Lecture.md > /tmp/app.log 2>&1 &
wait_until "the window shows a note without a graphics card" shows Lecture.md
kill $!
wait $! || true
rm -r "$PREVIEWPLUSPLUS_DATA"
"$app" Lecture.md > /tmp/app.log 2>&1 &
wait_until "the window shows a note" shows Lecture.md
"$HOME/bin/ppp" hello.py
wait_until "the running app takes over the next file" shows hello.py
check "it gets into the menu" ask menu --request PUT --data true
# As in the settings of a workspace.
place="$(ask workspaces --data "{\"root\": \"$HOME/notes\"}" | grep -o '"id": *"[^"]*"' | head -1 | cut -d '"' -f 4)"
ask settings | sed "s/\"icon_workspaces\": *\[\]/\"icon_workspaces\": [\"$place\"]/" > /tmp/settings.json
check "a workspace gets into the menu of its icon" ask settings --request PUT --data @/tmp/settings.json
check "the entry has it" grep --quiet "open-workspace?id=$place" \
    "$HOME/.local/share/applications/com.previewplusplus.app.desktop"
check "the entry is in order" desktop-file-validate "$HOME/.local/share/applications/com.previewplusplus.app.desktop"
check "“Open With” knows it" grep --quiet 'text/markdown=.*com.previewplusplus' "$HOME/.local/share/applications/mimeinfo.cache"
check "ppp is where the terminal finds it" sh -c "'$HOME/.local/bin/ppp' --version > /dev/null"
sleep 4
chmod a+r /looks/*
kill $!
sed 's/^/     it said: /' /tmp/app.log

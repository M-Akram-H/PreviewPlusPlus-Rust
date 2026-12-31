#!/bin/bash
# Puts the app and what it needs from the system into one file:
#
#   bundle.sh <folder with the programs> <start of the AppImage> <folder for the result>
#
# It has to run on the system the programs were built on, see the Dockerfile next to it.
set -euo pipefail
cd "$(dirname "$0")/../.."

programs="$1" runtime="$2" result="$3"
arch="$(uname -m)"
system="/usr/lib/$arch-linux-gnu"
root="$(mktemp -d)/AppDir"
libraries="$root$system"

# These stay with the system the app runs on. Drivers for graphics cards load them as well, and need them at
# least as new as they are there. Every desktop has them.
from_system='^(ld-linux.*|lib(c|m|dl|rt|pthread|resolv|util|anl|stdc\+\+|gcc_s'
from_system+='|GL|EGL|GLX|GLdispatch|gbm|drm|X11|X11-xcb|xcb|wayland-client|xkbcommon'
from_system+='|fontconfig|freetype|harfbuzz|expat|z))\.so'

# The libraries that a file needs, as the system finds them.
needed_by() {
    ldd "$1" | awk '$2 == "=>" && $3 ~ /^\// { print $3 }'
}

# Copies a file to the same place in the AppImage, and then all libraries it needs.
add() {
    local file="$1" target="$root$1" library
    [ -e "$target" ] && return
    install -D --mode="$(stat -Lc %a "$file")" "$file" "$target"
    added+=("$file")
    while read -r library; do
        [[ "$(basename "$library")" =~ $from_system ]] || add "/usr/lib/${library#*/lib/}"
    done < <(needed_by "$file")
}

added=()
install -D --mode=755 --target-directory="$root/usr/bin" "$programs/previewplusplus" "$programs/ppp"
for program in "$root"/usr/bin/*; do
    while read -r library; do
        [[ "$(basename "$library")" =~ $from_system ]] || add "/usr/lib/${library#*/lib/}"
    done < <(needed_by "$program")
done
# What the libraries load only when the app runs: the processes of the web view, ways to type Chinese and the
# like, ways to print, pictures of buttons, and the settings of GNOME.
for file in "$system"/webkit2gtk-4.1/WebKit*Process "$system"/webkit2gtk-4.1/injected-bundle/*.so \
    "$system"/gtk-3.0/3.0.0/immodules/*.so "$system"/gtk-3.0/3.0.0/printbackends/*.so \
    "$system"/gdk-pixbuf-2.0/2.10.0/loaders/libpixbufloader-svg.so "$system"/gio/modules/libdconfsettings.so; do
    add "$file"
done
# Sound and videos in notes, and the microphone. Each of these can do one thing: read a kind of file, understand
# a format, or talk to the system.
for part in coreelements typefindfunctions playback app autodetect pulseaudio \
    audioconvert audioresample audiomixer audiofx interleave volume videoconvert videoscale \
    ogg matroska isomp4 wavparse id3demux audioparsers opusparse videoparsersbad \
    opus vorbis flac mpg123 faad vpx openh264 debugutilsbad subenc; do
    add "$system/gstreamer-1.0/libgst$part.so"
done
add "$system/gstreamer1.0/gstreamer-1.0/gst-plugin-scanner"
"$system/libgtk-3-0/gtk-query-immodules-3.0" > "$libraries/gtk-3.0/3.0.0/immodules.cache"
"$system/gdk-pixbuf-2.0/gdk-pixbuf-query-loaders" "$system"/gdk-pixbuf-2.0/2.10.0/loaders/libpixbufloader-svg.so \
    > "$libraries/gdk-pixbuf-2.0/2.10.0/loaders.cache"
schemas="$root/usr/share/glib-2.0/schemas"
install -D --mode=644 --target-directory="$schemas" /usr/share/glib-2.0/schemas/org.gtk.Settings.*.xml
glib-compile-schemas --strict "$schemas"
rm "$schemas"/*.xml

# Every file finds the libraries next to it. No variable has to tell it, which other programs would inherit.
while IFS= read -r -d '' file; do
    place="\$ORIGIN/$(realpath --relative-to="$(dirname "$file")" "$libraries")"
    patchelf --set-rpath "$place:$place/pulseaudio" "$file"
done < <(find "$root/usr/bin" "$libraries" -type f ! -name '*.cache' -print0)
# The same for what they load by its full name, such as the processes of the web view. Nobody knows where the
# AppImage will be, but the app goes to its folder `usr` first (`crates/desktop/src/appimage`). Both names
# are equally long, so nothing in the files moves.
grep --recursive --files-with-matches --null --fixed-strings "$system" "$libraries" \
    | LC_ALL=C xargs -0 sed --in-place "s|$system|././/lib/$arch-linux-gnu|g"

# What GStreamer has found out about its parts is kept for the next time. The system's own GStreamer has other parts,
# so both would forget what the other one knows.
LC_ALL=C sed --in-place 's|registry\.x86_64\.bin|previewplusplus.bin|g' "$libraries/libgstreamer-1.0.so.0"
grep --quiet --text previewplusplus.bin "$libraries/libgstreamer-1.0.so.0"

# Not every desktop has libGLESv2, and one from here does not fit to newer drivers. But all have libGL, with the
# same functions and more.
LC_ALL=C sed --in-place 's|libGLESv2\.so\.2|libGL.so.1\x00\x00\x00\x00|g' "$libraries/libepoxy.so.0"
grep --quiet --text libGL.so.1 "$libraries/libepoxy.so.0"

# What the system's menus and other programs look at.
install -D --mode=644 packaging/fedora/com.previewplusplus.app.desktop \
    "$root/usr/share/applications/com.previewplusplus.app.desktop"
desktop-file-validate "$root/usr/share/applications/com.previewplusplus.app.desktop"
install -D --mode=644 crates/ui/public/icon.png "$root/usr/share/icons/hicolor/512x512/apps/previewplusplus.png"
ln -s usr/share/applications/com.previewplusplus.app.desktop usr/share/icons/hicolor/512x512/apps/previewplusplus.png \
    "$root"
ln -s previewplusplus.png "$root/.DirIcon"
install --mode=755 packaging/appimage/AppRun "$root/AppRun"

# Every library comes with its license.
licenses="$root/usr/share/doc"
install -D --mode=644 --target-directory="$licenses/previewplusplus" LICENSE NOTICE.txt THIRD-PARTY-LICENSES.txt
for file in "${added[@]}"; do
    dpkg --search "$file" "$(realpath "$file")" 2> /dev/null || true
done | sed 's/:.*//' | sort --unique | while read -r package; do
    install -D --mode=644 "/usr/share/doc/$package/copyright" "$licenses/$package/copyright"
done

mkdir -p "$result"
image="$result/previewplusplus-$arch.AppImage"
mksquashfs "$root" "$root.squashfs" -root-owned -noappend -quiet -no-progress -comp zstd -Xcompression-level 19
cat "$runtime" "$root.squashfs" > "$image"
chmod 755 "$image"

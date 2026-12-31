Name:           previewplusplus
Version:        0.8.0
Release:        1%{?dist}
Summary:        Read and annotate PDFs, and write linked notes next to them
# Ours first, then those of the libraries. Their texts are in THIRD-PARTY-LICENSES.txt.
License:        GPL-3.0-or-later AND Apache-2.0 AND BSD-3-Clause AND BSL-1.0 AND CC0-1.0 AND ISC AND MIT AND MPL-2.0 AND Unicode-3.0 AND Zlib
Source0:        %{name}-%{version}.tar.gz

BuildRequires:  cargo
BuildRequires:  desktop-file-utils
BuildRequires:  gcc
BuildRequires:  pkgconfig(webkit2gtk-4.1)
BuildRequires:  rust >= 1.92
BuildRequires:  rust-std-static-wasm32-unknown-unknown

# Reads scanned pages. The app works without it.
Recommends:     tesseract
Recommends:     tesseract-langpack-eng
# Reads HEIC pictures. Those of phones also need libheif-freeworld from RPM Fusion.
Recommends:     libheif-tools
# Play sound and videos in notes, and record.
Recommends:     gstreamer1-plugins-base
Recommends:     gstreamer1-plugins-good
Recommends:     gstreamer1-plugins-bad-free
Recommends:     gstreamer1-plugin-openh264
# Asks for the password when the app updates itself.
Recommends:     polkit

# Cargo strips the programs already, so there is nothing to put into a debug package.
%global debug_package %{nil}

%description
Preview++ opens a folder of PDFs, Markdown notes, EPUB books and pictures as one workspace.
It highlights and annotates PDFs, writes notes with maths and diagrams, links documents with
each other and finds text in all of them. Everything stays on your computer.

%prep
%autosetup

%build
# RPM's own flags are for programs. The linker for WebAssembly refuses them.
env --unset=RUSTFLAGS cargo xtask ui
cargo build --release --locked --package cli --package desktop
cargo xtask licenses > THIRD-PARTY-LICENSES.txt

%install
built="${CARGO_TARGET_DIR:-target}/release"
install -Dpm 0755 "$built/ppp" %{buildroot}%{_bindir}/ppp
install -Dpm 0755 "$built/previewplusplus" %{buildroot}%{_bindir}/previewplusplus
install -Dpm 0644 packaging/fedora/com.previewplusplus.app.desktop %{buildroot}%{_datadir}/applications/com.previewplusplus.app.desktop
install -Dpm 0644 crates/ui/public/icon.png %{buildroot}%{_datadir}/icons/hicolor/512x512/apps/previewplusplus.png

# The space bar in GNOME Files shows notes and books. Sushi looks here on every architecture.
install -Dpm 0644 packaging/sushi/previewplusplus.js %{buildroot}%{_prefix}/lib/sushi/plugins-1/previewplusplus.js

install -d %{buildroot}%{_datadir}/zsh/site-functions
"$built/ppp" --zsh-completion > %{buildroot}%{_datadir}/zsh/site-functions/_ppp

%check
desktop-file-validate %{buildroot}%{_datadir}/applications/com.previewplusplus.app.desktop

%files
%license LICENSE NOTICE.txt THIRD-PARTY-LICENSES.txt
%{_bindir}/ppp
%{_bindir}/previewplusplus
%{_datadir}/applications/com.previewplusplus.app.desktop
%{_datadir}/icons/hicolor/512x512/apps/previewplusplus.png
%{_datadir}/zsh/site-functions/_ppp
%dir %{_prefix}/lib/sushi
%dir %{_prefix}/lib/sushi/plugins-1
%{_prefix}/lib/sushi/plugins-1/previewplusplus.js

%changelog
* Thu Dec 31 2026 Preview++ contributors - 0.8.0-1
- Records into a note, presents a note as slides, and shows notes, sound and videos inside notes
- Fills in forms in PDFs, sets bookmarks, and annotates PDFs that have a password
- Finds and replaces, runs commands from Ctrl+K, and searches in files with Ctrl+O
- Makes daily notes and notes from templates, folds headings, and finds mentions that are no links yet
- Crops pictures, and keeps turned ones
- Opens workspaces from the right-click menu of its icon, which is new as well

* Mon Dec 28 2026 Preview++ contributors - 0.7.1-1
- Puts $, quotes and brackets around selected words in a note with Ctrl+Shift+4 to 9

* Mon Dec 28 2026 Preview++ contributors - 0.7.0-1
- Chooses between light and dark for each kind of document
- Turns light or dark in a wave that goes over the page
- Switches tabs with Alt+Shift+Left/Right, and views with Alt+Shift+Up/Down
- Has simpler settings, and names everyone who works on the app
- Shows diagrams in a note in the right colours after a change between light and dark

* Sun Dec 27 2026 Preview++ contributors - 0.6.1-1
- Keeps tabs and unsaved words when somebody has to sign in again
- Saves everything before signing out

* Sun Dec 27 2026 Preview++ contributors - 0.6.0-1
- Adds Focus Mode, which hides everything but the document
- Adds Pods: folders outside a workspace that it can search and link into
- Lists the highlights and notes of a whole workspace, with a search
- Moves tabs between windows, with unsaved words and everything that can be undone
- Keeps links working when a file is renamed, moved or tagged
- Shows what a search finds sooner, and also searches rich text and code
- Shows the name and shortcut of a button when the pointer rests on it

* Sat Dec 26 2026 Preview++ contributors - 0.5.2-1
- Asks whether to go on after a crash, and brings back the windows
- Saves what is being written at least every two seconds
- Keeps documents inside the window when they are zoomed out
- Keeps the place when switching between Edit and Read Only

* Sat Dec 26 2026 Preview++ contributors - 0.5.1-1
- Keeps pages and pictures on the screen while they are zoomed, without flickering
- Scrolls and types smoothly in long programs and notes, also on slow computers
- Shows notes with many formulas sooner

* Fri Dec 25 2026 Preview++ contributors - 0.5.0-1
- Imports files and folders into the workspace
- Zooms to where the pointer is
- Draws the window when the graphics card is switched off or does not work
- Puts the pages of a PDF inside a note where they belong
- Shows no menu of a browser on empty parts of the window
- Ends notes for good when another file takes their place

* Fri Dec 25 2026 Preview++ contributors - 0.4.1-1
- Stands still while diagrams are drawn, in the library and in notes
- Shows no pictures of the last tab in the library of diagrams

* Fri Dec 25 2026 Preview++ contributors - 0.4.0-1
- Edits code in any language, with colours, line numbers and the usual keys
- Library of diagrams, with checks and corrections for Mermaid
- Shows where a link in a PDF leads, and links quotes to the passage in a book
- Finds text in all documents of a folder with "ppp search"
- Looks for updates at the new address of the project
- Runs on Windows, too

* Thu Dec 24 2026 Preview++ contributors - 0.3.3-1
- Pauses the download of an update, and waits for the internet when it is gone
- Opens new windows in Solo without the countdown, if wanted
- Leaves no dots behind in menus

* Thu Dec 24 2026 Preview++ contributors - 0.3.2-1
- Moves the window every time, not only the first
- Has the window buttons of Fedora, and maximizes instead of filling the screen

* Thu Dec 24 2026 Preview++ contributors - 0.3.1-1
- Shows a document sooner after the start
- Opens a submenu a second time without crashing

* Thu Dec 24 2026 Preview++ contributors - 0.3.0-1
- Looks and works like the macOS app, part by part
- Finds, downloads and installs newer versions by itself

* Tue Dec 22 2026 Preview++ contributors - 0.2.0-1
- Library of symbols, suggestions and checks for LaTeX formulas in notes

* Tue Dec 22 2026 Preview++ contributors - 0.1.0-1
- First version

# Preview++

Read and annotate PDFs, and write linked notes next to them. Preview++ opens a folder of PDFs,
Markdown notes, EPUB books, rich text and pictures as one workspace. Everything stays on your computer
and works without an internet connection.

This is Preview++ for **Windows**, **Linux** and the **browser**, written in Rust. The original is a
[native app for macOS](https://github.com/CptChangotra/PreviewPlusPlus). What it can do is in the
[README of the project](../README.md), how to run and build it is in this one.

## In the browser, with Docker Compose

```bash
docker compose up --detach --build
```

Then open <http://localhost:8080>. The first build downloads a compiler and takes a while, later
ones only a few minutes.

### Where your data lives

| In the container | On your computer | Contains |
| :--- | :--- | :--- |
| `/documents` | the folder in `PREVIEWPLUSPLUS_DOCUMENTS`, at first `./documents` | your files, exactly as they are. Deleted files wait in `.trash` inside it |
| `/data` | the volume `previewplusplus_data` | open tabs, tags, settings and recognised text |

Both survive `docker compose down`, updates and restarts. Only `docker compose down --volumes`
deletes the second one. Your documents are never part of the container.

### Settings

Copy `.env.example` to `.env`, change it, and run `docker compose up --detach` again.

| Setting | Default | Meaning |
| :--- | :--- | :--- |
| `PREVIEWPLUSPLUS_DOCUMENTS` | `./documents` | The folder to work in. It has to exist |
| `PREVIEWPLUSPLUS_UID`, `PREVIEWPLUSPLUS_GID` | `1000` | The owner of new files, see `id` |
| `PREVIEWPLUSPLUS_PORT` | `8080` | The port in the address bar |
| `PREVIEWPLUSPLUS_PUBLISHED_ON` | `127.0.0.1` | `0.0.0.0` lets other devices in, and needs a password |
| `PREVIEWPLUSPLUS_PASSWORD` | none | Asked for when opening the app, and again after 30 days |

The app refuses to start when other computers could reach it without a password. The connection
itself is not encrypted, so put a web server with HTTPS in front before opening it to the internet.

## On Windows 10 and 11

Download the installer from the [newest release](https://github.com/M-Akram-H/PreviewPlusPlus-Rust/releases/latest)
and open it. It puts the app into `%LOCALAPPDATA%\Programs\Preview++`, for you alone, and asks what else
you want: a shortcut on the desktop, “Open with Preview++” in the menu of files and folders, and `ppp` in
every terminal.

The app keeps its own data in `%APPDATA%\previewplusplus` and moves deleted files to the recycle bin. It
reads scanned pages with the text recognition of Windows, in the languages that Windows has. Uninstalling
leaves your documents and that data alone.

To build the installer yourself, on Windows, you need [Rust](https://rustup.rs) with the C++ build tools and
NSIS (`winget install NSIS.NSIS`):

```powershell
powershell -ExecutionPolicy Bypass -File packaging\windows\build.ps1
```

## On Fedora 45

Download the package from the [newest release](https://github.com/M-Akram-H/PreviewPlusPlus-Rust/releases/latest)
and install it with `sudo dnf install ./previewplusplus-*.rpm`.

To build it yourself, all you need is Docker, because it happens inside a container:

```bash
docker build --file packaging/fedora/Dockerfile --output packages .
```

```bash
sudo dnf install ./packages/previewplusplus-*.rpm
```

The package is made on your computer and carries no signature, so `dnf` mentions that and `rpm -i`
refuses it. The build takes about ten minutes the first time.

The desktop app keeps its own data in `~/.local/share/previewplusplus` and moves deleted files to the
system's trash. Scanned pages can be read when `tesseract` is installed. In GNOME's file manager, the
space bar shows notes and books at a glance. Sound and videos in notes, and recording, need the plugins of GStreamer,
which `dnf` installs along with the app.

## On any other Linux

[`previewplusplus-x86_64.AppImage`](https://github.com/M-Akram-H/PreviewPlusPlus-Rust/releases/latest/download/previewplusplus-x86_64.AppImage)
is one file that contains the app and the web view it needs. Allow it to run and open it. Nothing is installed, and
deleting the file removes the app. Your documents and the app's own data in `~/.local/share/previewplusplus` stay.

- **Which systems:** all with glibc 2.35 or newer, on Intel and AMD computers (x86-64). That is Ubuntu 22.04,
  Linux Mint 21, Debian 12, Fedora 36, RHEL 10 and everything newer, and those that are always new, such as Arch,
  Manjaro and openSUSE Tumbleweed. Alpine Linux has no glibc, and NixOS starts it with `appimage-run`.
- **In the menu:** “Add to the App Menu” on the start page makes an entry for you alone, in `~/.local/share`, and
  the command `ppp` in `~/.local/bin`. If you move the file, start it once from there, and the entry follows.
  Settings, Updates, takes it out again.
- **Updates** work as everywhere: the new version takes the place of the old file. It has to be in a folder that
  you may change.
- **If it does not start** and says something about FUSE, install the package `fuse3`, or start it with
  `--appimage-extract-and-run`.
- **Sound and videos** in notes play, and recording works, with PulseAudio or PipeWire. Videos of newer phones in
  HEVC do not.
- **Scans** can be read when `tesseract` is installed, which some systems call `tesseract-ocr`. Photos in HEIC need
  the tools of `libheif`, which Ubuntu and Debian call `libheif-examples`.

To build it yourself, you need Docker:

```bash
docker build --file packaging/appimage/Dockerfile --output packages .
```

`packaging/appimage/try.sh packages/previewplusplus-x86_64.AppImage docker.io/library/debian:13` then tries it on
another system, in a container.

## Updates

Once a day the app asks GitHub for the list of releases, and shows a strip at the lower edge when
there is a newer version, pre-releases included. “Download and install” does the rest: it downloads
while you go on working, checks the file, installs it, and starts again with the same documents. Fedora
asks for your password, the others do not need to. If something is unsaved or unfinished, it waits for you to press “Restart and install”.

- **Asking right away:** the menu at the top left, File, “Check for Updates…”.
- **While it downloads:** “Pause” and “Resume” do what they say. If the internet goes away, the
  download waits and goes on by itself. What has arrived is kept until the app is closed.
- **Turning it off:** Settings, Updates, “Automatically check for updates”. Then the app never
  asks by itself.
- **What GitHub sees:** a request like that of any browser, with the version of the app. Nothing about
  you or your documents is sent.

In a container, or when built from source, the app only says that there is something newer. Get the
new source and run the command from above again. Versions up to 0.3.3 look for updates at the project's
old address, so the version after them has to be installed by hand, once.

## Formulas without knowing LaTeX

- **From the library:** choose “Formulas and Symbols” in the menu or beside a note, and click on
  a symbol. There are about 850, from `√` to chemical formulas, and the search finds them by what they are
  called: “root”, “implies”, “for all”.
- **While typing:** write `/` and a word, such as `/fraction`. Inside a formula the word alone is enough.
- **Filling it in:** boxes show what is still missing. Tab goes to the next one, Shift+Tab back.
- **Mistakes** are marked, with a sentence that says what is wrong and mostly a button that corrects
  it: “\frac needs 2 parts in { }: top and bottom. The bottom is missing.”

Notes contain ordinary LaTeX between `$` signs, so other Markdown apps show the same formulas.

## Diagrams without knowing Mermaid

- **From the library:** choose “Diagrams” in the menu or beside a note, and click on what you need: whole
  diagrams, and about 90 building blocks for them. “Decision” in a flowchart adds a question behind the box
  at the cursor, with two answers and names that are still free.
- **While typing:** write `/` and a word at the start of a line. Among words, `/mind map` or `/plan` start a
  diagram. Inside of one, `/decision` or `/loop` add to it, and `/` alone shows everything that fits.
- **Filling it in:** the first words are selected, so just write. Tab goes to the next ones, Shift+Tab back,
  and behind the last ones out of the diagram. The picture is always below.
- **Mistakes** are marked, with a sentence that says what is wrong and mostly a button that corrects it:
  “The box “A” is not closed. After “[”, a “]” is missing.” What Mermaid cannot draw is always marked. What
  it can draw is at most a hint, such as two names that differ in one capital letter.

Notes contain ordinary Mermaid in a block of code, as on GitHub.

## Code

Whatever is text and not a note opens in a small code editor: programs, scripts, configuration files, logs.
There are colours for the common languages, and the pill at the lower edge says which one it is.

- **Spacing:** the editor sees whether a file uses tabs or spaces, and how many, and goes on that way. Enter
  keeps the indentation and adds to it where a block begins.
- **Line ends and encoding** stay as they are, also in old files from Windows.
- **Keys:** Tab and Shift+Tab indent, Ctrl+/ makes a comment, Ctrl+D duplicates, Alt+↑ and Alt+↓ move lines,
  Ctrl+G goes to a line, Ctrl+F finds.
- **New files:** “New Document…”, “Code or Text”, and a name such as `script.py`. “Save As…” and renaming can
  change the ending.

The terminal runs them: Ctrl+J, then for example `python script.py`.

## On the command line

The same commands as on macOS, and `serve`. `ppp --help` lists them all.

```text
ppp lecture.pdf notes.md   open documents in a window of their own
ppp lecture.pdf notes.md -g  open them as a group of tabs
ppp notes/ -w              open a folder as a workspace, with `-t` for this once
ppp -n md "Week 3"         create a note here, or with `pdf` or `rtf` something else
ppp list notes/            list the documents in a folder, as JSON
ppp search "area" notes/   find text in all documents of a folder, as JSON
ppp read lecture.pdf       print a document's text, as JSON
ppp ocr scan.pdf           recognise the text of a scan (on Linux this needs tesseract)
ppp annotations a.pdf      list highlights, notes and drawings, as JSON, also those in a book
ppp serve --help           run the browser version without Docker
```

`ppp --zsh-completion` prints what Zsh needs to complete all this.

## What differs from the macOS app

- **Redaction** writes a copy in which every page is a picture. Nothing hidden is left in it, and
  its text can no longer be selected.
- **Saving** rewrites the whole PDF, so a digital signature in it is no longer valid afterwards.
- **PDFs with a password** can be annotated if their author allows it, and keep it. Their forms can be filled in, too.
- **Rich text** with tables or footnotes can be read but not changed. macOS loses them when saving.
- **Photos in HEIC** need a decoder. Fedora does not include it: `libheif-freeworld` from RPM Fusion. On
  Windows it is the “HEIF Image Extensions” from the Microsoft Store, if they are not there already.
- **In a browser** there is no terminal, and files are copied to the server before they are opened. Browsers only let a
  page record on `localhost` or over HTTPS.
- **On Windows**, files can be copied from the app's list into the Explorer, but not dragged there.
- **Translations and transcripts** are missing. macOS makes them with models of its own, which Linux and Windows do not
  have.
- **The code editor** and the version for the browser exist only here.
- **The design** is that of the macOS app. Fonts, icons and glass effects that belong to Apple are
  replaced by similar ones, and ⌘ becomes Ctrl.
- [PARITY.md](PARITY.md) compares both apps part by part.

## The graphics card

It draws the pages, their scrolling and effects, and the dots and lines of the graph. Nothing has to be set
up for that, and nothing is missing without one: the processor draws the windows. The bars on top of a document
are solid then instead of glass, so that scrolling stays smooth.

If its driver crashes, the window comes back without it, and the app does without until its next version. If
the window flickers or stays empty, switch it off in Settings, Views, “Use the Graphics Card”, and
start the app again.

## Working on the code

[ARCHITECTURE.md](ARCHITECTURE.md) explains how the parts fit together. On Fedora this compiles the app and
opens it, with test data of its own, and needs no compiler but only Docker:

```bash
./run.sh
```

`./run.sh --help` says what else it can do. For everything below, on Linux or Windows, you need Rust 1.92 or
newer, a C compiler, and once:

```bash
rustup target add wasm32-unknown-unknown
```

```text
cargo test                       all tests that run anywhere
cargo test -p ui                 the interface's own logic
cargo xtask ui --debug           build the interface, quickly
cargo run -p cli -- serve --documents documents --data target/data
cargo run -p desktop             on Linux this needs `webkit2gtk4.1-devel`
cargo clippy --all-targets       hints, there should be none
cargo fmt --all                  formatting
```

[RELEASING.md](packaging/RELEASING.md) says how to publish a new version, so that installed
apps find it.

## License

GPL-3.0-or-later, like the original. See [LICENSE](LICENSE) and [NOTICE.txt](NOTICE.txt).

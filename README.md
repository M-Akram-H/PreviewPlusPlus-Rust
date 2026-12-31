<p align="center">
  <img src="rust/crates/ui/public/icon.png" alt="Preview++ icon" width="128" height="128" />
</p>

<h1 align="center">Preview++ for Windows and Linux</h1>

<p align="center">
  <strong>Annotate slides on the left, write Markdown, LaTeX or Mermaid notes on the right.</strong><br />
  Reads EPUBs and images too, edits code, and has a terminal beside your files.<br />
  Written in <strong>Rust</strong>. Everything stays on your computer and works offline.
</p>

<p align="center">
  <a href="https://github.com/M-Akram-H/PreviewPlusPlus-Rust/actions/workflows/ci.yml"><img src="https://github.com/M-Akram-H/PreviewPlusPlus-Rust/actions/workflows/ci.yml/badge.svg" alt="CI" /></a>
  <a href="LICENSE"><img src="https://img.shields.io/badge/license-GPL--3.0--or--later-blue.svg" alt="License: GPL-3.0-or-later" /></a>
  <img src="https://img.shields.io/badge/Windows-10%20and%2011-0078D4" alt="Windows 10 and 11" />
  <img src="https://img.shields.io/badge/Linux-AppImage-FCC624" alt="Linux, as an AppImage" />
  <img src="https://img.shields.io/badge/Fedora-45-51A2DA" alt="Fedora 45" />
</p>

> [!NOTE]
> **On a Mac?** The original Preview++ is a native macOS app by Vaasu Changotra:
> [CptChangotra/PreviewPlusPlus](https://github.com/CptChangotra/PreviewPlusPlus). This repository is its
> Rust port for Windows and Linux, maintained by [M-Akram-HL](https://github.com/M-Akram-H).

<p align="center">
  <img src="screenshots/notes.png" alt="A PDF with highlights beside a Markdown note with formulas" width="100%" />
</p>

## Install

### Windows 10 and 11

Download `previewplusplus-…-x86_64-setup.exe` from the [newest release](https://github.com/M-Akram-H/PreviewPlusPlus-Rust/releases/latest)
and open it. It installs for you alone, so it needs no administrator.

The installer isn't signed, so Windows may say that it “protected your PC”. Choose **More info**, then
**Run anyway**.

### Linux

Download [`previewplusplus-x86_64.AppImage`](https://github.com/M-Akram-H/PreviewPlusPlus-Rust/releases/latest/download/previewplusplus-x86_64.AppImage).
It is one file that contains all it needs, so there is nothing to install. Put it where you want to keep it, allow
it to run, and open it:

```bash
chmod +x previewplusplus-x86_64.AppImage
./previewplusplus-x86_64.AppImage
```

In many file managers this works without a terminal: right-click, **Properties**, **Executable as Program**, then
double-click. **Add to the App Menu** on the start page then gives it an entry in your menu, a place in “Open
With”, and the command `ppp`.

It runs on Ubuntu 22.04, Linux Mint 21, Debian 12, Fedora 36, and everything newer, also on Arch, Manjaro and
openSUSE Tumbleweed. More about that is in [rust/README.md](rust/README.md#on-any-other-linux).

### Fedora 45, as a package

Download `previewplusplus-….fc45.x86_64.rpm` from the [newest release](https://github.com/M-Akram-H/PreviewPlusPlus-Rust/releases/latest), then:

```bash
sudo dnf install ./previewplusplus-*.fc45.x86_64.rpm
```

The package isn't signed either, which `dnf` will mention.

### In the browser, on any system

With [Docker Compose](https://docs.docker.com/compose/), on your own computer:

```bash
git clone https://github.com/M-Akram-H/PreviewPlusPlus-Rust.git
cd PreviewPlusPlus-Rust/rust
docker compose up --detach --build
```

Then open <http://localhost:8080>. Your files stay in `rust/documents`, or in
[any other folder you choose](rust/README.md#settings).

The desktop apps look for a newer version once a day and install it when you say so. More about that,
and about building from source, is in [rust/README.md](rust/README.md).

## Features

### Workspace
- **Solo windows or workspaces**: Open one file on its own, or keep each course in a numbered workspace with groups.
- **Split panes**: Drag a tab to the side of a document, or press `Ctrl+\`.
- **Focus Mode (`Alt+Shift+B`)**: Hides everything but the document. Point at the top edge for your tabs and controls.
- **Move tabs between windows**: Drag a tab onto another window, or pull it out into its own. Unsaved edits and undo history go with it. Also in the tab's right-click menu under **Move to Window**.
- **Find anything**: Quick Open (`Ctrl+T`), search inside every file (`Ctrl+O`), hold `Ctrl` over a file to preview it. `Backspace` with nothing typed searches your whole computer.
- **Run any command (`Ctrl+K`)**: Type what you want to do and press `Enter`. The list shows the shortcuts, too.
- **Workspaces in the app's icon**: Right-click it and pick one, even while the app is closed. Choose which ones in **Settings → Workspaces**.
- **Pods**: Add a folder from outside a workspace, such as your book library, to search it and link to its files.
- **Import**: **File → Import Files…** and **Import Folder…** copy whatever you choose into your workspace.
- **All your highlights in one list (`Alt+3`)**: Search the highlights and notes from every PDF and EPUB in a workspace, and copy them with links back to the source.
- **Light or dark, your way**: Choose Light, System or Dark for the app, PDFs, Markdown, text files, images and EPUBs, in **Settings → Views**.
- **Terminal (`Ctrl+J`)**: Your own shell below or beside the document, with `ppp` ready for coding agents.
- **Picture in Picture (`Alt+Shift+P`)**: Float any document while you work elsewhere.
- **Picks up where you left off**: `Ctrl+Shift+T` reopens closed tabs and windows, even after a restart.
- **Survives a crash**: After a crash or a power cut, the app asks whether to go on, and brings back your windows, your place and what you were writing.

### PDF
- **Annotate**: Highlights, notes, text boxes, ink, shapes, images and signatures, all with undo.
- **Edit pages**: Merge, reorder, rotate or delete pages, or add blank, ruled and grid ones.
- **Look before you jump**: Hold `Ctrl` over a link in a PDF to see where it leads.
- **True redaction**: Exports a copy with the marked content actually removed. The original stays untouched.
- **Fill in forms**: What you type, tick or choose is saved in the file. Buttons that show and hide parts of a page work as well.
- **Bookmarks (`Ctrl+Alt+Shift+B`)**: They are part of the PDF, so other readers show them. **Go to Page** is `Alt+G`.
- **PDFs with a password**: Unlock them, and annotate them if their author allows it.
- **Search scans**: Finds text in scanned PDFs and images, on your computer.

### Notes
- **Markdown and LaTeX**: Live editor with slash commands. Math, tables and images show up right where you write them.
- **Record a lecture (`Alt+Shift+R`)**: It records into the open note while you write or switch tabs, and survives a crash.
- **Present as slides (`Ctrl+Alt+P`)**: `---` between empty lines starts a new slide. Without any, each heading gets one.
- **Drop any file into a note**: PDFs, pictures, sound and videos show right there, everything else becomes a link.
- **Notes inside notes**: `![[Note]]` shows another note, `![[Note#Heading]]` a section, `![[Note#^name]]` a paragraph.
- **Daily notes and templates**: Set them up in **Settings → Markdown**. A selection can become a note of its own.
- **Find and Replace (`Ctrl+Alt+F`)**, headings that fold, `%%comments%%` that only you see, and `^[quick footnotes]`.
- **Signs around words**: Select some words and press `Ctrl+Shift+4` for `$…$`, or `5` to `9` for quotes and brackets.
- **Formulas without knowing LaTeX**: Pick from about 850 symbols, or type a word such as `/fraction`. Mistakes are explained, mostly with a button that corrects them.
- **Diagrams without knowing Mermaid**: Pick a flowchart, sequence, mind map, plan, chart or one of many building blocks, and it fits itself into your diagram. `Tab` goes from word to word, the picture grows along below, and mistakes are explained with a button that corrects them.
- **Vim motions**: Modes, counts, text objects and `.`. Off by default: **Settings → Markdown**.
- **Linked notes**: `[[wikilinks]]` with suggestions, also for headings and paragraphs, backlinks, mentions that are no links yet, `#tags` and a knowledge graph (`Ctrl+Alt+Shift+G`). Links keep working after you rename, move or tag a file in the app.
- **Copy with Source (`Alt+Shift+C`)**: Paste a quote into a note with a link back to its page, or to the passage in a book.

<p align="center">
  <img src="screenshots/diagrams.png" alt="A flowchart, its source and the library of building blocks" width="100%" />
</p>

### Code
- **A small editor for any language**: Python, Rust, JavaScript, C, shell scripts, configuration files and whatever else is text open in colour, with line numbers.
- **Spacing as the file has it**: Tabs or spaces, line ends and encoding are recognised and kept.
- **The handy things**: Indent (`Tab`), comment (`Ctrl+/`), duplicate (`Ctrl+D`) and move lines (`Alt+↑`/`Alt+↓`), matching brackets, go to a line (`Ctrl+G`).

<p align="center">
  <img src="screenshots/code.png" alt="A Python script in the code editor" width="100%" />
</p>

### And more
- **EPUBs and images**: Read and view them in the same window. Books can't run scripts or go online. Bookmark a paragraph, crop or turn a picture.
- **Status tags**: Mark files `todo`, `doing` or `done`.
- **Ask ChatGPT, Claude or Gemini**: Copies your document's text and opens the site. No API key, and nothing is sent until you paste. Can be turned off in **Settings**.

Press `Ctrl+K` for all commands and their shortcuts. In a browser some of them have other keys,
because browsers keep a few for themselves.

## `ppp` CLI

`ppp` comes with the app, on Windows if you leave its box ticked in the installer. The AppImage brings it along
when you add it to the app menu.

```text
ppp                                      Open Preview++
ppp <file> [<file2> ...]                 Open files in one Solo window
ppp <folder> -w [-t]                     Open a folder as a workspace, with -t for this once
ppp <file>... -g [-t] [-<workspace>]     Open files as a group, on its own or in a workspace
ppp -n md [name]                         Create a note here, or with pdf or rtf something else
ppp list [folder]                        List documents as JSON
ppp search <text> [folder] [--ocr]       Find text in a folder's files as JSON
ppp read <file>                          Print a document's text as JSON
ppp ocr <file>                           Recognize text in a PDF or image as JSON
ppp annotations <file>                   List PDF annotations or book highlights as JSON
ppp --help                               Show everything
```

<details>
<summary><strong>Search and highlights for scripts and agents</strong></summary>

`ppp search "spaced repetition" ~/Notes` searches the files `ppp list` shows, up to 8 folder levels deep.
Give it one file to search only that file. Letter case is ignored, and words match across a line break.

```json
{"matches":[{"chapter":3,"kind":"epub","path":"/home/me/Notes/Learning.epub","snippet":"…"}],"needsOCR":{"images":2,"pdfPages":0},"truncated":false,"unreadable":[]}
```

- A match has a `page` in a PDF, a `chapter` in a book, or a `line` in a text file. They start at 1 and are the numbers in the app's `#page=`, `#chapter=` and `#line=` links. A `chapter` counts the book's files in reading order, so it can differ from the printed number. For rich text, a `line` is a paragraph. A match in an image has no number.
- Up to 100 matches are listed. `truncated` is `true` when there are more, so search a smaller folder or a longer phrase.
- `needsOCR` counts the images and the PDF pages without text that were skipped. Blank pages count too. `--ocr` reads them, which is slower.
- `unreadable` lists the files and folders that couldn't be searched, with the reason. They are also reported on stderr, and the exit code stays 0.

`ppp annotations <book.epub>` lists the highlights and notes you made in Preview++, each with its
`chapter`, `type`, `text` and `note`. They belong to the place where you opened the book, so a book moved
outside of the app has an empty list.

</details>

## Contributing

Free and open source. Fork it, fix it, open a pull request. You'll be helping students study better.

[CONTRIBUTING.md](CONTRIBUTING.md) has the guidelines, [rust/ARCHITECTURE.md](rust/ARCHITECTURE.md) explains
how the parts fit together, and [AGENTS.md](AGENTS.md) has the rules for coding agents.

Ideas and bugs of the macOS app belong in [its own repository](https://github.com/CptChangotra/PreviewPlusPlus).

## License

[GPL-3.0-or-later](LICENSE), like the original. The Preview++ name, logo and app icon belong to Vaasu
Changotra and are reserved, see [TRADEMARKS.md](TRADEMARKS.md). What the app contains from others is in
[rust/NOTICE.txt](rust/NOTICE.txt).

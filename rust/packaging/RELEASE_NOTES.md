Record a lecture into your notes, present a note as slides, fill in PDF forms, and much more. This version has everything that the macOS app learned up to 2.3.1 and that Windows and Linux can do.

## Install or update

**If you have 0.4.0 or newer,** the app offers this version by itself within a day, or at once with Settings → Updates → Check Now.

**Windows 10 and 11:** download `previewplusplus-0.8.0-x86_64-setup.exe` below and open it. It needs no administrator. It isn't signed, so Windows may say that it “protected your PC”: choose “More info”, then “Run anyway”.

**Any Linux** (Ubuntu 22.04, Linux Mint 21, Debian 12, Fedora 36 and everything newer, Arch, openSUSE Tumbleweed): download `previewplusplus-x86_64.AppImage` below. There is nothing to install. Allow it to run, and open it:

```bash
chmod +x previewplusplus-x86_64.AppImage
./previewplusplus-x86_64.AppImage
```

“Add to the App Menu” on its start page then puts it into your menu.

**Fedora 45, as a package:**

```bash
sudo dnf install https://github.com/M-Akram-H/PreviewPlusPlus-Rust/releases/download/fedora-v0.8.0/previewplusplus-0.8.0-1.fc45.x86_64.rpm
```

**If you have 0.3.3 or older, please install this version by hand, once.** The project moved to a new address, and older versions don't know it. From 0.4.0 on, the app offers new versions by itself again. Your notes, tabs and settings stay.

All of them are for Intel and AMD computers (x86-64). `SHA256SUMS` contains their checksums.

## New and moved shortcuts

| Shortcut | What it does |
| :--- | :--- |
| `Ctrl+O` | Search inside every file (was `Ctrl+Shift+F`). `Backspace` with nothing typed searches your whole computer |
| `Ctrl+Shift+O` | Open files |
| `Ctrl+Alt+O` | Open a folder as a workspace |
| `Ctrl+K` | Now also runs commands: type what you want, press `Enter` |
| `Alt+Shift+R` | Start or stop recording into the open note |
| `Ctrl+Alt+P` | Present the note as slides |
| `Ctrl+Alt+F` | Find and Replace |
| `Alt+G` | Go to a page of a PDF |
| `Ctrl+Alt+Shift+B` | Bookmark this page |

## New in notes

- **Record a lecture.** It records into the open note while you write or switch tabs. The recording lands at the end of the note and survives a crash.
- **Present as slides.** `---` between empty lines starts a new slide. Without any, each heading gets one.
- **Drop any file into a note.** PDFs, pictures, sound and videos show right there, everything else becomes a link. Files from outside are copied into the workspace.
- **Notes inside notes.** `![[Note]]` shows another note, `![[Note#Heading]]` a section, `![[Note#^name]]` a paragraph. Type `[[Note#` to choose a heading and `[[Note#^` to choose a paragraph.
- **Daily notes and templates.** Set them up in Settings → Markdown.
- **Move a selection to a new note,** with a link left in its place.
- **Fold headings** with the arrow beside them.
- **Outgoing links, mentions that are no links yet, and all tags** are in the right sidebar. One click turns a mention into a link.
- **`%%comments%%`** that only you see while editing, and **`^[quick footnotes]`**.

## New in PDFs, books and pictures

- **Forms are saved.** What you type, tick or choose is kept in the file. Buttons that show and hide parts of a page work as well.
- **Bookmarks.** Right-click a PDF page or a paragraph in a book, then find it under Highlights & Notes (`Alt+3`). Those in a PDF are part of the file, so other readers show them too.
- **PDFs with a password** can be annotated once they are unlocked, if their author allows it.
- **Dark pages** have pure white text.
- **Text boxes from other programs keep their look** when you move them.
- **Crop pictures,** or turn one and press `Ctrl+S` to keep it that way. `Ctrl+Z` brings the original back.

## And more

- **Your workspaces in the app's icon.** Right-click the icon and pick one, even while the app is closed. Choose which ones in Settings → Workspaces.
- **Open Recent** is in the File menu.
- **Print** chapters of books, text and JSON files with `Ctrl+P`.
- **`Ctrl+F`** starts with the words you have selected.
- **A new app icon.**
- **Fixed:** with six windows open, the app stopped loading anything.
- **Fixed:** the plus at the top sits right behind the last tab, also when files have long names. Tabs get narrower when there are many, and the strip scrolls to the open one.

## Known limits

- Recordings get no transcript, and documents cannot be translated. The macOS app uses models of macOS for that, which Windows and Linux don't have.
- The Windows version and the AppImage are new. If something looks or works differently from what you expect, please open an issue.
- On Windows, files can be copied from the app's list into the Explorer, but not dragged there.
- Saving rewrites the PDF, so a digital signature in it is no longer valid afterwards.
- On Fedora, pictures from phones (HEIC) also need `libheif-freeworld` from RPM Fusion.
- What differs from the macOS app is listed in [PARITY.md](https://github.com/M-Akram-H/PreviewPlusPlus-Rust/blob/fedora-v0.8.0/rust/PARITY.md).

The source code is under GPL-3.0-or-later. The licenses of the libraries inside are installed with the app.

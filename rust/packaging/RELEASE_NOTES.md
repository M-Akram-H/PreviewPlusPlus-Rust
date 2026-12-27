Focus Mode, Pods, all your highlights in one list, tabs that move between windows, and links that follow your files.

## Install or update

**If you have 0.4.0 or newer,** the app offers this version by itself within a day, or at once with Settings → Updates → Check Now.

**Windows 10 and 11:** download `previewplusplus-0.6.0-x86_64-setup.exe` below and open it. It needs no administrator. It isn't signed, so Windows may say that it “protected your PC”: choose “More info”, then “Run anyway”.

**Any Linux** (Ubuntu 22.04, Linux Mint 21, Debian 12, Fedora 36 and everything newer, Arch, openSUSE Tumbleweed): download `previewplusplus-x86_64.AppImage` below. There is nothing to install. Allow it to run, and open it:

```bash
chmod +x previewplusplus-x86_64.AppImage
./previewplusplus-x86_64.AppImage
```

“Add to the App Menu” on its start page then puts it into your menu.

**Fedora 45, as a package:**

```bash
sudo dnf install https://github.com/M-Akram-H/PreviewPlusPlus-Rust/releases/download/fedora-v0.6.0/previewplusplus-0.6.0-1.fc45.x86_64.rpm
```

**If you have 0.3.3 or older, please install this version by hand, once.** The project moved to a new address, and older versions don't know it. From 0.4.0 on, the app offers new versions by itself again. Your notes, tabs and settings stay.

All of them are for Intel and AMD computers (x86-64). `SHA256SUMS` contains their checksums.

## New

All of this comes from the [macOS app](https://github.com/CptChangotra/PreviewPlusPlus), which this version has caught up with.

- **Focus Mode.** Press `Alt+Shift+B` to hide everything but the document. Point at the top edge for your tabs and controls, and at the sides for the file list and the tools. The same keys bring everything back.
- **Pods.** Add a folder from outside a workspace, such as your book library. You can then search it, open its files and link to them. The app never renames, moves or deletes anything in there. The button is at the top of the file list.
- **All your highlights in one list.** Press `Alt+3` and choose **Workspace**: the highlights and notes from every PDF and EPUB, with a search. Copy them with links back to the source.
- **Move tabs between windows.** Drag a tab onto another window, or pull it out into its own. Unsaved words and everything you can undo go with it. It is also in the tab's right-click menu under **Move to Window**.
- **Links keep working** when you rename, move or tag a file in the app. It corrects them in all your notes and says how many there were.
- **Names of buttons.** Rest the pointer on a button without a name to read what it does, and its shortcut.
- **Faster search.** The first results show up at once while the rest is still being searched. Rich text and code are searched as well.

## Fixed

- Quotes from a book name the chapter as the book does.
- `\*` and other signs with a backslash in front lose it in the finished note, also in the description of a picture.
- In the browser with a password: having to sign in again no longer closes your tabs or loses the words you just typed. **Sign Out** saves everything first.
- After “Fit Page”, choosing a layout where pages follow each other shows them in full width again.

## Known limits

- The Windows version and the AppImage are new. If something looks or works differently from what you expect, please open an issue.
- On Windows, files can be copied from the app's list into the Explorer, but not dragged there.
- Saving rewrites the PDF, so a digital signature in it is no longer valid afterwards. Encrypted PDFs are read-only.
- On Fedora, pictures from phones (HEIC) also need `libheif-freeworld` from RPM Fusion.
- What differs from the macOS app is listed in [PARITY.md](https://github.com/M-Akram-H/PreviewPlusPlus-Rust/blob/fedora-v0.6.0/rust/PARITY.md).

The source code is under GPL-3.0-or-later. The licenses of the libraries inside are installed with the app.

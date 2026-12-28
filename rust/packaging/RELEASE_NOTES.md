Shortcuts that put `$`, quotes and brackets around the words you have selected in a note. It also has everything that is new in 0.7.0.

## Install or update

**If you have 0.4.0 or newer,** the app offers this version by itself within a day, or at once with Settings → Updates → Check Now.

**Windows 10 and 11:** download `previewplusplus-0.7.1-x86_64-setup.exe` below and open it. It needs no administrator. It isn't signed, so Windows may say that it “protected your PC”: choose “More info”, then “Run anyway”.

**Any Linux** (Ubuntu 22.04, Linux Mint 21, Debian 12, Fedora 36 and everything newer, Arch, openSUSE Tumbleweed): download `previewplusplus-x86_64.AppImage` below. There is nothing to install. Allow it to run, and open it:

```bash
chmod +x previewplusplus-x86_64.AppImage
./previewplusplus-x86_64.AppImage
```

“Add to the App Menu” on its start page then puts it into your menu.

**Fedora 45, as a package:**

```bash
sudo dnf install https://github.com/M-Akram-H/PreviewPlusPlus-Rust/releases/download/fedora-v0.7.1/previewplusplus-0.7.1-1.fc45.x86_64.rpm
```

**If you have 0.3.3 or older, please install this version by hand, once.** The project moved to a new address, and older versions don't know it. From 0.4.0 on, the app offers new versions by itself again. Your notes, tabs and settings stay.

All of them are for Intel and AMD computers (x86-64). `SHA256SUMS` contains their checksums.

## New

Select some words in a Markdown note and press one of these. They work like the shortcut for bold:

| Shortcut | Result |
| :--- | :--- |
| `Ctrl+Shift+4` | `$words$` |
| `Ctrl+Shift+5` | `"words"` |
| `Ctrl+Shift+6` | `'words'` |
| `Ctrl+Shift+7` | `{words}` |
| `Ctrl+Shift+8` | `[words]` |
| `Ctrl+Shift+9` | `(words)` |

- Select the words again and press the same keys to take the signs away.
- With nothing selected, the app waits, and puts the signs around whatever you select next with the mouse.
- They are also in the menu under Markdown → Put Around Selection, and in the list of shortcuts (`Ctrl+K`).

## New since 0.6.1

A look for each kind of file, a smooth change between light and dark, simpler settings and moved shortcuts for tabs and views came with [0.7.0](https://github.com/M-Akram-H/PreviewPlusPlus-Rust/releases/tag/fedora-v0.7.0), which tells you more about them.

## Known limits

- The Windows version and the AppImage are new. If something looks or works differently from what you expect, please open an issue.
- On Windows, files can be copied from the app's list into the Explorer, but not dragged there.
- Saving rewrites the PDF, so a digital signature in it is no longer valid afterwards. Encrypted PDFs are read-only.
- On Fedora, pictures from phones (HEIC) also need `libheif-freeworld` from RPM Fusion.
- What differs from the macOS app is listed in [PARITY.md](https://github.com/M-Akram-H/PreviewPlusPlus-Rust/blob/fedora-v0.7.1/rust/PARITY.md).

The source code is under GPL-3.0-or-later. The licenses of the libraries inside are installed with the app.

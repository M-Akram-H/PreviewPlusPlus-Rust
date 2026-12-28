Light or dark for each kind of document, and a smooth change between them. This version catches up with Preview++ 2.2.0 for macOS.

## Install or update

**If you have 0.4.0 or newer,** the app offers this version by itself within a day, or at once with Settings → Updates → Check Now.

**Windows 10 and 11:** download `previewplusplus-0.7.0-x86_64-setup.exe` below and open it. It needs no administrator. It isn't signed, so Windows may say that it “protected your PC”: choose “More info”, then “Run anyway”.

**Any Linux** (Ubuntu 22.04, Linux Mint 21, Debian 12, Fedora 36 and everything newer, Arch, openSUSE Tumbleweed): download `previewplusplus-x86_64.AppImage` below. There is nothing to install. Allow it to run, and open it:

```bash
chmod +x previewplusplus-x86_64.AppImage
./previewplusplus-x86_64.AppImage
```

“Add to the App Menu” on its start page then puts it into your menu.

**Fedora 45, as a package:**

```bash
sudo dnf install https://github.com/M-Akram-H/PreviewPlusPlus-Rust/releases/download/fedora-v0.7.0/previewplusplus-0.7.0-1.fc45.x86_64.rpm
```

**If you have 0.3.3 or older, please install this version by hand, once.** The project moved to a new address, and older versions don't know it. From 0.4.0 on, the app offers new versions by itself again. Your notes, tabs and settings stay.

All of them are for Intel and AMD computers (x86-64). `SHA256SUMS` contains their checksums.

## The shortcuts for tabs and views have moved

They are now where the macOS app has them:

- **Alt+Shift+← / →** goes to the previous or next tab. In a split view it stops at both halves.
- **Alt+Shift+↑ / ↓** changes how a PDF is shown, and switches a note between Edit and Read Only.
- **Ctrl+Tab** still goes back to the tab you used last.

## New

- **A look for each kind of file:** choose Light, System or Dark for PDFs, Markdown, text and code, images and EPUBs in Settings → Views. “App” is still there for the whole window.
- **A smooth wave:** switching between light and dark sweeps down the page in PDFs, books and notes. If your system is set to show fewer animations, it changes at once.
- **Simpler settings:** Panels, Views and AI have pages of their own.
- **About** names everyone who works on Preview++.
- Books have a thinner scroll bar.
- The dot with a tool's colour is at the pointer as soon as you choose the tool.

## Fixed

- Diagrams in a note you are editing now change with the page when it turns light or dark.

## Not in this version

The macOS app can translate PDFs, with a translator that is part of macOS. Windows and Linux don't offer one to apps, and Preview++ doesn't send your documents to the internet.

## Known limits

- The Windows version and the AppImage are new. If something looks or works differently from what you expect, please open an issue.
- On Windows, files can be copied from the app's list into the Explorer, but not dragged there.
- Saving rewrites the PDF, so a digital signature in it is no longer valid afterwards. Encrypted PDFs are read-only.
- On Fedora, pictures from phones (HEIC) also need `libheif-freeworld` from RPM Fusion.
- What differs from the macOS app is listed in [PARITY.md](https://github.com/M-Akram-H/PreviewPlusPlus-Rust/blob/fedora-v0.7.0/rust/PARITY.md).

The source code is under GPL-3.0-or-later. The licenses of the libraries inside are installed with the app.

# Architecture

One server, one interface, two ways to show it:

```text
   browser ──────────┐                       ┌── ppp serve        (crates/cli, in a container)
                     ├── HTTP ── crates/server
   desktop window ───┘                       └── previewplusplus  (crates/desktop, own window)
        │
   crates/ui, compiled to WebAssembly
```

The desktop app is a window around the same server, on a port and with a secret that only it knows.
So there is one interface to maintain, and both versions look and behave alike. What differs is
described by `server::Config`: who may sign in, where deleted files go, and whether there are native
file dialogs.

## The crates

Each has one job. Arrows only point downwards: nothing in a lower row knows about a higher one.

| | Crate | Job |
| :--- | :--- | :--- |
| Programs | `cli` | the `ppp` command |
| | `desktop` | the window, native dialogs, opening files in the running app |
| | `ui` | everything you see. Talks to `server` over HTTP only |
| Server | `server` | routes, access control, open workspaces, undo history |
| | `shell` | a login shell for the terminal |
| | `glance` | the page that a file manager shows of a note or a book |
| Documents | `pdf` | reads, renders, annotates, rearranges and redacts, and fills in forms |
| | `fonts` | finds fonts and turns text into shapes for text boxes |
| | `markdown` | outline, links and tags of notes, and their HTML |
| | `live` | draws a note while it is being edited, line by line |
| | `find` | looks for words, with the options of the find bar, and replaces them |
| | `epub` | reads books |
| | `rtf` | reads, changes and writes rich text |
| | `pictures` | turns TIFF and HEIC into what browsers know, and turns and crops pictures |
| | `ocr` | reads scans, with Tesseract or with Windows |
| | `links` | which document links to which |
| | `graph` | where the points of the graph lie and how they move |
| | `terminal` | which character is where on a terminal |
| | `vim` | what Vim's keys mean |
| Updates | `update` | finds, downloads, checks and installs newer versions |
| Foundations | `library` | the files: safe paths, tree, saving, trash, watching |
| | `storage` | SQLite: workspaces, tabs, tags, settings |
| | `highlight` | colours source text |
| | `latex` | the library of symbols, puts them into notes, and checks formulas |
| | `mermaid` | the library of diagrams, puts them into notes, and checks them |
| | `advice` | what both have to say: problems and what solves them, and guesses what was meant |
| | `model` | the types that server and interface exchange |

`xtask` builds the interface and collects the licenses of the libraries. `packaging` holds the Fedora
package, the AppImage for all other Linux systems, the installer for Windows and the plugin for previews in GNOME's file manager. `run.sh` compiles in the same container as
the package and opens the app from `target`.

## Inside the interface

`crates/ui/src` has one folder per part of the window, and one file per part of that:

| Folder | Contents |
| :--- | :--- |
| `state` | what is open, and everything that changes it |
| `api` | one function per request to the server |
| `commands` | what menus and shortcuts do, their names and keys |
| `shell` | the frame around the documents: window buttons, islands, tabs, panes, pills, full screen, Focus Mode |
| `sidebar`, `tools` | the left and the right island |
| `pdf`, `notes`, `book`, `picture`, `graph` | one viewer each |
| `terminal`, `tour`, `print` | the terminal, the tour for new users, notes on paper |
| `steering` | moving through lists and pages with the keyboard, and Vim outside of notes |
| `hover` | the preview of what a link leads to |
| `find`, `ask` | the find bar, and questions to a chat site |
| `overlays` | dialogs, quick open, search, settings, tab switcher |
| `widgets`, `browser` | small building blocks, such as the names of buttons under the pointer |

`styles` has one numbered file per part as well. They are joined in that order. `vendor` contains
MathJax and Mermaid, so that notes look the same offline.

Most files name the Swift file they were carried over from, as in “Swift: TopTabBarView.swift”.
They are in the [repository of the macOS app](https://github.com/CptChangotra/PreviewPlusPlus/tree/main/Sources).
[PARITY.md](PARITY.md) lists what is still missing.

## Two systems

Linux and Windows run the same code. Where they differ, there is one file for each behind the same
functions:

| | Linux | Windows |
| :--- | :--- | :--- |
| The web view | WebKitGTK | WebView2, a part of Windows |
| `desktop/src/files` | GTK's clipboard and list of apps, the file manager over D-Bus | the clipboard, apps and dialogs of Explorer |
| `desktop/src/icon_menu` | the app's entry in the menu of the system | the jump list of the taskbar |
| `desktop/src/window/microphone` | WebKit asks the window for each page | WebView2 does |
| `ocr` | Tesseract | Windows' text recognition |
| `pictures`, for HEIC | the programs of libheif | Windows' decoders |
| `shell` | the login shell | PowerShell |
| `update/src/install` | `dnf`, or the new AppImage takes the place of the old one | the installer, which asks nothing |
| `packaging` | an RPM for everybody on the computer, or one file that needs no installation | an installer for one user |

Paths have `/` in the interface and in the database on both systems, `library::path_text` sees to that.
Only what the system itself gets to see has `\`. Windows locks a program while it runs, so the installer
moves the old one out of the way and deletes it the next time.

## Places and windows

A `Workspace` (`model/src/workspace.rs`) is any place that has tabs: a folder, a group of files, or a
Solo window with files from anywhere. Each has a session of its own, which says what is open where.

- **A window** has an id in its address, and tells the server which place it shows (`server/src/windows.rs`).
  So `ppp`, links and “Reopen Closed Window” can find it, and two windows do not fight over a session.
- **In full screen and in Focus Mode** nothing but the document has a place in the window: `App::hides_chrome` is what
  the layout, the islands and the documents ask. Focus Mode is saved in the session, but only the first place that a
  window shows decides. Its tabs and pills (`ui/src/shell/frame/focus.rs`) lie above the document and never resize it.
- **After a crash or a power cut** the first window asks whether to go on. The database has a list of the windows that
  are open, and closing one takes it off. What is still there at the next start was left behind
  (`server/src/left_open.rs`, `ui/src/state/left_open.rs`). Whatever is being changed is saved after a short pause, and
  every two seconds without one (`Debounce::saving`).
- **Words that are in no file yet** are in the database as well: a note that waits for a decision
  (`ui/src/notes/kept.rs`), and a text box that is being written (`ui/src/pdf/actions/kept.rs`). Opening the document
  again brings them back.
- **What is asked from outside** is a `Wish` (`model/src/window.rs`), whether it comes from `ppp`, a
  link or the file manager. `server/src/opening.rs` fulfils it. The desktop app hands it to the instance
  that is running already (`desktop/src/handover.rs`).
- **Files outside of a workspace** can only be read by a place that has them on its list. The server
  checks that for every request.
- **Pods** are folders outside of a workspace that the user trusts (`model/src/pod.rs`). The workspace can search
  them, open their files and link into them, but nothing in them is ever renamed, moved or deleted. A link begins with
  the name of the Pod, not with the way to its folder, so it still works when the folder is somewhere else. Their files
  are known by absolute paths, like all files from elsewhere.
- **Tabs, panes and split groups** are plain data with rules, in `model/src/session`. The interface
  shows them and says what was dragged where.
- **A tab that moves to another window** goes through the server, because every window is a page of its own
  (`server/src/moving.rs`, `ui/src/state/moving.rs`). The file is saved first. What is in no file goes along as
  `Luggage` (`model/src/moving.rs`): unsaved words, what can be undone, the way back, the place on the page. The tab
  closes when the other window says that it has it, and not before.
- **Picture in Picture** is a small window with a page of its own. On Linux it is an X11 window, because
  Wayland has no way of staying above the others.

## The window of the desktop app

The page draws everything, also the buttons that close the window. It sends words such as `drag` to
the window (`ui/src/browser/frame.rs`, `desktop/src/window/frame.rs`), and hears in events how the
window is shown. Printing goes the same way: the page prepares the sheets, and the window opens the
system's dialog, because only the window can tell it which paper was chosen.

The terminal is a shell of the server's crate `shell`. Its characters travel over a web socket,
`crates/terminal` keeps the screen, and the interface draws it. Only the desktop app has it.

**Nothing may keep an ordinary connection open.** The web view has six of them to the server, for all windows
together. Once they are taken, no window loads anything any more. What lasts as long as a window, such as
`/api/events`, goes over a web socket, which does not count.

**The AppImage** brings its own web view along, which looks for its parts below the folder the app is in.
`desktop/src/appimage` goes there at the start, and `packaging/appimage/bundle.sh` decides what is inside and what
comes from the system: the C library, and all that has to fit to the graphics card.

## Who draws

The browser engines let the graphics card draw the page, and fall back to the processor by themselves. Three
things are ours:

- **The graph** has thousands of lines and dots in every picture. `ui/src/graph/drawing` turns it into a list
  of shapes. `card.rs` hands them to the graphics card at once, `canvas.rs` paints them one by one where
  there is none, or where the browser only pretends to have one.
- **A broken driver** ends WebKit's page. `desktop/src/window/graphics.rs` brings it back without the card.
- **Pages of a PDF** are drawn by the processor, in 5 to 20 milliseconds. A graphics card would spend that
  time on handing the finished picture back.

## Smooth on slow computers

What the web view of Linux finds hard is not what Chromium finds hard, so measure in both. These things are the
way they are because of that:

- **Zooming** moves the content on a stage (`ui/src/widgets/stage.rs`). A new size and a new scroll position at
  the same time would show an empty page for a moment. So the content only shifts in its place while the wheel
  turns. The area scrolls after a rest, under a still copy of what is on the screen. How long that takes is
  counted in painted frames: a fixed time is too short when the computer is busy.
- **Scroll bars** of what can be zoomed are drawn by the app (`ui/src/widgets/scroll_bar.rs`). They follow the size of
  the document in the same frame, as in Chromium's PDF viewer. Those of the web view only know the size after the rest.
  Until then, the stage takes the wheel as well, with the same slowing down (`glide.rs`), and stops at the ends.
- **Pages of a PDF** stay on the screen while they are zoomed. `ui/src/pdf/sharpness.rs` lets the picture that is
  there grow, and fetches a sharp one when the size rests. New pages begin with a small picture.
- **Line numbers of code** are one column, not one for each line (`ui/src/notes/editor/gutter.rs`). Thousands of
  lines that each keep something in place took a fifth of a second for every step of scrolling.
- **Formulas** far from the view keep their size, but not their parts (`ui/js/typeset.js`). In between, only the
  inside of a drawing may be filled. Whatever could move the text waits until scrolling rests.
- **Every key** goes through the whole note. The crates that do so are compiled for speed, the rest of the interface
  for size (`Cargo.toml`). The page of a long note is made again in a pause, not with every key.
- **Light and dark** change in a wave (`ui/js/wave.js`). The browser puts a picture of the window with the old look on
  top, the window changes below it, and only then the picture is wiped away. The order matters: WebKitGTK shows the
  picture a few frames late, and the new look would flash up before. The wave itself moves a mask and draws nothing
  again. `state/look.rs` starts it for the window, `pdf/dark_pages.rs` for a PDF, whose new pictures are fetched
  before, and `book/page.rs` for a book.
- **Glass** is blurred again for every step of scrolling. If the processor has to draw the windows, the page has
  `data-solid`, and everything is solid (`desktop/src/window/graphics.rs`, `ui/styles/90-preferences.css`).

`content-visibility` and `contain` on every line look like the simpler way. WebKitGTK does not get done with them.

## The note editor

The text on screen is always the text of the file. Formatting only adds to it, or hides signs such as
`**` until the cursor comes near.

1. `ui/src/notes/editor` turns keys, mouse and clipboard into changes of the text. The browser changes
   nothing by itself.
2. `live::parse` finds the parts of the note, `live::draw` makes one row of HTML of each line.
   Formulas, tables, pictures and other blocks take the place of their lines while the cursor is away.
3. `editor/page.rs` swaps the rows that have changed and puts the cursor back. `js/editor.js` translates
   between places on the page and places in the text.

What cannot be drawn on the page itself, such as an embedded note, is asked from the server once and
kept.

**Folded lines** stay in the text and on the page, only that nobody sees them (`live/src/folding.rs`). So searching,
copying and saving know nothing about them. What a change or the cursor reaches unfolds.

**Slides** (`ui/src/notes/slides.rs`) are the finished note, cut by the server (`markdown/src/slides.rs`) and laid over
the window. All of them are there at once, so formulas and diagrams are drawn once.

**Edit and Read Only** are two pages with lines of other heights. The server says which lines each block of the finished
note comes from. `notes/position.rs` finds the line at the top with that, and `notes/hold.rs` keeps it there while
formulas and pictures are still being drawn.

**Code** goes through the same editor, without the parts of a note. `ui/src/notes/code` decides what
Tab, Enter, brackets and comments do: plain functions from a text to a change, with tests. `editor/code.rs`
connects them to the keys. `crates/highlight` knows the languages, each described in `languages`.
`notes/envelope.rs` takes line ends off a file before it is edited and puts them back, and
`library/src/encoding.rs` does the same for the encoding.

## Recording

There is one microphone, so there is one recording for the whole app. A window listens (`ui/js/record.js`), packs the
sound as Opus and sends it every second. `server/src/recordings` puts it at the end of an Ogg file in the app's own
folder right away, so a crash costs a second at most: the next start finishes what is still there. In the end the file
goes to where the attachments of the note are, and the server writes a line into the note that shows it. A window in
which somebody is writing in that note takes the line over, as it does with every change from outside. All windows show
the same bar, because they hear of each step as an event. When the window that listens is gone, the recording ends.

`server/src/routes/media.rs` gives sound and videos to the players in notes, in the parts they ask for.

On Linux the web view needs plugins of GStreamer for all of that. Fedora's package recommends them, and
`packaging/appimage/bundle.sh` has a list of those that the AppImage brings along.

## Other documents

- **Books** are shown chapter by chapter in a frame. Scripts in a book never run: its pages carry a
  policy of their own. `js/book.js` marks passages, follows links and passes on keys and the pointer.
- **Rich text** is a text with stretches of looks (`crates/rtf`). The interface edits both
  together, and writes the file from them.
- **Forms** in a PDF have fields on top of the page (`ui/src/pdf/page/form.rs`). What is in them is a part of the page's
  picture, and only shown by the field itself while something else is being entered. `pdf/src/forms` draws that into the
  file, as every reader expects.
- **Annotations of other programs** are never drawn anew without need. A text box that is only moved keeps its picture
  (`pdf/src/annotations/carried.rs`). To edit one, its font, size and colour are read from that picture (`visible.rs`).
- **PDFs with a password** keep it. The server has it in its memory while the document is open.
- **PDFs in a note** are the ordinary viewer in a smaller frame (`ui/src/pdf/embedded`).
- **Previews in the file manager** come from `ppp glance`, which `packaging/sushi` calls.

## Links, highlights and search

- **Links follow a file** that the app renames, moves or tags. `links::Rewriter` finds the links that have to change and
  leaves everything else in a note as it is. `server/src/relinking.rs` writes the notes. If somebody is typing in one
  of them, what they save next still has the old links, so it is changed on its way to the disk.
- **All highlights of a workspace** are read file by file on the server, and the list
  (`ui/src/state/highlights`) grows while that goes on. What was read is kept until the file changes.
- **The search in the workspace** answers in parts of a fifth of a second, so that the first results show up at once.
  Files whose text is known come first, scans that still have to be read last. On the whole computer
  (`server/src/documents/search/computer.rs`) nothing is known before, so notes and texts come first there.
- **Mentions that are no links yet** are searched by `links/src/unlinked.rs` in the texts that the graph has read anyway.

## Formulas

`crates/latex` knows LaTeX and nothing about the interface. It works on the text of a note:

| Folder | Job |
| :--- | :--- |
| `library` | the symbols one can choose from, and the search |
| `generate` | puts a symbol where the cursor is, with braces, dollar signs and boxes where they are needed |
| `read` | goes through a formula like a compiler, checks every part against its type, and says what is wrong |
| `knowledge` | which commands and tables there are, and which parts they take |

What it knows is in text files in `data`, so a symbol can be added without knowing Rust: one line in
`data/library`, written as `library/item.rs` explains. `ui/src/notes/math` shows all of it: panel,
boxes and messages.

The checker has to agree with MathJax, which draws the formulas. `data/compare.html` gives thousands
of correct and broken ones to both and lists where they differ. Use it after changing `read` or
updating MathJax.

## Diagrams

`crates/mermaid` is built like `crates/latex`, for the diagrams of Mermaid:

| Folder | Job |
| :--- | :--- |
| `library` | the diagrams and building blocks in `data/library`. `library/item.rs` explains how to add one |
| `generate` | fits a building block into a diagram: behind the thing at the cursor, with names that are still free |
| `read` | goes through a diagram, one file for each kind, and says what is wrong. It also knows where the words are that Tab goes to |

It explains the mistakes people make. The last word has Mermaid itself, which `ui/src/notes/diagrams/judge.rs`
asks: what it draws is never marked as a mistake, and what it refuses is always marked, at least with the line.
`data/compare.html` gives thousands of correct and broken diagrams to both and lists where they differ. Use it
after changing `read` or updating Mermaid. `examples/mistakes.txt` has typical ones and what the button makes of
them.

## Updates

`crates/update` is the only code that talks to the internet by itself, and only to GitHub.

| File | Job |
| :--- | :--- |
| `github`, `release`, `version` | the list of releases, and what counts as newer |
| `schedule` | once a day, also when the app is started ten times |
| `folder`, `download` | fetches a package to a folder only the user can open, and checks it |
| `patience` | how long a download waits before it tries to go on without a connection |
| `install` | which kind of installation this is, and how `dnf`, the installer or a new AppImage replaces it |
| `updater` | the step an update has come to. Everything goes through it |

A download can be paused, and waits by itself when the connection is lost. What has arrived stays, and
only the rest is asked for. The checksum at the end is still that of the whole file. When GitHub is
there but nothing gets on, the download has failed, and the strip offers to start it again.

The server passes each step on to the windows as an event, and `ui/src/shell/update_strip.rs` shows it.
Whatever a restart would interrupt takes a `Hold` (`ui/src/state/holds.rs`). While there is one, the
app only starts again when the user says so. New features that work in the background need one, too.

`desktop/src/restart.rs` starts the new version, which waits until the old one is gone.

## Rules that must hold

**Files are safe.**
- Paths inside a workspace go through `library::Folder`, which refuses everything that leads outside,
  symbolic links included.
- Every change names the version of the file it was made for, a fingerprint of its content. If the
  file has changed since, the server answers with a conflict and writes nothing.
- Files are written next to the original and then swapped in, so that a crash leaves the old one.
- What comes from outside is copied, never moved. What is deleted goes to a trash.

**Nobody else gets in.**
- Without a password, the server only answers to local names and refuses to start on a public address.
- Requests that change something must come from the app's own page.
- A sign-in can run out while somebody works. A request that is refused for that reason waits in `ui/src/api/door.rs`
  until somebody has signed in, and is then sent again. The sign-in page lies in front of the window, which stays as it
  is behind it, so nobody who asks for something has to know about it. Only what the browser fetches by its address,
  such as pictures, has to be fetched again by hand (`api::had_to_sign_in`).
- The interface may load nothing from the internet. Its content security policy enforces that.

**Updates are only installed when they are certain to be ours.**
- Lists and packages come over HTTPS, from this project's releases and nowhere else.
- A package without a SHA-256 from GitHub is refused, like one that does not match it.
- `--updated-from` and the last word of `--version` stay as they are. Versions that people have
  installed rely on them to start the next one.

**Positions in a PDF** are in points from the top left corner of the page as displayed. Only
`pdf::space` knows about rotation, and that PDF files count from the bottom.

**Changing the database** means appending to `MIGRATIONS` in `storage`. Published entries never change.

## Following a highlight through the app

1. `ui/src/pdf/pointer/` turns the mouse movement into a text selection, `actions.rs` into a `Draft`.
2. `ui/src/pdf/document.rs` shows it at once and queues it. `api/pdfs.rs` sends it with the version it
   was made for.
3. `server/src/routes/pdfs.rs` checks the version and passes it to `pdf::annotations`, which writes a
   standard annotation that other PDF readers show as well.
4. `library` swaps the new file in. The watcher notices, and `/api/events` tells every open window.

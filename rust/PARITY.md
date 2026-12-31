# How far the port is

Preview++ for Windows and Linux is meant to be the same app as
[the one for macOS](https://github.com/CptChangotra/PreviewPlusPlus): the same design, the same names, the
same behaviour, written in Rust. This list compares the two, part by part. It is the place
to look before calling something finished, and to tick off what gets done.

- **Same**: carried over from the Swift source and compared with it.
- **Works**: does its job, but has not been compared in detail yet.
- **Partly**: works, but something named here is missing.
- **Missing**: there is nothing yet.

The Swift files named here are in the repository of the macOS app. The last look at it was on 31 December
2026, at version 2.3.1, commit [`c942359`](https://github.com/CptChangotra/PreviewPlusPlus/commit/c942359).

## The window

| Part | Swift, in `Sources/PreviewApp` | Rust, in `crates/ui/src` | State |
| :--- | :--- | :--- | :--- |
| Islands, colours, light and dark | `ThemeHelpers`, `WorkspaceWindowView` | `shell`, `styles` | Same, see “Stand-ins” |
| Tab strip and tab menu | `TopTabBarView`, `TabStripDragController`, `ContextMenuBuilders` | `shell/tabs` | Works, with dragging, dropping into a split view, overflow and groups |
| Tabs that change windows | `AppCoordinator+TabTransfer`, `WorkspaceSessionController+TabTransfer`, `TabStripDragController+Windows` | `state/moving`, `shell/tabs/dragging/outside`, `desktop/window/pointer` | Works, see “Decided differently” |
| Split panes, panes without room | `WorkspaceWindowView+Layout`, `SplitPaneLayoutCalculator` | `shell/panes`, `state/splits`, `model/session` | Same |
| Tab switcher | `TabSwitcherOverlayView` | `overlays/switcher`, `state/switcher` | Same. Browsers keep Ctrl+Tab for themselves |
| Pills above a document | `NavigationPillView`, `WorkspaceDocumentControls` | `shell/pills` | Same |
| Menus and shortcuts | `PreviewCommands` | `commands` | Same, but for the list under “Decided differently” |
| Quick open | `QuickOpenAddressBar` | `overlays/quick_open` | Works, with the search on the whole computer |
| Search in the workspace, and on the whole computer | `WorkspaceContentSearchView`, `WorkspaceContentSearch` | `overlays/search`, `server/documents/search` | Works, with options, file types and copying. Results of a long search show up while it goes on |
| Names of buttons under the pointer | `ChromeButton` | `widgets/hover_label` | Same |
| All commands and shortcuts, to look through and to run | `ShortcutGuideView` | `overlays/shortcuts` | Same |
| Open Recent | `AppCoordinator`, `PreviewCommands` | `state/opened_files`, `storage/opened_files` | Same |
| Settings, eight tabs | `SettingsView` | `overlays/settings` | Same, and light or dark for the whole app |
| Light or dark for each kind of document | `DocumentAppearance`, `DocumentAppearanceChoices` | `model/settings/appearance`, `state/preferences` | Same. Code follows the choice for text |
| The wave between light and dark | `AppearanceSweep`, `SystemAppearanceWave`, `EPUBPageWave`, `InteractivePDFView+PageAppearanceWave` | `js/wave.js`, `state/look`, `pdf/dark_pages` | Same, see “Decided differently” |
| Ask | `AskButton`, `+Ask` | `ask` | Works |
| Welcome screen | `WorkspaceWindowView+Startup` | `shell/welcome` | Works, with recent files, books and the countdown |
| Bar and islands in full screen | `WorkspaceWindowView+FullScreen` | `shell/frame/full_screen` | Works |
| Focus Mode | `FocusBarView`, `setFocusMode` | `shell/frame/focus`, `state/focus_mode` | Works |
| Several windows, windows without a workspace | `AppCoordinator+Windows` | `state/window`, `desktop/window` | Works |
| Tab groups | `NewGroupSheet`, `WorkspaceStore+Groups` | `state/groups`, `shell/workspaces` | Works |
| Terminal | `PreviewTerminal`, `TerminalPanelView` | `terminal` | Works, in the desktop app only |
| Picture in Picture | `PictureInPictureView` | `shell/floating` | Works: details not compared |
| Tour | `TutorialCardView` | `tour` | Works |
| Own window frame with buttons in the island | `WindowChromeConfigurator` | `shell/frame`, `desktop/window/frame` | Works |
| Workspaces in the menu of the app's icon | `DockTilePlugIn`, `AppCoordinator` | `desktop/icon_menu` | Works: not tried on Windows yet, see “Decided differently” |
| Files dropped on the window | `WorkspaceWindowView`, `SidebarDropTargets` | `state/dropped` | Works |

## The left island

| Part | Swift, in `Views/Sidebar` | Rust, in `crates/ui/src/sidebar` | State |
| :--- | :--- | :--- | :--- |
| Files | `SidebarFileTreeRows` | `files` | Works, without Share, and Open With has no app icons |
| Pods | `SidebarFileTreeRows`, `+Pods`, `WorkspacePod` | `files/menu/pod`, `state/pods` | Same |
| Pages | `PDFPagesGridSpaceView` | `pages` | Same |
| Highlights and notes | `NotesAndHighlightsSpaceView` | `notes` | Same |
| Highlights and notes of a whole workspace | `WorkspaceHighlightsView`, `WorkspaceHighlights` | `notes/everywhere`, `state/highlights` | Same |
| Sections | `TableOfSectionsSpaceView` | `sections` | Same |
| Tabs | `VerticalTabsSpaceView` | `tabs` | Works: rows swap while dragging, the original draws a line |
| Moving through a list with the keyboard | `SidebarKeyList` | `steering` | Works |

## Notes

| Part | Swift, in `Sources/PreviewMarkdown` | Rust | State |
| :--- | :--- | :--- | :--- |
| Editor that shows the finished note while typing | `Editor/MarkdownEditorCoordinator+Live`, `MarkdownSyntaxHighlighter` | `live`, `ui/notes/editor` | Same |
| Notes, sections and paragraphs inside a note | `MarkdownExcerpt`, `MarkdownFileEmbed` | `markdown/excerpt`, `live/excerpt`, `ui/notes/embeds` | Same |
| Sound and videos inside a note, any file dropped | `EmbeddedMediaView`, `WorkspaceSessionController+Markdown` | `server/routes/media`, `ui/notes/attachments` | Same, with the player of the web view |
| Recording into a note | `NoteRecorder`, `RecordingFile`, `RecordingBar`, `NoteRecording` | `server/recordings`, `js/record.js`, `state/recording`, `shell/recording_bar` | Works, without transcripts |
| Slides | `MarkdownSlides`, `MarkdownSlidesView`, `SlidesWindow` | `markdown/slides`, `ui/notes/slides` | Works, over the window instead of in one of its own |
| Daily notes, templates, a selection moved to a new note | `MarkdownTemplate`, `WorkspaceSessionController+NewNotes` | `ui/notes/template`, `ui/notes/splitting`, `state/new_notes` | Same |
| Folded headings | `MarkdownFolding` | `live/folding`, `ui/notes/editor/folding` | Same |
| Find and Replace | `WorkspaceSessionController+Search`, `MarkdownEditorController` | `find/template`, `ui/notes/replacing` | Same, in code as well |
| Outgoing links, unlinked mentions, all tags | `NoteLinksView`, `WorkspaceLinkIndex+Links`, `LinkedTexts` | `links`, `ui/tools/links` | Same |
| PDFs inside a note | `EmbeddedPDF`, `EmbeddedPDFWebBridge` | `ui/notes/embeds` | Works, with resizing, selecting and highlighting |
| Lists, pairs, completion | `MarkdownList`, `MarkdownPairs`, `MarkdownAutocompleteEngine` | `ui/notes` | Same |
| Reading view, callouts, tables, code colours | `Rendering`, `CodeSyntaxHighlighter` | `markdown`, `highlight` | Same |
| Formulas | `Math` | `latex`, `ui/notes/math` | Same, and more: library and checker |
| Print and export as PDF | `MarkdownPrintSheetView`, `MarkdownPDFExporter` | `ui/print`, `desktop/window/printer` | Same, without the field for an author |
| Links that follow a renamed, moved or tagged file | `WorkspaceLinkRewriter`, `AppCoordinator+LinkUpdates` | `links`, `server/relinking` | Same |
| Vim keys | `VimKeys`, `VimMotions`, `VimTextView` | `vim`, `steering` | Works |

## PDF

| Part | Swift, in `Sources/PreviewPDF` | Rust | State |
| :--- | :--- | :--- | :--- |
| Reading, zoom, dark pages, selection | `PDFCanvas`, `PDFDarkMarks` | `pdf`, `ui/pdf` | Works |
| Highlight, underline, strike through, notes, ink, eraser | `PDFDocumentEngine+Annotations`, `PDFInkEraser` | `pdf/annotations`, `ui/pdf` | Works |
| Text boxes | `TextBoxController`, `TextBoxSettingsView`, `TextBoxVisibleStyle` | `fonts`, `ui/pdf`, `pdf/annotations/visible` | Works, with fonts, styles, frames, fills and defaults. Those of other programs keep their look when they are moved |
| Pictures on a page | `ImageObjectController` | `ui/pdf` | Works, with rotating, cropping and layers |
| Signatures | `SignaturePadView`, `SavedSignature` | `overlays/signature`, `state/signatures` | Works |
| Pages: add, delete, move, merge, extract, slide in | `PDFDocumentEngine+Pages` | `pdf/pages` | Works |
| Forms, and buttons that show and hide things | `PDFFormActions`, and PDFKit | `pdf/forms`, `ui/pdf/page/form` | Works. What a form calculates with JavaScript is left out |
| Bookmarks, Go to Page | `PDFDocumentEngine+Bookmarks` | `pdf/navigation/bookmarks`, `ui/pdf/actions/bookmarks` | Same |
| PDFs with a password | `LockedPDFView` | `pdf/rights`, `ui/pdf/locked` | Same |
| Redaction | `PDFRedaction` | `pdf`, `ui/pdf/redaction` | Works |
| Export flattened, convert to Markdown | `WorkspaceSessionController+DocumentExport` | `pdf`, `state` | Works |
| Rail with thumbnails | `MarkdownWorkspaceView`, settings | `ui/pdf` | Works |

## Books, pictures, graph, other files

| Part | Swift | Rust | State |
| :--- | :--- | :--- | :--- |
| Books | `EPUBReaderView`, `EPUBAppearancePanelView`, `EPUBSelectionReader` | `epub`, `ui/book` | Works, with the search through a whole book, bookmarks, printing and Copy with Source |
| Pictures, turned and cropped | `ImageViewerView`, `ImageCropView`, `ImageEditor` | `pictures`, `ui/picture` | Works, HEIC and TIFF included |
| Graph | `WorkspaceGraphView`, `GraphLayoutEngine` | `graph`, `ui/graph` | Same |
| Rich text | `RTFDocument` | `rtf`, `ui/notes/rich` | Works. Files with tables or footnotes are read-only |
| JSON | `PlainTextDocumentView` | `ui/notes/json` | Works |
| Previews in the file manager | `PreviewQuickLook` | `glance`, `packaging/fedora` | Works: tried without a real file manager |

## Command line and system

| Part | Swift | Rust | State |
| :--- | :--- | :--- | :--- |
| `ppp` | `PreviewCLI` | `cli` | Same, and `ppp serve` |
| Links that start with `previewplusplus:` | `AppCoordinator+DeepLinks` | `desktop/handover` | Works: not tried on a real desktop yet |
| Updates | | `update` | Only here |

## Stand-ins

What only exists on a Mac, and what takes its place:

| On macOS | Here |
| :--- | :--- |
| ⌘, ⌥, ⌃⌘X | Ctrl, Alt, Alt+Shift+X |
| Shortcuts that browsers keep for themselves | a second one with Alt, shown in the browser version only |
| Menu bar | the button at the top left, with the same menus |
| Liquid Glass | the same colours with a blurred background, solid without a graphics card |
| SF Symbols | icons that show the same, drawn anew, because Apple's are for Apple's systems only |
| San Francisco, New York | Adwaita Sans, and the system's serif font |
| The system's accent colour in links | a quiet blue |
| Reveal in Finder | Show in Files or in Explorer, or Download in a browser |
| ⌥⌘←/→ and ⌥⌘↑/↓, taken by other uses of Ctrl+Alt | Alt+Shift+←/→ and Alt+Shift+↑/↓ |
| ⌃G for Go to Page, taken by Go to Line | Alt+G |
| The menu of the app in the Dock | the right-click menu of its icon in the dash, the app menu, the taskbar or the start menu |

## Decided differently

Everywhere:
- A workspace always has a folder. On macOS it can do without.
- A tag becomes part of a file's name, as on macOS: “Essay #todo.md”. Here, links still find such a note
  by its name without the tag.
- What is copied with a link from the window of a group links to the file as its workspace would. macOS only
  writes the name of the file.
- A book in a Pod that is really a link to a file outside of the Pod is not shown. macOS shows it.
- The search in the workspace also looks into rich text and code. Scans that still have to be read do not
  hold up the pages behind them.
- Shift+Click chooses several files in a row, Alt+Click single ones, the middle button opens a new tab.
- Hidden islands wait in the outermost 6 pixels, not 14, because scroll bars are always visible here.
- On a phone, in the browser version, the islands lie on top of the document for want of room.
- Split views stop where a pane would get too narrow, and say so.
- A tab that is pulled out of its window leaves its name at the window's edge, because a page cannot draw anything
  outside of its window. On Wayland and in browsers no window knows where the pointer is before the tab is let go: the
  line that shows where it will arrive is left out, and on Wayland the system chooses the place of a new window.
- With more tabs than fit, the strip scrolls to the open one by itself.
- A file from elsewhere whose tab moves into the window of a workspace is put on the workspace's list.
- In full screen the bar opens at the very top, because there is no menu bar above it.
- Focus Mode is Alt+Shift+B. Everything around the document goes and comes at once, as islands do here, because a
  document that follows a gliding edge would be laid out anew for every picture of it. A tap on the upper edge opens the
  strip on a touch screen. A workspace that the countdown opens begins in the mode it was left in.
- The wave between light and dark is what browsers call a view transition. One that has none, such as the web view of
  an older Linux, shows the new look at once.
- The window has the buttons of other windows on GNOME, on the right: minimize, maximize and close. Full
  screen is F11 and in the View menu.
- The window can be moved by every empty spot at its upper edge, and some of it stays empty however many
  tabs there are. A double click there maximizes it.
- Open File… and Open Workspace… are two commands (Ctrl+Shift+O and Ctrl+Alt+O). A dialog of GNOME or Windows offers files or
  folders, never both.
- The menu of the app's icon needs an icon that the system knows. The AppImage has one after “Add to the App Menu”. On
  Fedora, the app puts an entry with the workspaces into `~/.local/share/applications`, in place of the one of the
  package, for as long as there are any. On Windows they are a list of tasks.
- The search on the whole computer looks at documents, desktop and downloads first, then at the rest of
  the home folder, four folders deep. In a container it stays in the documents.

PDFs:
- Slide In copies the chosen PDF into the workspace first.
- Whatever makes a new file asks for its name and folder in one dialog. A name that is taken gets a number.
- Colours are chosen in a small window of the app. “More Fonts…” is left out.
- Fonts that are missing are replaced by similar ones.
- Marks can be selected and deleted by clicking on them.

Notes and rich text:
- Recordings are Ogg files with Opus, which every browser can make and play. macOS makes M4A files, which play here as well.
- The window that records has to stay open. Closing it ends the recording, which still ends up in the note. On macOS the
  app itself records.
- Any file can be dropped into a note, and scripts and programs open in no other app by a click: the app only shows where
  they are, as on macOS.
- Printing asks for a title but not for an author, which a printer's dialog cannot store.
- The width in `![[file.pdf|300]]` only changes the picture that is shown before the PDF is loaded.
- Rich text with tables or footnotes opens read-only. On macOS, saving it loses them.
- Vim keeps Ctrl+W, D, U, F, B and R only while nothing is being typed.

Books:
- Three clicks and a highlight mark that paragraph only. On macOS, the first words of the next one
  are marked as well.

Pictures:
- HEIC needs a decoder: `libheif-freeworld` from RPM Fusion on Fedora, the “HEIF Image Extensions” on
  Windows. Without it the app says so.
- Text in SVG pictures is not recognised.

Files from elsewhere:
- The desktop app opens dropped PDFs where they lie. Other kinds are copied into the workspace. A
  browser copies everything, because it is never told where a file comes from.
- There is no “Share…”, and copied files can be pasted into other programs in the desktop app only.
- On Windows, files cannot be dragged from the app's list into other programs. Copying them works.

## Not there

- Translating PDFs, notes and texts. macOS does it with a translator of its own, on the computer. Linux and Windows offer none to apps,
  and one from the internet would see what you read.
- Transcripts of recordings. macOS writes down what was said with speech models of its own. Windows' own understands
  short commands rather than lectures, and Linux has none.
- “Author” in the print sheet, “Share…”, “More Fonts…” and app icons in Open With, for the reasons above.
- A copy of files from elsewhere, for when the original is gone. macOS keeps one in a cache. Here such a
  tab says that its file is missing.

## Only here

The code editor for any language, the libraries of formulas and diagrams with their checkers, text recognition from the menu, updates from inside the app, “Import Files…” and
“Import Folder…”, the question whether to go on after a crash, a switch in the settings that opens new windows in Solo without the countdown, one for the graphics card, rectangles, ellipses, lines
and arrows as tools of their own, light or dark for the whole app, shortcuts that put `$`, quotes and brackets around selected words in a note, and the version for the browser.

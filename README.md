# CleanNotes

A notes app written in Rust that looks and behaves like Apple Notes, with pluggable sync: **Amazon S3** (or an S3-compatible service) or a **SQLite database** file.
The desktop app is built on [egui/eframe](https://github.com/emilk/egui), like its sibling [CleanCalendar](../CleanCalendar); the [iPhone app](#iphone-app) is SwiftUI and UIKit on the same Rust core.

## Features

- **Three panes like Apple Notes:** folders (per account, nested, with note counts), the notes list (title, time and first line, in sections: Pinned, Today, Yesterday, Previous 7 Days, Previous 30 Days, months, years), and the note. A **gallery view** shows notes as thumbnails (double-click opens one).
- **The macOS 26 look:** the sidebar floats as a rounded panel with the selected folder as a yellow pill; the list has a header with the folder's name and note count and a round "…" menu (list or gallery, sort, group by date, note counts), with large date sections; the toolbar has round glass buttons (New Note, "…" note menu, Search, which opens into a field) and a capsule with Aa, checklist and link.
- **Rich text editor** with Apple Notes' paragraph styles: Title, Heading, Subheading, Body, Monospaced, bulleted (•), dashed (–) and numbered lists, checklists, and block quotes; bold, italic, underline, strikethrough and links. Lists indent and outdent (Tab / Shift+Tab), list items move up and down, and checked items can sort to the bottom. Typing `- `, `* `, `1. ` or `[] ` at the start of a line starts a list. Plain URLs and `#tags` are highlighted; links open on click. On macOS the editor takes the system's text keys as Apple Notes does: ⌃A/⌃E (paragraph start/end) and the other Emacs-style ⌃ keys (⌃K/⌃Y, ⌃T, ⌃O, …), ⌥↑/⌥↓ by paragraph, ⌘⌫ to the line's start, and Home/End/Page keys that scroll; double- and triple-clicks select a word or paragraph as the button goes down, and dragging from there extends by words or paragraphs.
- **Images:** "Attach Image…" in the note's "…" menu or the editor's right-click menu, dropping picture files on the window, or pasting a picture (Ctrl+V) puts it in the note on a line of its own, as large as it is but no wider than the text. Double-click a picture to open it in the system's viewer. Pictures (PNG, JPEG, GIF, WebP, BMP; HEIC is kept but shown as a box) are copied into the data folder, named by their content, and sync with the note (see [Sync](#sync)). A locked note's pictures are encrypted too (see Locked notes).
- **Files (PDFs, documents, audio, …):** "Attach File…" in the note's "…" menu or the editor's right-click menu (on the iPhone, the paperclip above the keyboard), dropping files on the window, or pasting copied files puts each one in the note on a line of its own, as a link with its name (`[boarding-pass.pdf](attachments/<sha256>.pdf)`). Clicking it opens the file in the system's app for it (on the iPhone, in Quick Look), from a copy in the temporary folder, so the attachment itself is never changed. Files are kept and synced like pictures, up to 100 MB each. A locked note's files are encrypted like its pictures; to open one, it is decrypted into that temporary copy, which is removed on Lock Now and the next start.
- **The Aa menu** (B I U S on top, paragraph styles shown in their own style below), checklist and link buttons in the toolbar, the note's "…" menu (pin, find, move, duplicate, copy as Markdown, delete), and a right-click menu in the editor.
- **Find in note** (Ctrl+F, with match count and next/previous) and **search all notes** from the toolbar (every word must match; matches are highlighted in the note).
- **Folders:** new (Ctrl+Shift+N or the New Folder button at the top of the sidebar), rename (double-click), delete (notes go to Recently Deleted), subfolders, drag notes onto a folder, or "Move to" from a note's menu, also into another account. **Drag a folder** onto another folder to nest it there, or onto an account's name to move it to the top level (also "Move To" in the folder's right-click menu); it takes its subfolders and notes along, into another account too. A name already used there gets a number ("Work 2").
- **Locked notes:** "Lock Note" in a note's "…" menu or right-click menu encrypts it with a password you choose (with several notes selected, "Lock N Notes" in the right-click menu or the toolbar's lock button locks them all at once) (set the first time, with a hint; change it in Settings → Locked Notes). As in Apple Notes, a locked note's title stays visible in the list; its text is encrypted with AES-256 and an HMAC check, under a key made from the password with Argon2id, and it is stored and synced only in that form, so sync services never see it. One password opens every locked note until Lock Now, 15 minutes without use, or quitting; passwords are never saved (except, on the iPhone, in its keychain behind Face ID, if you turn that on). A locked note edited on two devices at once is kept as two notes. If the password is forgotten, locked notes can't be recovered.
  **Pictures in locked notes** are encrypted as well: each one with a random key of its own (AES-256 and an HMAC check), in a file named by its encrypted bytes (`<sha256>.enc`), whose key is written only in the note's encrypted text (`![](attachments/<sha256>.enc#<key>)`). So only someone who can open the note can see its pictures, changing the password needs no picture encrypted again, and syncing carries the encrypted files without the password (the sealed note lists their names, not their keys). Pictures are decrypted in memory to be shown, never written out; for the same reason a locked note's picture doesn't open in the system's viewer on double-click. Locking a note encrypts its pictures (a note whose pictures haven't synced to this device yet can't be locked until they arrive), and Remove Lock turns them back into plain pictures. The plain copies of a picture that was in the note before it was locked stay in the data folder, and on the sync service if they were synced, since other notes may show them too. Older versions of CleanNotes open locked notes with pictures but can't show those pictures.
- **All Notes** at the top of the sidebar once there is more than one folder: every note of every account in one list, each with its folder.
- **Recently Deleted** per account: notes stay 30 days, can be recovered, and can't be edited until they are (as in Apple Notes).
- **Tags:** `#words` in notes become tags in the sidebar; a new note made in a tag carries it.
- **Pinning, duplicating** (Ctrl+D), **copy as Markdown**, and a clipboard that keeps formatting within the app.
- **Edit as Markdown** (Ctrl+Shift+E, or the note's "…" menu): notes show as the Markdown they're stored as, in a plain text field, and what you type there is saved as written. It stays on for every note until turned off.
- **Settings** (⚙ or Ctrl+,), laid out like Apple Notes': default account, sort notes by (date edited, date created, title), new notes start with (Title, Heading, Subheading, Body), sort checked items (manually or automatically), default text size, group notes by date, show note count, and how often synced accounts check for changes. **Accounts** adds (+) and removes (−) sync accounts.
- **Import from Evernote:** Settings → Import → "Import from Evernote…" (or drop `.enex` files on the window) adds the notes of Evernote export files, also those made from Apple Notes, to an account of your choice, keeping their dates and formatting (headings, lists, checklists, monospaced text, tables, links). Each notebook (the file's name) becomes a folder, and its tags become #tags; in exports where every note has exactly one tag, as in those made from Apple Notes, that tag is the note's folder. Pictures become the note's own images, where they were; other attachments (PDFs, audio, …) become the note's own files, linked by their names, and sync with it (notes imported by earlier versions, which linked to such files in the data folder, are changed to match on the next start). Importing a file again skips the notes already imported.
- **CleanPassword's passwords:** if an S3 account's bucket also holds a [CleanPassword](../CleanPassword) vault (in the notes' folder, or in `CleanPassword/`), the sidebar gets a **CleanPassword** section: All Passwords, Codes, the vault's folders and its Recently Deleted. Unlock it with the master password and its logins and secure notes show as in Apple's Passwords app (user name, password, verification code with its countdown, websites, passkeys, fields, notes and earlier passwords), with copy buttons; a copied password leaves the clipboard after 90 seconds. Items can be selected together (Ctrl+Click, Shift+Click, Ctrl+A) and deleted (Delete, Ctrl+Backspace, the toolbar's trash or the right-click menu) to CleanPassword's Recently Deleted, then recovered (or Ctrl+Z) or deleted permanently; editing them is CleanPassword's. It locks after 15 minutes without use, on Lock Now, and on quitting. See [CleanPassword](#cleanpassword).
- Empty new notes are thrown away when you leave them, as in Apple Notes.
- Follows the system's light and dark mode and uses the platform's fonts (Segoe UI and Consolas on Windows, San Francisco and Menlo on macOS, DejaVu on Linux).

## Running

```sh
cargo run            # debug
cargo run --release  # optimized; no console window on Windows
cargo test --workspace  # the core, the desktop app and the bindings
```

Set `CLEANNOTES_DATA=<dir>` to keep the data in a folder of your choice, `CLEANNOTES_SEED=1` (with an empty data folder) to start with example notes, and `CLEANNOTES_THEME=light|dark` to override the system's appearance.

On Windows, `build.rs` embeds `assets/CleanNotes.ico` and version information in the executable. The icon is drawn in code (`src/app_icon.rs`); `cargo test app_icon::tests::write_exe_icon -- --ignored` regenerates the file.

## Downloads

The [Build workflow](.github/workflows/build.yml) runs on GitHub Actions when a tag like `v0.2.0` is pushed (`git tag v0.2.0 && git push origin v0.2.0`), or by hand from Actions → Build → Run workflow. The builds are the run's artifacts (Actions → the run → Artifacts), and a tag's are also attached to a GitHub release.

- **Windows:** `CleanNotes.exe`, nothing to install.
- **macOS:** `CleanNotes.dmg` with the app for Apple silicon and Intel Macs (`macos/make-app.sh` makes it on a Mac). With the repository's signing secrets it's signed with a Developer ID and notarized, so it opens like any downloaded app (see [Signing the Mac app](#signing-the-mac-app)); without them it's signed ad hoc, and the first time macOS asks to allow it in System Settings → Privacy & Security.
- **iPhone:** `CleanNotes-unsigned.ipa`. iPhones only run signed apps: install it with a tool that signs it with your Apple ID, such as [Sideloadly](https://sideloadly.io) or [AltStore](https://altstore.io) (with a free Apple ID, it has to be signed again every 7 days). `CleanNotes-Simulator.zip` runs in Xcode's iOS Simulator. TestFlight or App Store builds would need a paid Apple Developer account's certificate in the workflow's secrets.

**Updates:** **Check for Updates…** (on macOS in the menu bar's CleanNotes menu, on Windows in Settings → General) asks GitHub for the latest release and compares it with the build's own tag (a release build knows its tag; `build.rs` stamps it). If a newer one is out, **Install and Relaunch** downloads that platform's file from the release, checks its SHA-256 against the one GitHub lists, puts it in place of the running app (the `.exe`, or the `.app` bundle the app runs from), and starts it once CleanNotes has quit and saved. Only the app is replaced: the notes, settings and caches in the data folder, and the accounts' sign-ins in the system's credential store, are where they were. On macOS the app must be in a folder you can write to (such as Applications), not running from the disk image. A Mac app signed ad hoc is, to the keychain, a different app after every update, so macOS asks whether it may use the CleanNotes sign-ins: choose Always Allow. One signed with the Developer ID stays the same app, so after the first signed version that's asked no more. Drafts and pre-releases aren't offered.

### Signing the Mac app

The Build workflow signs the Mac app with your Apple Developer ID and has Apple notarize it when the repository has these secrets (Settings → Secrets and variables → Actions → New repository secret). Without them it's signed ad hoc, as before.

1. **The certificate.** In Xcode → Settings → Accounts → your team → Manage Certificates…, add (+) a **Developer ID Application** certificate (or make one at [developer.apple.com](https://developer.apple.com/account/resources/certificates/list); only the team's Account Holder can). In Keychain Access → My Certificates, right-click "Developer ID Application: …" → Export…, as a `.p12` file with a password. Then:
   - `MACOS_CERTIFICATE`: the file in base64 (`base64 -i Certificates.p12 | pbcopy`)
   - `MACOS_CERTIFICATE_PASSWORD`: its password
2. **Notarization.** In [App Store Connect](https://appstoreconnect.apple.com/access/integrations/api) → Users and Access → Integrations → App Store Connect API → Team Keys, generate a key with the Developer role, and download it (`AuthKey_….p8`; it can be downloaded only once). Then:
   - `APPLE_API_KEY`: the `.p8` file's text (`pbcopy < AuthKey_XXXXXXXXXX.p8`)
   - `APPLE_API_KEY_ID`: the key's ID
   - `APPLE_API_ISSUER`: the Issuer ID, above the list of keys

`macos/import-certificate.sh` puts the certificate in a keychain of its own on the runner, and `macos/make-app.sh` signs the app with it (with the hardened runtime and a secure timestamp), signs the disk image, has Apple notarize it (`notarytool`, a few minutes) and staples the ticket to it. A build whose notarization is refused fails, with Apple's log. To make a signed build on your own Mac, run `make-app.sh` with `MACOS_SIGN_IDENTITY` set to the certificate's name (and the three `APPLE_API_…` variables to notarize).

## iPhone app

`ios/` is the iPhone app: native SwiftUI and UIKit for the screens, so it looks, scrolls and responds like Apple Notes. It shares everything else with the desktop app through the Rust core (`core/`), which it calls through [UniFFI](https://mozilla.github.io/uniffi-rs/) bindings (`ffi/`). That includes the notes, folders and accounts, the list and its sections, Markdown, the editing engine behind the text view, locked notes, storage and sync. Both apps read and write the same notes, and sync with each other through an S3 account.

### Building

On a Mac with Xcode 15 or later, [rustup](https://rustup.rs) and [XcodeGen](https://github.com/yonaskolb/XcodeGen) (`brew install xcodegen`):

```sh
ios/build-rust.sh          # the Rust core as an XCFramework, and its Swift bindings
cd ios && xcodegen         # makes CleanNotes.xcodeproj from project.yml
open CleanNotes.xcodeproj  # choose your team under Signing, then Run
```

Run `build-rust.sh` once before `xcodegen`, since the project includes the generated `Generated/cleannotes_ffi.swift`. After that, Xcode runs the script before every build: a debug Rust build for Debug and a release build for Release. Set `CLEANNOTES_SEED=1` in the scheme's environment to start with example notes.

**Tests:** ⌘U in Xcode, or `xcodebuild test -project CleanNotes.xcodeproj -scheme CleanNotes -destination 'platform=iOS Simulator,name=iPhone 16'`. `ios/CleanNotesTests` drives the real text view and the Rust engine together, typing as the keyboard does (lists started and ended, Backspace, emoji, undo, checklist commands, list markers, sharing), and checks after each edit that the two agree. The Build workflow runs them with every build (each tag, or by hand). The engine's side of the same cases is in `cargo test` (`ffi/src/lib.rs`).

### What it does, as in Apple Notes

- **Folders:** each account's folders with note counts (nested, collapsible accounts), Recently Deleted, tags, and All Notes once there are several folders. New Folder and the compose button are in the bottom toolbar. **Smart Folders** (New Folder → New Smart Folder) gather the notes of every folder that pass their filters: #tags (any or all of them), checklists (any, with unchecked items, all checked), pinned, locked, and edited today or in the last 7 or 30 days; touch and hold one to edit it. They're kept on the device, with the settings. Swipe a folder to delete it, or touch and hold to rename it, add a subfolder or move it (Move). Drag a folder onto another to nest it there, or onto an account's name to move it to the top level. Search there looks through every note: results come as **Top Hits** (notes whose title matches) and **Notes**, with the line where the words are found and the words in bold, and a note opened from them shows its matches (also when searching a folder's list).
- **Notes list:** large title, date sections (Pinned, Today, Yesterday, Previous 7 Days, …; tap a section's header to fold it away), each note's title, time, first line and (in mixed lists) folder. Swipe right to pin. Swipe left to delete or move. Touch and hold for a preview and a menu (pin, lock, share, move, duplicate, delete). The "…" menu switches to the gallery view, selects several notes (Move, Delete, Recover All in Recently Deleted), and sets sort and grouping. The bottom toolbar shows the note count and the compose button. Pull down to sync; **shake to undo** deleting notes.
- **Note:** the date on top, then the rich text with the same paragraph styles as the desktop: titles, headings, lists, checklists you tick by tapping the circle, quotes and monospaced. While typing, undo, redo and Done are in the navigation bar, and the keyboard bar has Aa, checklist, indent, **photo** (the system photo picker; photos are saved upright as JPEG so every device can show them) and link. Pasting a picture attaches it too, and pictures synced from other devices show as they arrive. **Aa** replaces the keyboard with the format panel (styles, B I U S, lists, indents). The usual iOS editing works: autocorrect, dictation, the edit menu, ⌘B/⌘I/⌘U and ⌘Z on a keyboard, and shake to undo typing. The edit menu also has Format (B I U S), Add Link, Move Up and Down for list items, and a checklist's Check All, Uncheck All, Move Checked to Bottom and Delete Checked Items. A hardware keyboard has Apple Notes' shortcuts: ⇧⌘T Title, ⇧⌘H Heading, ⇧⌘J Subheading, ⇧⌘B Body, ⇧⌘M Monospaced, ⇧⌘7/8/9 lists, ⇧⌘L checklist, ⇧⌘U mark as checked, ⌘' quote, ⌘] and ⌘[ indent, ⌘K link, ⌃⌘↑/↓ move items. "…" has Find in Note (the system find bar), the checklist actions (in a checklist), Move, Pin, Lock, Print and Delete. **Tables** (the Table button in the toolbar and keyboard bar, ⌥⌘T, or the edit menu) are the same as the desktop's: each row shows as a box with its cells one under another, since the phone is too narrow for the columns side by side; the Table menu adds and deletes rows and columns, turns on a header row or column, and goes to the next cell (Tab and ⇧Tab on a keyboard), and Return in a cell is a new line in it. Recently Deleted notes can be read and recovered but not edited. Swipe from the left edge to go back.
- **Tab notes:** browser tabs that [CleanTabs](../CleanTabs) saved as notes (under `Tabs/` in an S3 account) show as previews of their pages, as on the desktop. The note has a card above its text: the page's picture, large and rounded (or the site's name on a soft background while there's none), its title and address, and **Open in Browser**; tapping the picture opens the page too. Only the text below the card is edited, and saving puts the page back on top, so the note keeps CleanTabs' format. In the notes list a tab note shows the page's title, its site instead of the first line, and its picture on the right; in the gallery the picture (or the site) is the card; touch and hold previews the page with the text. Sharing one sends its title and address, then the text. A locked tab note is a regular locked note until it's opened.
- **Home Screen quick action:** touch and hold the app's icon for **New Note**, as in Apple Notes.
- **Share into a note:** in any app's share sheet, **Notes** (CleanNotes' icon) opens Apple Notes' card: Cancel and Save on top, a field to type in (text shared from another app is already in it), and the link (with the page's title and picture), pictures and files being shared. **Choose Note** is New Note or any note (most recent first, with search), and a new note's **Folder** can be chosen (the last one chosen is remembered). On Save, what was typed goes first, then the link, then pictures and files, as the note's own attachments. A new note with nothing typed is named after the page shared, and in an existing note everything is added at the end as body text. Locked notes can't be chosen. The extension (`ios/CleanNotesShare`) doesn't open the notes itself, since the app may be using them: it leaves what was shared in the App Group's inbox (`ios/Shared/ShareInbox.swift`), and the app adds it the next time it comes to the foreground ("Added to “Reading list”."), and syncs it from there. The app leaves its list of notes and folders there for the extension whenever it goes to the background. The app and the extension need the App Group `group.com.cleannotes.CleanNotes`, which Xcode's automatic signing adds. The unsigned .ipa is signed ad hoc with it, so Sideloadly and AltStore can give it a group of their own (AltStore's, listed under `ALTAppGroups`, is found too).
- **Spotlight:** searching from the Home Screen finds notes by their title, text, folder and #tags, and tapping one opens it in the app. Notes in Recently Deleted aren't found, and a **locked note** is found by its title only (its text and tags never leave the app, even while it's unlocked). The index follows the notes as they change, sync or are deleted, sending the system only the notes that changed (it remembers a digest of each entry in the app's Caches folder).
- **Shortcuts and Siri:** the Shortcuts app has **New Note** (opens a new note, optionally in a folder), **Create Note** (makes a note from text without opening the app; the first line is the title, and the text stays as written, so `# ` doesn't make a heading), **Append to Note** (adds text to the end of a note, on a line of its own, continuing a list or checklist it ends with), **Open Note**, **Open Folder** and **Find Notes** (returns the notes with every word searched for). Siri knows them without any setup: "New note in Notes", "Open *note* in Notes", "Add to *note* in Notes", "Search Notes" (*Notes* is the app's name on the Home Screen). Locked notes can be found and opened, but not changed, from Shortcuts, since a shortcut can run without anyone at the phone.
- **Locked notes** with the same password and encryption as the desktop, and **Face ID** (or Touch ID) as in Apple Notes: turn on "Use Face ID" in Settings → Password and the password is kept in the keychain, on this iPhone only, readable only after Face ID (enrolling another face forgets it). It's off until you turn it on. **Settings** has the same options, and the accounts: **Add S3 Account** checks the bucket as the desktop does (optionally with an encryption key), and **Change Access Key** gives an account new keys. Any account but the last can be removed, *On My iPhone* too (its notes are deleted for good; the confirmation says how many), and it can be added back, empty, from Settings. SQLite syncing is only in the desktop app, since a database file needs a shared folder.
- **CleanPassword's passwords**, as on the desktop: when an S3 account's bucket holds a [CleanPassword](../CleanPassword) vault, the Folders screen gets a **CleanPassword** section (All Passwords, Codes, the vault's folders and Recently Deleted; a lock in its header while locked, a spinner while it unlocks or syncs). Any of them asks for the master password first. The lists look like Apple's Passwords app (each item's badge, name and user name; Codes with each code and a ring counting down its seconds), with search and pull to refresh. Swipe left to delete an item to Recently Deleted; there, swipe right to recover it, or left to delete it permanently (after asking); "…" → Select Items does several at once. Touch and hold to copy the user name, password or verification code, or open the website. An item shows its user name, password (dots until tapped), verification code with its countdown, websites, passkeys, fields (hidden ones as dots), notes and earlier passwords, each with a copy button. Copies stay on this iPhone (not Universal Clipboard), and a copied password, hidden field or earlier password leaves the clipboard after 90 seconds. Editing items is CleanPassword's. The vault locks after 15 minutes without use, after 5 minutes in the background, on "…" → Lock CleanPassword, and with the Folders screen's Lock Now; its screens are hidden in the app switcher. There's no Face ID for it, as on the desktop.

### How the text view uses the shared editor

The note is a `UITextView` (TextKit 1) whose text is the editing engine's document, positions converted to UTF-16 as UIKit counts them (`ffi/src/lib.rs`, `NoteEditor`). Every edit goes to the engine first:

- **Plain typing** (the engine confirms the result is exactly what the text view would make) is left to the text view, so the keyboard's autocorrect, predictions and marked text work as in any app.
- **Edits that change paragraphs** are refused and the note is shown again from the engine. These include Return continuing or ending a list, `- ` / `* ` / `1. ` / `[] ` starting one, Backspace taking a list style off, pasting several lines, and anything from the Aa panel. This is the same code the desktop editor runs (`core/src/editing.rs`, `Editing::replace_range`).
- If the text view ever changes its text without saying how, the engine catches up from a diff.

List markers, checklist circles, quote bars and code backgrounds are drawn in the margin by a layout manager (`ios/CleanNotes/NoteTextView.swift`).

A tab note's editor holds only the text below its page (`Editing::for_note` in `core/src/editing.rs`, which the desktop editor uses too); `NoteEditor::tab_page` gives the page, and saving puts it back on top. The card (`ios/CleanNotes/TabViews.swift`) is a view inside the text view, above the text's top inset, so it scrolls with the text; touches on it don't reach the text.

## Keyboard shortcuts

Ctrl on Windows and Linux is ⌘ on macOS.

| Keys | Action |
|---|---|
| Ctrl+N | New note |
| Ctrl+Shift+N | New folder |
| Ctrl+Alt+F | Search all notes |
| Ctrl+F | Find in note (Enter / Shift+Enter, Ctrl+G / Ctrl+Shift+G for next / previous) |
| Ctrl+Shift+E | Edit as Markdown, or back to rich text ("Edit as Rich Text") |
| Ctrl+1 / Ctrl+2 | List / gallery view |
| Ctrl+Alt+S | Show or hide folders |
| Ctrl+D | Duplicate note |
| Ctrl+Backspace (Delete or Backspace in the list) | Delete note |
| Ctrl+Z, Ctrl+Shift+Z (in the list or sidebar) | Undo, redo deleting notes: they come back pinned and dated as before |
| ↑ / ↓, Enter or Tab | Move through the list, go into the note |
| Ctrl+Click, Shift+Click, Shift+↑/↓, Ctrl+A (in the list) | Select several notes: add or remove one, or a range; then delete, move (drag or "Move to"), pin or copy them together |
| Ctrl+, | Settings |
| Ctrl+Shift+T / H / J / B | Title / Heading / Subheading / Body |
| Ctrl+Shift+M | Monospaced |
| Ctrl+Shift+7 / 8 / 9 | Bulleted / dashed / numbered list |
| Ctrl+Shift+L | Checklist |
| Ctrl+Shift+U | Mark as checked |
| Ctrl+' | Block quote |
| Ctrl+B / I / U, Ctrl+Shift+X | Bold / italic / underline, strikethrough |
| Ctrl+K | Add link |
| Ctrl+] / Ctrl+[ (Tab / Shift+Tab in lists) | Indent / outdent |
| Ctrl+Alt+↑ / ↓ (⌃⌘↑ / ↓ on macOS) | Move list item up / down |
| Ctrl+Z, Ctrl+Shift+Z or Ctrl+Y | Undo, redo |
| Ctrl+Alt+Shift+C | Copy as Markdown |
| Ctrl+= / Ctrl+- / Ctrl+0 | Bigger / smaller / default text |

## Notes are Markdown

The editor works on a rich-text document, but notes are stored as Markdown, one line per paragraph, so they read the same in any text editor:

| In the note | Markdown |
|---|---|
| Title / Heading / Subheading | `# `, `## `, `### ` |
| Monospaced | a fenced code block |
| Bulleted / dashed / numbered list | `* `, `- `, `1. ` (four spaces per indent level) |
| Checklist | `- [ ] ` and `- [x] ` |
| Block quote | `> ` |
| Bold, italic, strikethrough, underline | `**…**`, `*…*`, `~~…~~`, `<u>…</u>` |
| Link | `[text](url)` |
| Image | `![](attachments/<sha256>.<ext>)` |

Characters that would read as markup are escaped. Markdown written elsewhere is read leniently (`+` bullets, `_italic_`, `__bold__`, deeper headings, `1)`, any indentation). See `src/markdown.rs`.

## Sync

Like Apple Notes, every folder belongs to an **account**: *On My PC* (only on this computer) or a synced one. Add accounts under **Settings → Accounts → +**, and remove them with **−**. *On My PC* can be removed too, as long as another account is left: its notes are deleted for good (the confirmation says how many), and it can be added back, empty, from **+**. Each one shows in the sidebar with its own folders and Recently Deleted.

Earlier versions could also sync with Bitwarden, iCloud (CloudKit) and Standard Notes. Those are gone: an account of one of them becomes a folder named after it in *On My PC*, with its folders and notes as they were here, and its saved sign-in is deleted. Nothing on the service itself is touched.

### Amazon S3

Notes go into a folder of your choice in an S3 bucket, as Markdown files any tool can read. S3-compatible services (Cloudflare R2, MinIO, …) work too, if they support conditional writes:

```text
<folder>/head                  rewritten with every change, so other devices notice cheaply
<folder>/notes/<id>.md         a note: YAML front matter (id, folder, dates, pin, tags), then its Markdown
<folder>/folders/<id>.json     a folder: its path, e.g. ["Work","2026"]
<folder>/attachments/<name>    a picture a note shows, named by its SHA-256 (as in the note's Markdown)
```

1. In the AWS console, create a bucket (keep "Block all public access" on; turning on versioning keeps old versions of notes as a backup).
2. In IAM, create a user without console access, with an inline policy that allows only `s3:ListBucket` on `arn:aws:s3:::BUCKET` and `s3:GetObject`, `s3:PutObject`, `s3:DeleteObject` on `arn:aws:s3:::BUCKET/*`, and create an access key for it ("Application running outside AWS").
3. In CleanNotes, **Settings → Accounts → + → Amazon S3**: enter the account name, bucket, region, folder and access key. Adding the account checks that the key can list, read and write the folder, and that the service refuses outdated writes. The key is kept in the system's credential store.

An object's ETag is its revision: updates are written with `If-Match` and new notes with `If-None-Match: *`, so S3 refuses a save based on an outdated copy and the sync engine merges instead. A note deleted for good leaves a small tombstone file (cleaned up after 30 days), so a delete loses to an edit made elsewhere. When nothing changed, a sync is a single `HEAD` request on `head`; otherwise the folder is listed and only changed notes are downloaded, several at once. Everything is listed at least every 15 minutes. A `.md` file without front matter put into `notes/` by hand shows up as a note.

**Pictures** are uploaded (with `If-None-Match: *`: one already there is the same picture) just before the note that shows them, so another device never gets a note without its pictures. They're downloaded after the notes, only those this device doesn't have, and kept only if their content matches their name. A note whose pictures haven't arrived shows a box in their place, and syncs keep fetching them, even when nothing else changed.

**Encryption (optional):** enter an **encryption key** (a passphrase) when adding the account, and notes and folders are encrypted on your computer before upload, so S3 and anyone with access to the bucket see only ciphertext. The key is made from the passphrase with Argon2id (46 MiB, 3 passes, as CleanPassword's master key; folders set up by earlier versions keep their 64 MiB, since the costs are stored with them); its random salt and a check value are in `<folder>/encryption.json`, so every device with the same passphrase gets the same key, and a wrong one is refused. Each file is XChaCha20-Poly1305 with a random nonce, bound to its file name. Pictures are encrypted the same way (as bytes), under names that are an HMAC of their content hash, so the bucket's listing doesn't reveal which (known) pictures are there. Only the key is saved, in the credential store, never the passphrase. Other devices must enter the same key; one without it sees the notes as unreadable and leaves them alone. If the passphrase is lost, the notes can't be recovered. Notes already in a folder before encryption is turned on stay readable and are encrypted the next time they're saved. Without an encryption key, notes are stored as plain Markdown (locked notes stay encrypted either way).

Requests are signed with AWS Signature V4 by the app itself, with the S3 client CleanNotes shares with CleanPassword (`bucket/`, see [Code layout](#code-layout)), sent on the same blocking HTTP client as the other backends.

### CleanPassword

[CleanPassword](../CleanPassword), the password manager whose vault lives in your own S3 bucket, can share a bucket (and even a folder) with CleanNotes. Whenever the S3 accounts change, and every 10 minutes, CleanNotes looks for `vault.json` with each S3 account's access key: in the account's notes folder first, then in `CleanPassword/` at the top of the bucket. When it finds one, the **CleanPassword** section appears in the sidebar; when the vault is gone, so is the section.

```text
<folder>/vault.json   the vault's id, Argon2id settings and salt, and its key sealed with the master key
<folder>/vault.bin    every item, sealed with the vault key
```

CleanNotes doesn't carry its own copy of that format: it uses CleanPassword's core (`cleanpassword-core`, a git dependency pinned to a revision, built with this repository's `bucket/` as its S3 client), and is simply another device of the vault. (Vaults of CleanPassword's first format, an object per item, aren't found; CleanPassword itself no longer opens them either.)

- **Unlocking** joins the vault with the master password, as a new CleanPassword device would (Argon2id with the vault's settings, refused when out of CleanPassword's allowed range, unwraps the vault key), and syncs it, on a background thread. The master password and vault key are never saved; they're kept in memory until the vault locks (after 15 minutes without use, Lock Now, or quitting), and the key is wiped then.
- **Syncing** is CleanPassword's: `vault.json`, then a `HEAD` of `vault.bin`; only if another device saved since is `vault.bin` downloaded and merged. It's synced every minute while unlocked, and on Refresh.
- **Delete, Recover and Delete Permanently** are CleanPassword's own: the item goes to Recently Deleted, comes back, or is deleted for good, and the vault is synced, merged item by item with what other devices saved meanwhile and written with `If-Match`, exactly as CleanPassword saves (an edit made elsewhere is kept along with a delete, and beats a permanent delete, which is then said). The list shows the change at once. A change that can't be saved (offline, or a key without `s3:PutObject` on the vault's folder) stays on this computer, is said so, and is tried again at the next sync. As any CleanPassword device does, a sync also deletes for good what has been in Recently Deleted for 30 days, and puts back a `vault.json` or `vault.bin` that has gone missing. The notes' sync ignores the vault's objects (as CleanPassword ignores the notes').
- **Kept on this computer between unlocks:** the vault as CleanPassword's own devices keep it (everything but the S3 settings and `vault.json` sealed with the vault key, in `cleanpassword-<vault id>.vault` in the data folder), so unlocking again usually downloads nothing. Offline, unlocking shows what was kept, and says so. The file is useless without the master password.
- **Item kinds:** logins and secure notes show as above. An SSH key shows its key type (`ssh-ed25519`, `ssh-rsa`…) in the list, and its private key (as dots), public key and fingerprint as fields. Items of a kind CleanPassword added after the pinned revision are left out of the lists, as CleanPassword's own older versions do: they're kept and synced back unchanged, and don't make the vault unreadable.
- **Access:** the account's IAM key must be allowed to read the vault's folder. With the policy above (`arn:aws:s3:::BUCKET/*`) it can; a policy limited to the notes' folder only finds a vault kept in that folder.
- **The iPhone app** shows the vault too (see [What it does](#what-it-does-as-in-apple-notes)), with the same code through the bindings (`PasswordsCore` in `ffi/src/lib.rs`): it looks for the vault with the S3 accounts' access keys from the keychain when the accounts change and every 10 minutes, keeps it between unlocks in its Application Support folder (sealed, as above), and syncs it every minute while unlocked and on pull to refresh.

### SQLite database

Notes go into a SQLite file of your choice, as plain tables any SQLite tool can read:

```sql
folders(id, parent_id, name)
notes(id, folder_id, title, body, created, modified, pinned, deleted, revision)
tags(note_id, tag)
meta(key, value)
attachments(name, data)
```

`body` is the note's Markdown; `title` and `tags` are kept up to date for other tools. `attachments` holds the pictures notes show, by name. Several computers can share the file, on a network drive or in a folder synced by Dropbox, OneDrive and the like (as long as they don't write at the same moment).

### How sync works

All backends go through one sync engine (`src/sync/engine.rs`) on a background thread (`src/sync/worker.rs`). A backend only stores and lists folders, notes and pictures (`Backend` in `src/sync/mod.rs`):

- Changes are uploaded a few seconds after you stop typing; changes from elsewhere are fetched on launch and every few minutes (Settings → Accounts → Check for changes), or right away with **Sync Now** in an account's right-click menu. When nothing changed on either side, a sync only asks the backend for a change marker.
- **Conflicts:** every upload says which version it was based on. If a note changed on both sides, the edits are merged paragraph by paragraph (pins, folders and deletion field by field). If both sides changed the same paragraph, your version stays in the note and the other becomes a separate note next to it, so nothing is lost.
- **An edit beats a delete:** a note deleted elsewhere but edited here is put back.
- A note edited while a sync is running keeps the edit, merged with what the sync brought in.
- A create whose reply was lost isn't duplicated: notes are matched up by their id.
- **Pictures** go up before the note that shows them and come down after it. They're named by their content, so they never conflict, and a damaged download is never kept.
- If a saved sign-in stops working, the account shows a warning in the sidebar and **Sign In Again…** in Settings.

To add a backend: implement `Backend`, add a `BackendConfig` variant, and open it in `sync::open`.

## Data

Everything is kept in `data.db`, a SQLite database in `%APPDATA%\CleanNotes` on Windows (`~/Library/Application Support/CleanNotes` on macOS, `~/.local/share/cleannotes` on Linux), or `CLEANNOTES_DATA`. Notes are rows with their Markdown; accounts, folders and sync bookkeeping are JSON. Pictures are files in the `Attachments` folder next to it, named `<sha256>.<ext>`. Sign-ins (an S3 access key and encryption key) go to the OS credential store (Windows Credential Manager, macOS Keychain, Secret Service), under `CleanNotes` / `account-<id>`; without one, into `data.db` with a warning.

## Code layout

A Cargo workspace: the shared core, the desktop app on it, the core's Swift bindings for the iPhone app, and what CleanNotes shares with CleanPassword.

**`bucket/` (cleanbucket), shared with [CleanPassword](../CleanPassword):** the S3 client (Signature V4; GET, HEAD, conditional PUT, DELETE, paged listing; S3's errors in words) over a transport the app supplies, so it also builds for WebAssembly (CleanPassword's Chrome extension); sealing (XChaCha20-Poly1305 bound to associated data, padding); Argon2id keys with the costs both apps use (46 MiB, 3 passes) and the range a stored setting may ask for; and the change marker (`touch` / `head`). It has no threads or blocking I/O: CleanNotes drives it with a blocking HTTP client and `block_on`, CleanPassword with `fetch` in the browser and pollster on iOS. CleanPassword uses it as a git dependency pinned to a revision of this repository; CleanNotes in turn uses CleanPassword's core for its vault view, built (through a `[patch]` in the workspace's `Cargo.toml`) with this `bucket/`, so there's one cleanbucket in the build. Its tests run with an in-memory S3 (feature `fake`, which CleanPassword's sync tests use too).

**`core/` (cleannotes-core), shared by both apps:** everything that isn't drawing.

| File | Purpose |
|---|---|
| `core/src/library.rs` | The notes session: the list and its sections, new notes, deleting and undoing it, moving, pinning, folders, accounts, saving, sync scheduling, locked notes' password and keys |
| `core/src/editing.rs` | The editing engine: typing, Return and Backspace in lists, auto-lists, paragraph and character styles, undo grouping, find, clipboard, edits as a system text view reports them; a tab note's editor holding only the text below its page |
| `core/src/doc.rs` | The rich-text document and all editing operations; links, tags and font sizes |
| `core/src/markdown.rs` | Markdown ↔ document, titles and snippets |
| `core/src/attachments.rs` | Pictures attached to notes: content-addressed files, their names and references |
| `core/src/model.rs` | Accounts, folders, notes, and the in-memory store |
| `core/src/db.rs` | Local SQLite storage and the credential store |
| `core/src/settings.rs`, `core/src/dates.rs` | Preferences and their defaults; how dates are shown |
| `core/src/lock.rs` | Locked notes' encryption |
| `core/src/sync/mod.rs` | The `Backend` trait and backend settings |
| `core/src/sync/engine.rs` | The sync algorithm, shared by all backends |
| `core/src/sync/merge.rs` | Three-way merges of note text |
| `core/src/sync/worker.rs` | The background sync thread |
| `core/src/sync/sqlite.rs` | The SQLite backend |
| `core/src/sync/s3/` | The S3 backend: Signature V4, Markdown files, optional encryption |
| `core/src/passwords/` | CleanPassword's vault: finding it in an S3 account's bucket, and the background unlocking, syncing, deleting and recovering the app drives, on CleanPassword's own core (`cleanpassword-core`) |

**`src/` (the desktop app):** what's drawn and selected.

| File | Purpose |
|---|---|
| `src/main.rs` | Window setup |
| `src/app.rs` | Selection, focus, shortcuts, dialogs, and the panes on the library |
| `src/app/sidebar.rs` | Accounts, folders, Recently Deleted, tags, New Folder |
| `src/app/list.rs` | The notes list and the gallery |
| `src/app/locked.rs` | The lock screen and password sheets |
| `src/app/passwords.rs` | CleanPassword's section in the sidebar, its items and their details, its lock screen |
| `src/app/note_pane.rs` | The note's toolbar, Aa and "…" menus, search, find bar, link sheet |
| `src/app/settings_window.rs` | Settings: General, Accounts, Locked Notes and Import, with the sign-in sheets |
| `src/app/import.rs`, `src/enex.rs` | Importing Evernote exports (`.enex`) |
| `src/editor/mod.rs` | The editor on the editing engine: keys, pointer, caret, selection, context menu |
| `src/editor/layout.rs` | Laying out and painting paragraphs, list markers, checkboxes, pictures |
| `src/editor/images.rs`, `src/app/attach.rs` | Pictures as textures (decoded off the UI thread); attaching them (dialog, drop, paste) |
| `src/theme.rs`, `src/fonts.rs`, `src/icons.rs`, `src/app_icon.rs` | Colors, fonts, drawn icons, the app icon (`write_ios_icon` makes the iPhone's) |

**`ffi/` (cleannotes-ffi)** is the core for Swift: `NotesCore` (the library), `NoteEditor` (the editing engine, in UTF-16 positions), sign-in, and `PasswordsCore` (CleanPassword's vault: finding, unlocking, its items, deleting and recovering), as UniFFI records and enums. **`ios/`** is the iPhone app: `CleanNotes/*.swift` (screens, the text view; `TabViews.swift` is tab notes' card and pictures; CleanPassword's section, lists and lock screen in `PasswordsViews.swift`, an item in `PasswordDetailView.swift`, and `PasswordsStore.swift` driving `PasswordsCore`), `CleanNotesShare/` (the share extension), `Shared/` (what the app and the extension both compile), `project.yml` (XcodeGen) and `build-rust.sh`.

## Tests

`cargo test --workspace` runs everything offline:

- **Document and Markdown:** every paragraph and character style round-trips; escaping; Markdown from elsewhere; editing operations (Return in lists, Backspace at a bullet, pasting, numbering, moving items); the editor's undo grouping, auto-lists, find, links and checklist sorting.
- **Sync engine** (`core/src/sync/engine/tests.rs`): two "devices" with their own stores share one SQLite backend: merges, clashing edits kept as two notes, edit beats delete, Recently Deleted and pins, folder moves, renames and deletes, edits during a sync, lost replies, offline changes on both sides.
- **S3** (`core/src/sync/s3/tests.rs`) against a fake S3 that checks Signature V4 and honours conditional writes: Markdown objects, conflicts, tombstones (and never deleting a note brought back over one), hand-written and unreadable files, paged listings, downloading only what changed, folder renames moving their notes, encryption, the bucket check, two devices syncing, and pictures travelling with their notes (byte for byte, uploaded before the note, sealed and renamed when encrypted, fetched again when missing).
- **CleanPassword** (`core/src/passwords/tests.rs`): vaults made, changed and synced by CleanPassword's own core on the fake S3, as its apps would, found in its own folder or in the notes' one (and not when it's something else's `vault.json` or of CleanPassword's first format); wrong master passwords; deleting, recovering and deleting for good reaching a CleanPassword device, and merging with its edits; refreshing picking up its changes with one `HEAD` when there are none; a change that can't be saved kept and tried again; what this computer keeps between unlocks (sealed, used offline); a lock during unlocking; verification codes; and in the desktop app, every view drawn locked and unlocked.
- **SQLite backend, local storage, model** unit tests; the **library** (list sections, new notes, deletion undo, folders, sign-ins replaced mid-sync) and the **bindings** (UTF-16 positions, which edits the text view may make itself, notes and locking through `NotesCore`, tab notes' list rows and editing their text with the page kept, locked ones too, and CleanPassword's vault through `PasswordsCore`: shown locked and unlocked, its lists, search and details, deleting, recovering and deleting permanently, and looking for it when the S3 accounts change).

## Ideas for next steps

- Tables, attachments other than pictures (PDFs, audio), pictures in locked notes, sharing
- Removing pictures no note shows any more (locally and from the backends)
- Smart folders, Quick Notes, multi-select in the list, print and export
- A menu bar on Windows and Linux

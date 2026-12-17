<p align="center">
  <img src="app-icon.png" alt="OneType logo" width="120" height="120">
</p>

<h1 align="center">OneType</h1>

<p align="center">
  Offline Markdown and plain text notes for <b>Windows</b>, <b>Linux</b>, and <b>Android</b>.<br>
  No account, no internet, just your own files.
</p>

<p align="center">
  <a href="https://github.com/Montsyy/onetype-v2/releases/latest"><b>Download</b></a>
  &nbsp;&middot;&nbsp;
  <a href="#features">Features</a>
  &nbsp;&middot;&nbsp;
  <a href="#keyboard-shortcuts">Shortcuts</a>
  &nbsp;&middot;&nbsp;
  <a href="#faq-and-troubleshooting">FAQ</a>
</p>

OneType is an app for writing and managing `.md` (Markdown) and `.txt` notes on **Windows**, **Linux**, and **Android**. Everything runs **offline**: no account, no internet, and your notes are stored as regular files in a folder you choose. Notes can be sent between devices over the same Wi-Fi network or hotspot.

![OneType main window on Windows](docs/screenshots/02-editor.png)

## Features

- **Markdown and plain text editor** with syntax highlighting, a formatting toolbar, live preview, and a side by side view on wide screens.
- **Automatic saving** every time you pause typing, plus undo and redo for each note.
- **Clickable checklists** in Preview: tick an item and the note updates right away.
- **Outline** of every heading in a note, so you can jump around long notes in one click.
- **Folders** for organizing notes. Drag a note or folder onto another folder to move it, or long-press it on Android.
- **Duplicate check when moving:** moving a note onto a file with the same name shows what's different first, and moving a folder onto a folder with the same name merges them.
- **Find and replace** with match case, whole word, and regular expressions.
- **Search inside every note** from the file list, with results that jump straight to the matching line.
- **Links between notes** with `[[Note name]]`. Links stay correct when you rename or move a note.
- **Import and drag and drop:** add `.md` and `.txt` files from anywhere with **Import files**, drop them onto the window, or drag a note out of the window to copy it somewhere else.
- **Spell check** for Indonesian and English, with suggestions and a personal dictionary. It works offline and is off until you turn it on.
- **Images:** paste, drag in, or insert pictures. They are saved next to the note in an `assets` folder.
- **Tags and favorites:** write `#tag` in a note to filter by it, and pin the notes you use most.
- **Version history:** earlier versions of each note are kept for 30 days and can be restored.
- **Trash:** deleted notes and folders can be restored for 30 days.
- **ZIP backup:** export the whole library to one file and import it again without overwriting anything.
- **Trusted devices and two-way sync:** pair a device once with a code, then send notes without a code and keep both libraries in sync over Wi-Fi, by hand or automatically on a schedule.
- **Print, save as PDF, or export to HTML** from the note actions menu.
- **Open with OneType:** double-click a `.md` file in File Explorer on Windows, open it from your file manager on Linux, or use **Open with** and **Share** on Android.
- **Send notes between devices** over Wi-Fi or a hotspot with a 6-digit code or a QR code.
- **Duplicate check when receiving:** notes you already have are skipped, and when a note with the same name has different content, OneType shows exactly what changed and lets you choose what to keep.
- **Auto-import** of `.md` files from the Download folder on Android.
- **Light and dark themes**, adjustable font size, line numbers, and optional animations.
- **English and Indonesian**, switchable at any time without restarting.

## Contents

- [Features](#features)
- [Download and install](#download-and-install)
- [Getting started: choose a storage folder](#getting-started-choose-a-storage-folder)
- [Managing notes and folders](#managing-notes-and-folders)
- [Importing files and drag and drop](#importing-files-and-drag-and-drop)
- [Writing and formatting](#writing-and-formatting)
- [Spell check](#spell-check)
- [Outline](#outline)
- [Find and replace](#find-and-replace)
- [Searching inside all notes](#searching-inside-all-notes)
- [Links between notes](#links-between-notes)
- [Images](#images)
- [Tags and favorites](#tags-and-favorites)
- [Version history](#version-history)
- [Trash](#trash)
- [Print, PDF, and HTML export](#print-pdf-and-html-export)
- [Opening files with OneType](#opening-files-with-onetype)
- [Sending notes to another device](#sending-notes-to-another-device)
- [Receiving notes](#receiving-notes)
- [Trusted devices and sync](#trusted-devices-and-sync)
- [Backup and restore](#backup-and-restore)
- [Auto-import from the Download folder (Android)](#auto-import-from-the-download-folder-android)
- [Appearance and settings](#appearance-and-settings)
- [English and Indonesian](#english-and-indonesian)
- [Keyboard shortcuts](#keyboard-shortcuts)
- [FAQ and troubleshooting](#faq-and-troubleshooting)
- [License and terms](#license-and-terms)

## Download and install

Download the latest version from the [Releases](https://github.com/Montsyy/onetype-v2/releases/latest) page.

| File | For |
| --- | --- |
| `OneType_x.y.z_x64-setup.exe` | Windows 10/11, with installer |
| `OneType-x.y.z-portable.exe` | Windows 10/11, runs without installation |
| `OneType-x.y.z-amd64.deb` | Linux: Ubuntu 22.04 or later, Debian 12 or later, Linux Mint, and other Debian-based distros (64-bit) |
| `OneType-x.y.z-x86_64.rpm` | Linux: Fedora, openSUSE, and other RPM-based distros (64-bit) |
| `OneType-x.y.z-x86_64.AppImage` | Linux: most 64-bit distros, runs without installation |
| `OneType-x.y.z-arm64.apk` | Android 7.0 or later |

**Windows**
1. Run the `setup.exe` file and follow the installation steps. The portable version runs directly.
2. If a SmartScreen warning appears, choose **More info**, then **Run anyway**.
3. To update, run the installer of the new version. Your notes and settings are kept.
4. The installer also registers OneType for `.md` files, so you can [open them straight from File Explorer](#opening-files-with-onetype). The portable version does not change any file associations.

**Linux**
1. On Ubuntu, Debian, or Linux Mint, install the `.deb` file with your software center, or run `sudo apt install ./OneType-x.y.z-amd64.deb` in the folder where you saved it.
2. On Fedora or openSUSE, run `sudo dnf install ./OneType-x.y.z-x86_64.rpm` (or `sudo zypper install` on openSUSE).
3. For the AppImage, make the file executable with `chmod +x OneType-x.y.z-x86_64.AppImage` (or tick **Allow executing file as program** in its properties), then double-click it. Some distros need the `libfuse2` package to run AppImages.
4. OneType then appears in your app menu. The `.deb` and `.rpm` packages also add OneType to the **Open with** list for `.md` and `.txt` files.
5. To update, install the new package the same way, or replace the AppImage with the new one. Your notes and settings are kept.

**Android**
1. Download the `.apk` file on your phone, then open it.
2. If asked, allow **Install unknown apps** for the browser or file manager you are using.
3. To update, install the new `.apk` over the old version. If installation fails because the old version came from another source, uninstall it first.

## Getting started: choose a storage folder

When you first open OneType, it asks for a folder to store your notes in.

![Choosing a storage folder](docs/screenshots/01-choose-folder.png)

- **Choose folder...** lets you use any folder, such as one that syncs with a cloud service.
- **Use the default folder** creates a `OneType` folder inside your Documents folder.
- On Android, the app opens the **All files access** screen. Turn the permission on so OneType can read and save notes in the folder you chose.
- On Android, **App internal storage** needs no extra permission, but notes stored there are deleted when the app is uninstalled.
- The **Indonesia / English** switch in the top right corner of this screen changes the app language right away.
- The **Terms and Conditions** link at the bottom of the screen opens OneType's terms of use.

To change the storage folder later, click the folder name at the top of the file list.

## Managing notes and folders

The file list shows the contents of your storage folder as a folder tree. Click a note to open it.

![File actions menu](docs/screenshots/03-file-menu.png)

- **New** creates a `.md` or `.txt` note. The folder icon button next to it creates a **new folder**.
- Click a folder to expand or collapse it. The last folder you clicked becomes the starting location for new files and folders.
- The **New file** (opened with **New**) and **New folder** windows always show the destination **Location**. Press **Change** to pick another folder before pressing **Create**.
- Files that are not inside any folder are grouped under **Files without a folder**. Click the group header to hide or show its contents and keep the list tidy. This click also makes the main folder the starting location for new files. Whether the group is hidden or shown is remembered the next time you open the app, and the group opens automatically when you create a new file in the main folder.
- The **⋯** button on a file offers **Rename**, **Move**, **Send via LAN**, and **Delete**.
- The **⋯** button on a folder offers **New file here**, **New subfolder**, **Rename**, **Move**, **Send folder contents**, and **Delete folder**.
- The **Search files...** box searches by file or folder name.
- The **Recent / Name** button changes the sort order.
- The **Reload** button (circular arrow icon) refreshes the list. The list also refreshes automatically when you return to the OneType window.
- The menu button in the top left corner hides or shows the whole file list panel. On Windows and Linux the app remembers whether the panel was hidden the next time you open it.

> Deleting a file or folder is permanent. OneType always asks for confirmation first.

### When the destination already has a file with the same name

Moving a note (with **Move** or by dragging) into a folder that already has a file with the same name never overwrites anything right away. OneType compares the two first:

- **Same content:** the choice **Delete this copy** is already selected, marked **Exactly the same**. Press **Continue** and the copy you're moving is removed, so you don't end up with two identical notes. Differences in line endings don't count.
- **Different content:** OneType shows how many lines were added and removed. Press **Show differences** to see the changed lines. Red is the file already in the destination folder, green is the file you're moving.

| Choice | What happens |
| --- | --- |
| **Use the moved file** | The file in the destination folder is replaced with the one you're moving. If it is open, the editor reloads it. |
| **Keep both** | The moved file is saved next to the other one under a new name, such as `note 2.md`. |
| **Don't move** | The file stays where it was. |

Moving a **folder** into a place that already has a folder with the same name merges the two. Files that only exist in one of them are moved in normally, and only the files that exist in both are listed for you to decide. Files you choose not to move stay in the original folder, and OneType tells you how many were left behind. Press **Cancel** to stop the whole move without changing anything.

![Choosing what to do when the destination already has the same files](docs/screenshots/25-move-conflict.png)

![Choosing the location of a new file](docs/screenshots/15-new-file.png)

### Moving notes by dragging

You can move a file or folder without opening the **⋯** menu:

- **Windows:** drag a file or folder and drop it on the folder you want. The target folder is highlighted while you hover over it.
- **Android:** press and hold a file or folder until the phone vibrates, then drag it without lifting your finger.
- To move an item out of all folders, drop it on the **Drop here to move out of all folders** area that appears at the top of the list while dragging.
- Hold the item over a collapsed folder for a moment to open it, so you can drop into its subfolders.
- Press `Esc`, or drop the item back where it was, to cancel. A folder can't be moved into itself or into one of its own subfolders.

![Dragging a note onto a folder](docs/screenshots/20-drag-move.png)

<p>
  <img src="docs/screenshots/08-android-list.png" alt="File list on Android" width="260">
</p>

## Importing files and drag and drop

You don't have to copy notes into the storage folder by hand. Every way of adding files below **copies** them, so the originals stay where they are, and nothing in your library is ever overwritten:

- A file with the same name and the same content is skipped.
- A file with the same name but different content is saved with a new name, such as `note 2.md`.
- Files that aren't `.md` or `.txt` are skipped and listed in the notification.

**Import files**

Press the **Import files** button (the file icon with an arrow, next to the folder button) and pick one or more `.md` or `.txt` files. They are added to the folder you last clicked in the file list, or to the main folder. When it's done, a notification says how many were added, and **Open** opens the first one.

**Dropping files onto the window**

- **Windows and Linux:** drag `.md` or `.txt` files, or whole folders, from File Explorer or your file manager onto the OneType window. A panel shows where they will go. Drop them on a folder in the file list to put them in that folder, or anywhere else to use the current folder. Inside a dropped folder, only notes and images are copied, and hidden folders are skipped. Images dropped onto the editor are still inserted into the note, as before.
- **Android:** in split screen or on a tablet, drag files from another app, such as Files, onto OneType.

**Dragging a note out of OneType**

Drag a note in the file list (on Android, press and hold it first) and move it to the edge of the window. The hint **Drag outside the window to copy** shows while you drag. Once you reach the edge, keep dragging and drop it wherever you like, such as the desktop, a folder, an email, or a chat app. The note is copied there and stays in your library. Dropping it back inside the file list moves it between folders as usual.

## Writing and formatting

Notes are saved automatically whenever you stop typing, so there is no save button to remember. You can still press `Ctrl+S` to save right away.

- **Formatting toolbar:** heading, bold, italic, strikethrough, code, link, bulleted list, numbered list, checklist, quote, undo, redo, and [find and replace](#find-and-replace).
- **View modes** for `.md` files: **Edit**, **Side by side** (editor and preview together on wide screens), and **Preview**. On phones, use the eye button to switch to Preview.
- Pressing Enter inside a list or checklist automatically continues with the next item.
- **Checklists in Preview:** click a checkbox in Preview or Side by side view to tick or untick that item. The note is updated and saved right away, and `Ctrl+Z` in the editor undoes the change. Checkboxes inside code blocks are never touched.
- The status bar shows the cursor position along with the word and character count.
- Images with relative paths, such as `![](images/photo.png)`, are displayed from the storage folder. For a file opened from outside the storage folder, they are loaded from that file's own folder. Links to other notes in the same folder can be clicked to open them.
- `.txt` files open as plain text without Markdown formatting.

<p>
  <img src="docs/screenshots/09-android-editor.png" alt="Editor on Android" width="260">
  &nbsp;
  <img src="docs/screenshots/10-android-preview.png" alt="Preview on Android" width="260">
</p>

## Spell check

Spell check is off by default. To use it, open **Settings > Preferences** and turn on **Spell check**. OneType then checks your spelling in Indonesian and English as you type. Misspelled words get a red wavy underline. Right-click the word (on Android, tap it) to see suggestions, then choose one to replace the word. Choose **Add to dictionary** to stop marking a word you use often, such as a name or a term. The dictionaries are built into the app, so spell check works offline and your text never leaves your device.

- Code, links, `[[note links]]`, `#tags`, email addresses, and words with numbers or mixed capitals are not checked. The word you are typing is not marked until you move on.
- In **Settings > Preferences** you can turn spell check on or off, choose **Indonesia**, **English**, or **Both**, and see or clear your personal dictionary.

## Outline

The outline lists every heading in the open Markdown note, so you can find your way around long notes quickly.

- On Windows, press the **Outline** button (the list icon) in the top bar. On phones, open the **⋯** menu (**Note actions**) and choose **Outline**.
- Subheadings are indented under their parent heading, and the number of headings is shown at the top.
- Click a heading to jump to it. In Edit view the cursor moves to that heading, in Preview the page scrolls to it, and in Side by side view both panes follow.
- Press `Esc` or click anywhere outside the list to close it. Headings inside code blocks are ignored.

![Outline of a note](docs/screenshots/18-outline.png)

<p>
  <img src="docs/screenshots/23-android-outline.png" alt="Outline on Android" width="260">
</p>

## Find and replace

Press `Ctrl+F` or the magnifying glass icon in the toolbar to search the open note. All matches are highlighted right away, and the counter next to the search box shows which match is selected, for example **2 of 3**.

![Find and replace](docs/screenshots/14-find-replace.png)

- `Enter` moves to the next match and `Shift+Enter` to the previous one. The up and down arrow buttons do the same.
- **Aa** matches uppercase and lowercase letters exactly. For example, `Data` will not match `data`.
- **ab** matches whole words only. For example, `form` will not match `forms`.
- **`.*`** turns on regular expressions (regex) for advanced searches. An invalid pattern is flagged with the message *Invalid regex*.
- Press `Ctrl+H` or the arrow button on the left to show the **Replace** row. **Replace** replaces the selected match, while **Replace all** replaces every match at once. You can undo a replacement with `Ctrl+Z` in the editor.
- Press `Esc` or the **x** button to close the search. Your search term and options are remembered when you switch notes.

## Searching inside all notes

Type at least two characters in the search box above the file list. File names that match are shown as usual, and the **Inside notes** section lists every note whose text contains your search, with the matching lines underneath. Press a line to open the note at exactly that spot. Hidden folders, such as the trash and version history, are never searched.

![Search results inside notes](docs/screenshots/26-search-in-notes.png)

## Links between notes

Write `[[Note name]]` to link to another note. As you type `[[`, OneType suggests notes from your library.

- `[[Note name|shown text]]` shows different text for the link.
- `[[Note name#Heading]]` jumps to a heading inside that note.
- In Preview, click a link to open the note. In the editor, hold **Ctrl** (or **Cmd** on macOS) and click.
- A link to a note that doesn't exist yet is shown in a different style. Clicking it offers to create that note.

When two notes have the same name, the one in the same folder wins. When you rename or move a note, OneType updates every link that points to it and tells you how many it changed.

![Suggestions while typing a link](docs/screenshots/27-link-suggestions.png)

## Images

You can add pictures to a Markdown note in three ways:

- Paste an image you copied, for example a screenshot.
- Drag image files from your file manager onto the editor.
- Press the **Insert image** button in the toolbar.

Each image is saved in an `assets` folder next to the note, and a Markdown image link is added where the cursor is. Pasting the same image twice reuses the existing file. Images can be up to 25 MB each. They are included when you print, save as PDF, or export to HTML.

![An image and note links in Preview](docs/screenshots/28-images-links.png)

## Tags and favorites

Write `#tag` anywhere in a note, for example `#work` or `#study/thesis`. Tags appear above the file list. A `#` inside a link, such as `[part two](#part-two)`, is not a tag. If you have many tags, press the **Tags** header to collapse the list; the tag you are filtering by stays visible, and pressing it clears the filter. The list scrolls when it gets long, and whether it is collapsed is remembered. Press one to show only the notes with that tag, and press it again to show everything. A tag like `#study` also matches `#study/thesis`. Tags inside code blocks and headings are ignored. In Preview, tags can be clicked too.

To pin a note, choose **Add to favorites** in the **⋯** menu of a file or of the open note. Favorites appear at the top of the file list and follow the note when it's renamed or moved.

![Tags and favorites in the file list](docs/screenshots/29-tags-favorites.png)

## Version history

OneType keeps earlier versions of each note while you work, at most one every 10 minutes, for 30 days. Open a note and choose **Version history** in the note actions menu. Pick a version to see what changed compared to the current text, then press **Restore this version**. The current text is saved to the history first, so restoring can always be undone.

![Version history of a note](docs/screenshots/30-version-history.png)

## Trash

Deleting a note or folder moves it to the trash instead of removing it. Press **Undo** in the message that appears, or open **Settings**, then **Library**, then **Trash**, to restore it later. Restored items go back to their original folder, with a new name if something else took their place. Items are deleted permanently after 30 days, or right away when you press **Delete forever** or **Empty trash**.

![Trash](docs/screenshots/31-trash.png)

## Print, PDF, and HTML export

Open the **⋯** menu (**Note actions**) in the top bar while a note is open.

- **Print or save as PDF** opens the system print dialog with the note laid out on clean white pages, using the same formatting as the preview. To get a PDF, choose **Microsoft Print to PDF** on Windows, **Print to File (PDF)** on Linux, or **Save as PDF** on Android as the printer. The shortcut is `Ctrl+P`.
- **Export to HTML** saves the note as a single `.html` file that opens in any web browser. Local images are embedded in the file, so you can share it on its own. Choose where to save it in the dialog that appears.
- `.txt` notes are printed and exported as plain text.
- Images from the internet are not loaded when printing, just like in the preview. In an exported HTML file they load when the file is opened while online.

![Note actions menu](docs/screenshots/19-note-actions.png)

<p>
  <img src="docs/screenshots/22-android-note-actions.png" alt="Note actions on Android" width="260">
</p>

## Opening files with OneType

**Windows (installer version)**
- Double-click a `.md` or `.markdown` file in File Explorer to open it in OneType. If OneType is already running, the file opens in the same window instead of starting a second copy of the app.
- `.txt` files keep their current default app. To open one in OneType, right-click it and choose **Open with**, then **OneType**.
- A file that is already inside your storage folder opens like any other note and is highlighted in the file list.
- A file outside your storage folder opens in place, marked with an **External** label next to its name. Your changes are saved back to that original file, and it does not appear in the file list. Hover over the label to see where the file is.
- If another app is already the default for `.md` files, right-click a `.md` file, choose **Open with**, then **Choose another app**, pick **OneType**, and tick **Always use this app**.

![A file opened from File Explorer](docs/screenshots/21-open-with.png)

**Linux (.deb and .rpm)**
- In your file manager, right-click a `.md` or `.txt` file, choose **Open With**, then **OneType**. You can also make OneType the default app for `.md` files there.
- Files open the same way as on Windows: notes inside your storage folder open from the file list, and files elsewhere open in place with the **External** label. If OneType is already running, the file opens in the same window.

**Android**
- In your file manager, open a `.md` or `.txt` file and pick **OneType** from the **Open with** list. You can also **Share** files from other apps, such as email attachments or chat downloads, to OneType.
- OneType saves a copy in the main storage folder, opens it, and shows a message such as *Copied to your OneType folder: notes.md*. The original file is left untouched. Opening the same file again opens the existing copy instead of making a duplicate, while a file with the same name but different content is saved under a new name, such as `notes 2.md`.
- A file that is already inside your storage folder opens directly, without making a copy.
- Text shared from other apps, such as a link from the browser, becomes a new note named after its title or first line.
- Files larger than 10 MB and files that are not text are not opened. OneType shows a message explaining why.

## Sending notes to another device

The sender and receiver must be connected to **the same Wi-Fi network or hotspot**. No internet connection is needed.

1. Press **Send** in the file list. You can also use the **⋯** menu on a file (**Send via LAN**) or on a folder (**Send folder contents**).
2. Check the files you want to send. Check a folder name to select everything inside it.
3. Press **Create code**.
4. Show the **QR code** or the **6-digit code** to the receiver, and keep the window open until the transfer finishes.

![Choosing files to send](docs/screenshots/04-send-select.png)

![QR code and receiver code](docs/screenshots/05-send-code.png)

The code is valid for **10 minutes** and for **one receiver** only. Press **Create new code** if it expires.

## Receiving notes

1. Press **Receive** in the file list.
2. Enter the **6-digit code** from the sender. On Android, you can also press **Scan QR** and point the camera at the QR code on the sender's screen.
3. Notes are saved to the folder shown under **Save to**. Press **Change** to pick another folder.

<p>
  <img src="docs/screenshots/11-android-receive.png" alt="Receiving with a code or QR code on Android" width="260">
  &nbsp;
  <img src="docs/screenshots/12-android-scan.png" alt="Scanning a QR code on Android" width="260">
</p>

Under **Save to**, **Folder layout** decides what happens to the sender's subfolders:

- **Straight into this folder** (the default): every file goes directly into the folder you picked, without the sender's subfolders. This is handy when you only want the notes, not the way the sender organized them.
- **Follow sender's folders:** the sender's subfolders are created inside the folder you picked. Folders that already exist are reused, not duplicated.

OneType remembers your choice for the next time. If two incoming files end up with the same name in the same folder, the second one is saved as `name 2.md`.

When the transfer finishes, the received files are listed and you can open them right away.

![Notes received successfully](docs/screenshots/06-receive-done.png)

### When a note already exists

Before saving, OneType compares each incoming file with any note of the same name in the same folder.

- **Same content:** the file is skipped, so you don't end up with duplicates. Differences in line endings (Windows and Android) don't count.
- **Different content:** nothing is overwritten yet. OneType lists these files and shows how many lines were added and removed. Press **Show differences** to see the changed lines, with the changed words highlighted. Red is the version on this device, green is the version from the sender.

For each file, choose one of these, or use **For every file** to choose for all of them at once:

| Choice | What happens |
| --- | --- |
| **Use new version** | Your note is replaced with the sender's version. If it is open, the editor reloads it. |
| **Keep both** | The sender's version is saved as a separate file, such as `note 2.md`. Your note stays as it is. |
| **Keep mine** | The sender's version is ignored. Your note stays as it is. |

Press **Continue** to apply your choices. The summary then labels each file as **New**, **Already the same**, **Updated**, **Saved as a copy**, or **Kept yours**. If you close the window before pressing **Continue**, the incoming versions of those files are discarded and your notes are left unchanged.

![Choosing what to do with notes that already exist](docs/screenshots/24-receive-conflict.png)

## Trusted devices and sync

Pair two devices once, and from then on you can send notes without a code and keep both libraries the same. Both devices need OneType open and the same Wi-Fi network or hotspot.

**Pairing**

1. On both devices, open **Settings**, then **Library**, then **Trusted devices**.
2. On one device, press **Show code**. A 6-digit code appears, valid for 3 minutes.
3. On the other device, press **Enter code**, type the code, and press **Connect**.

The code is never sent over the network. Both devices use it to agree on a secret key, and every later request between them is signed with that key. A wrong code is rejected, and the code stops working after five wrong attempts.

![Pairing code for a trusted device](docs/screenshots/37-pair-code.png)

**Managing devices**

The **Trusted devices** list shows each paired device, whether it is reachable right now, and when it was last synced.

- **Sync** turns syncing with that device on or off. While it's off, neither device can sync with the other, but sending files still works.
- **Remove** stops trusting the device on both sides. Your notes are not deleted. Pair again to reconnect.

![List of trusted devices](docs/screenshots/32-trusted-devices.png)

**Syncing**

Press **Sync now** on a device. OneType compares both libraries with the result of the last sync and works out what changed on each side:

- Notes, images, and folders that are new or changed on one side are copied to the other.
- Files deleted on one side are moved to the trash on the other, so they can still be restored.
- A file that was edited on one side and deleted on the other is kept.
- Files that only differ in line endings count as the same.

If there is anything to do, you see a summary first. When the same file was changed on both devices, OneType shows the differences and asks what to do:

| Choice | What happens |
| --- | --- |
| **Use theirs** | The other device's version is used on both devices. |
| **Keep both** | The other device's version is saved as a copy, such as `note (Phone).md`, on both devices. |
| **Keep mine** | This device's version is used on both devices. |

Press **Sync now** to apply, or **Cancel** to change nothing. Every note that gets overwritten is saved to its version history first.

Only notes (`.md` and `.txt`) and images in your library are synced. Other files, such as programs or archives in the storage folder, are never copied to the other device.

**Auto sync**

Under **Auto sync** in **Trusted devices**, choose how often OneType syncs on its own: **Off**, **5 min**, **15 min**, **30 min**, **1 hour**, or **Custom**. With **Custom**, type any whole number and pick **Minutes** or **Hours**, from 1 minute up to 24 hours; the line below shows the interval in use. Each time, it syncs with every reachable device that has **Sync** turned on, and a short notification says how many files were updated. When the same file was changed on both devices, nothing is applied; you get a notification with **Review**, which opens the summary above so you can choose. Auto sync pauses while the **Trusted devices** window is open.

**Stay active in the background (Android)**

On Android, **Stay active in the background** under **Auto sync** keeps the phone reachable by your trusted devices while you use other apps, so a laptop can still find and sync with it. It is on by default and only runs while at least one trusted device has **Sync** turned on. Android shows a silent **OneType is ready to sync** notification while it runs; tap it to open OneType. On Android 13 or later, OneType asks once for permission to show notifications; if you decline, it still works without the notification. Swiping OneType away from the recent apps list stops it, and the phone counts as offline until you open OneType again.

When the other device removes this one from its trusted devices, you get a notification saying so.

![Reviewing a sync before applying it](docs/screenshots/33-sync-review.png)

**Sending to a trusted device**

In the **Send** window, pick the notes and press the name of a trusted device under **Send to a trusted device**. The notes arrive in the other device's storage folder right away. If a note with the same name and content already exists there, it is skipped; otherwise it is saved with a new name.

## Backup and restore

Open **Settings**, then **Library**, and press **Export backup (ZIP)** to save every note, folder, and image in your library to one ZIP file. Store it somewhere safe, such as a USB drive or a cloud folder.

To restore, press **Import backup (ZIP)** and pick the file. Importing never overwrites anything: files you already have with the same content are skipped, and files with different content are saved with a new name, such as `note 2.md`. When it finishes, OneType tells you how many files were added, skipped, or renamed.

## Auto-import from the Download folder (Android)

`.md` files you download from a browser, email, or chat app usually land in the **Download** folder. OneType automatically **moves** those `.md` files into the active storage folder when the app opens or comes back to the screen, then shows a notification such as *"2 new .md files imported"*.

- To scan manually at any time, open the **Settings** menu (the sliders icon in the top right corner), then **Preferences**, and press **Scan Downloads now**. This works even when automatic import is turned off.
- If a file name already exists, the new file gets a number, such as `note (1).md`. Existing files are never overwritten.
- To turn off automatic import, switch off **Auto-import Downloads** in the same menu.

<p>
  <img src="docs/screenshots/13-android-settings.png" alt="Settings on Android" width="260">
  <img src="docs/screenshots/36-android-appearance.png" alt="Appearance settings on Android" width="260">
</p>

## Appearance and settings

Press the **Settings** icon (the sliders icon) in the top right corner to open the settings menu. It is grouped into sections. Press a section to open it, and press the back arrow or `Esc` to return to the list:

- **Appearance**
  - **Language:** Indonesia or English.
  - **Theme:** System, Light, or Dark.
  - **Font size** for the editor and preview. On Windows and Linux you can also hold `Ctrl` (or `Cmd`) and turn the mouse wheel.
  - **Editor font:** Monospace or Sans.
- **Preferences**
  - **Line numbers** in the editor.
  - **Animations:** transitions and motion effects across the app, for example when opening windows, expanding folders, or switching themes. Turn them off if you prefer instant changes without effects. If your device is set to reduce motion, this option is off by default.
  - **Spell check** and **Spelling languages**, plus your personal dictionary. See [Spell check](#spell-check).
  - **Auto-import Downloads** and **Scan Downloads now** (Android only).
- **Library:** Trusted devices, Trash, Export backup (ZIP), and Import backup (ZIP).
- **About & terms:** app version, Terms and Conditions, and license.

Windows such as Trash or Send close when you press `Esc` or click anywhere outside them. The reload button next to the folder name spins while the file list is refreshed and shows a check mark when it is done.

![Settings menu](docs/screenshots/34-settings.png)

![Library settings](docs/screenshots/35-settings-library.png)

![Dark theme with the Appearance section open](docs/screenshots/07-dark-theme.png)

## English and Indonesian

OneType is available in **English (US)** and **Indonesian**. Switch languages in the **Settings** menu under **Appearance**, then **Language**, or with the **Indonesia / English** switch on the folder selection screen. All screens, messages, and notifications switch immediately without restarting the app, and your choice is remembered for next time.

![OneType in Indonesian](docs/screenshots/16-indonesian.png)

## Keyboard shortcuts

| Shortcut | Action |
| --- | --- |
| `Ctrl+N` | New file |
| `Ctrl+Shift+N` | New folder |
| `Ctrl+S` | Save now |
| `Ctrl+P` | Print or save as PDF |
| `Ctrl+E` | Switch between Edit and Preview |
| `Ctrl+B` / `Ctrl+I` | Bold / italic |
| `Ctrl+K` | Insert link |
| `Ctrl+F` | Find in note |
| `Ctrl+H` | Find and replace |
| `Enter` / `Shift+Enter` | Next / previous search result |
| `Ctrl+Enter` (in the Replace box) | Replace all |
| `Esc` | Close search or window |
| `Ctrl+Z` / `Ctrl+Y` | Undo / redo |
| `Ctrl+=` / `Ctrl+-` / `Ctrl+0` | Increase / decrease / reset font size |
| `Ctrl` + mouse wheel | Increase or decrease font size (Windows and Linux) |

## FAQ and troubleshooting

**Where are my notes stored?**
In the storage folder you chose, as regular `.md` and `.txt` files. You are free to open them with other apps, copy them, or back them up. If the open file is changed by another app, OneType reloads it when you return to the OneType window or press **Reload**.

**I edited a file opened from my Android file manager, but the original did not change.**
On Android, files opened or shared from other apps are copied into your storage folder first, and OneType edits that copy. Use **Send** or your file manager to move the updated copy elsewhere if you need to. On Windows, files opened from File Explorer are edited in place.

**Double-clicking a `.md` file on Windows opens another app.**
Another app is set as the default for `.md` files. Right-click the file, choose **Open with**, then **Choose another app**, pick **OneType**, and tick **Always use this app**. The portable version of OneType does not register itself for `.md` files.

**Does OneType need the internet?**
No. OneType never connects to the internet. Every feature works offline, including spell check. Sending and syncing notes only use the local network (Wi-Fi or hotspot) and never go through a server. To get a new version, check the [Releases](https://github.com/Montsyy/onetype-v2/releases/latest) page yourself.

**The receiver can't find the sender.**
- Make sure both devices are connected to the same Wi-Fi network or hotspot.
- Public Wi-Fi (cafes, campuses, offices) often blocks communication between devices. Use your home Wi-Fi or a hotspot from one of the phones.
- On Windows, allow OneType in Windows Firewall for **Private** networks, and make sure your Wi-Fi network profile is **Private**, not **Public**.
- On Linux, if a firewall such as `ufw` or `firewalld` is turned on, allow incoming connections for OneType on your local network while sending.
- Try scanning the QR code instead of typing the code, because the QR code contains the sender's address directly.

**The code is rejected or has expired.**
Codes are valid for only 10 minutes and for one receiver. Press **Create new code** on the sending device, then try again.

**The camera doesn't open when scanning a QR code.**
Allow camera access when asked. If you denied it before, press **Open app permission settings** in the error message, turn on the **Camera** permission, then try again. You can always type the 6-digit code manually instead.

**Notes don't show up or can't be saved on Android.**
OneType needs the **All files access** permission. Without it, Android hides your notes, so folders show up but look empty. This often happens after OneType was uninstalled and installed again. A yellow notice then appears at the top of the app: press **Grant permission**, turn on **Allow access to manage all files**, and go back to OneType; the file list reloads on its own. You can also find the permission in Android settings under **Special app access > All files access**. Your notes are not deleted.

**Is sending notes secure?**
Codes are short-lived, work for one receiver only, and the transfer stops automatically after several wrong code attempts. Data is sent unencrypted over the local network, so use this feature on networks you trust, such as your home Wi-Fi or your own hotspot.

**I received a note I already had, but no new file appeared.**
That's expected. When the incoming note has exactly the same content as the one on your device, OneType skips it instead of making a copy. The summary marks it as **Already the same**.

**I sent one note from a folder. Does the receiver get the whole folder?**
Only the files you tick are sent, never the rest of the folder. By default the receiver saves them straight into the chosen folder. The sender's folder names are only used if the receiver picks **Follow sender's folders**.

**I moved a folder, but some files are still in the old place.**
The destination already had files with the same names and you chose **Don't move** for them. Those files stay in the original folder so nothing is lost. Move them again whenever you like.

**Trusted devices can't reach each other.**
Both devices need OneType open and the same Wi-Fi network or hotspot. On Windows, allow OneType in Windows Firewall for **Private** networks. Trusted devices use TCP port 47232 and UDP port 47233, so allow those on Linux firewalls such as `ufw`.

**A program or other file from my storage folder showed up on my other device.**
Older versions synced every file in the storage folder. Since 2.1.0, only notes and images are synced. Files that were already copied stay where they are, so delete them on the other device yourself.

**A word is marked as misspelled but it is correct.**
Right-click it (on Android, tap it) and choose **Add to dictionary**. You can also set **Spelling languages** to only the language you write in.

**I lost a phone that was paired.**
Open **Trusted devices** on your other devices and press **Remove** next to it. It can no longer send to them or sync with them.

**Transfer size limits.**
Up to 100 files per transfer, 10 MB per file, and 50 MB in total. Only `.md` and `.txt` files can be sent.

## License and terms

OneType is released under the [MIT License](LICENSE). Use of the app is governed by the [Terms and Conditions](TERMS.en.md) ([Indonesian version](TERMS.md)), which cover data and privacy, device permissions, transfers over the local network, Auto-import Downloads, and limitation of liability.

The spell check dictionaries are third-party components with their own licenses: the English dictionary comes from SCOWL (MIT and BSD style licenses), and the Indonesian dictionary comes from the LibreOffice dictionaries project (LGPL 3.0). Their license texts are in [`src-tauri/dictionaries`](src-tauri/dictionaries).

Both documents can also be read in the app under **Settings > About & terms**, along with the app version and the open source components it uses. A link in the terms that points to the MIT License opens the **License** tab directly, and the documents follow the app's current language.

![About and terms](docs/screenshots/17-about.png)

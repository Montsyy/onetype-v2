# OneType

OneType is an app for writing and managing `.md` (Markdown) and `.txt` notes on **Windows** and **Android**. Everything runs **offline**: no account, no internet, and your notes are stored as regular files in a folder you choose. Notes can be sent between devices over the same Wi-Fi network or hotspot.

![OneType main window on Windows](docs/screenshots/02-editor.png)

## Contents

- [Download and install](#download-and-install)
- [Getting started: choose a storage folder](#getting-started-choose-a-storage-folder)
- [Managing notes and folders](#managing-notes-and-folders)
- [Writing and formatting](#writing-and-formatting)
- [Find and replace](#find-and-replace)
- [Sending notes to another device](#sending-notes-to-another-device)
- [Receiving notes](#receiving-notes)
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
| `OneType-x.y.z-arm64.apk` | Android 7.0 or later |

**Windows**
1. Run the `setup.exe` file and follow the installation steps. The portable version runs directly.
2. If a SmartScreen warning appears, choose **More info**, then **Run anyway**.
3. To update, run the installer of the new version. Your notes and settings are kept.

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

- **New file** creates a `.md` or `.txt` note. The folder icon button next to it creates a **new folder**.
- Click a folder to expand or collapse it. The last folder you clicked becomes the starting location for new files and folders.
- The **New file** and **New folder** windows always show the destination **Location**. Press **Change** to pick another folder before pressing **Create**.
- Files that are not inside any folder are grouped under **Files without a folder**. Click the group header to hide or show its contents and keep the list tidy. This click also makes the main folder the starting location for new files. Whether the group is hidden or shown is remembered the next time you open the app, and the group opens automatically when you create a new file in the main folder.
- The **⋯** button on a file offers **Rename**, **Move**, **Send via LAN**, and **Delete**.
- The **⋯** button on a folder offers **New file here**, **New subfolder**, **Rename**, **Move**, **Send folder contents**, and **Delete folder**.
- The **Search files...** box searches by file or folder name.
- The **Recent / Name** button changes the sort order.
- The **Reload** button (circular arrow icon) refreshes the list. The list also refreshes automatically when you return to the OneType window.

> Deleting a file or folder is permanent. OneType always asks for confirmation first.

![Choosing the location of a new file](docs/screenshots/15-new-file.png)

<p>
  <img src="docs/screenshots/08-android-list.png" alt="File list on Android" width="260">
</p>

## Writing and formatting

Notes are saved automatically whenever you stop typing, so there is no save button to remember. You can still press `Ctrl+S` to save right away.

- **Formatting toolbar:** heading, bold, italic, strikethrough, code, link, bulleted list, numbered list, checklist, quote, undo, redo, and [find and replace](#find-and-replace).
- **View modes** for `.md` files: **Edit**, **Side by side** (editor and preview together on wide screens), and **Preview**. On phones, use the eye button to switch to Preview.
- Pressing Enter inside a list or checklist automatically continues with the next item.
- The status bar shows the cursor position along with the word and character count.
- Images with relative paths, such as `![](images/photo.png)`, are displayed from the storage folder. Links to other notes in the same folder can be clicked to open them.
- `.txt` files open as plain text without Markdown formatting.

<p>
  <img src="docs/screenshots/09-android-editor.png" alt="Editor on Android" width="260">
  &nbsp;
  <img src="docs/screenshots/10-android-preview.png" alt="Preview on Android" width="260">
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

When the transfer finishes, the received files are listed and you can open them right away. The sender's folder structure is kept. Files whose names already exist are never overwritten. They are saved under a new name instead, such as `note 2.md`.

![Notes received successfully](docs/screenshots/06-receive-done.png)

## Auto-import from the Download folder (Android)

`.md` files you download from a browser, email, or chat app usually land in the **Download** folder. OneType automatically **moves** those `.md` files into the active storage folder when the app opens or comes back to the screen, then shows a notification such as *"2 new .md files imported"*.

- To scan manually at any time, open the **Settings** menu (the sliders icon in the top right corner) and press **Scan Downloads now**. This works even when automatic import is turned off.
- If a file name already exists, the new file gets a number, such as `note (1).md`. Existing files are never overwritten.
- To turn off automatic import, switch off **Auto-import Downloads** in the same menu.

<p>
  <img src="docs/screenshots/13-android-settings.png" alt="Appearance and Auto-import settings on Android" width="260">
</p>

## Appearance and settings

Press the **Settings** icon (the sliders icon) in the top right corner to open the settings menu:

- **Language:** Indonesia or English.
- **Theme:** System, Light, or Dark.
- **Font size** for the editor and preview.
- **Editor font:** Monospace or Sans.
- **Line numbers** in the editor.
- **Animations:** transitions and motion effects across the app, for example when opening windows, expanding folders, or switching themes. Turn them off if you prefer instant changes without effects. If your device is set to reduce motion, this option is off by default.
- **Auto-import Downloads** and **Scan Downloads now** (Android only).
- **About & terms:** app version, Terms and Conditions, and license.

![Dark theme and appearance settings](docs/screenshots/07-dark-theme.png)

## English and Indonesian

OneType is available in **English (US)** and **Indonesian**. Switch languages in the **Settings** menu under **Language**, or with the **Indonesia / English** switch on the folder selection screen. All screens, messages, and notifications switch immediately without restarting the app, and your choice is remembered for next time.

![OneType in Indonesian](docs/screenshots/16-indonesian.png)

## Keyboard shortcuts

| Shortcut | Action |
| --- | --- |
| `Ctrl+N` | New file |
| `Ctrl+Shift+N` | New folder |
| `Ctrl+S` | Save now |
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

## FAQ and troubleshooting

**Where are my notes stored?**
In the storage folder you chose, as regular `.md` and `.txt` files. You are free to open them with other apps, copy them, or back them up. If the open file is changed by another app, OneType reloads it when you return to the OneType window or press **Reload**.

**Does OneType need the internet?**
No. Every feature works offline. Sending notes only uses the local network (Wi-Fi or hotspot) and never goes through a server.

**The receiver can't find the sender.**
- Make sure both devices are connected to the same Wi-Fi network or hotspot.
- Public Wi-Fi (cafes, campuses, offices) often blocks communication between devices. Use your home Wi-Fi or a hotspot from one of the phones.
- On Windows, allow OneType in Windows Firewall for **Private** networks, and make sure your Wi-Fi network profile is **Private**, not **Public**.
- Try scanning the QR code instead of typing the code, because the QR code contains the sender's address directly.

**The code is rejected or has expired.**
Codes are valid for only 10 minutes and for one receiver. Press **Create new code** on the sending device, then try again.

**The camera doesn't open when scanning a QR code.**
Allow camera access when asked. If you denied it before, press **Open app permission settings** in the error message, turn on the **Camera** permission, then try again. You can always type the 6-digit code manually instead.

**Notes don't show up or can't be saved on Android.**
Make sure the **All files access** permission for OneType is turned on in Android settings, then press the **Reload** button in the file list.

**Is sending notes secure?**
Codes are short-lived, work for one receiver only, and the transfer stops automatically after several wrong code attempts. Data is sent unencrypted over the local network, so use this feature on networks you trust, such as your home Wi-Fi or your own hotspot.

**Transfer size limits.**
Up to 100 files per transfer, 10 MB per file, and 50 MB in total. Only `.md` and `.txt` files can be sent.

## License and terms

OneType is released under the [MIT License](LICENSE). Use of the app is governed by the [Terms and Conditions](TERMS.en.md) ([Indonesian version](TERMS.md)), which cover data and privacy, device permissions, transfers over the local network, Auto-import Downloads, and limitation of liability.

Both documents can also be read in the app under **Settings > About & terms**, along with the app version and the open source components it uses. A link in the terms that points to the MIT License opens the **License** tab directly, and the documents follow the app's current language.

![About and terms](docs/screenshots/17-about.png)

# OneType Terms and Conditions

Last updated: December 17, 2026

These Terms and Conditions govern your use of the OneType app (the "App") for Windows, Linux, and Android. By installing or using the App, you agree to the following terms. If you do not agree, please do not install or use the App.

## 1. About the App

OneType is a fully offline editor for `.md` (Markdown) and `.txt` notes, with a file manager and file transfer over the local network. The App is developed by Montsyy (the "Developer") and provided free of charge.

## 2. License

OneType's source code is released under the [MIT License](LICENSE). Your rights to use, copy, modify, and distribute this software are governed by that license. If this document and the MIT License differ regarding those rights, the MIT License prevails.

The App also includes third-party open source components, including Tauri, Svelte, CodeMirror, marked, DOMPurify, qrcode, jsQR, and spellbook, as well as spell check dictionaries: the English dictionary from SCOWL (MIT and BSD style licenses) and the Indonesian dictionary from the LibreOffice dictionaries project (GNU LGPL 3.0). Each component remains subject to its own license.

## 3. Data and privacy

- OneType requires no account and does not collect, transmit, or sell your data. The App contains no ads, analytics, or telemetry.
- Notes are stored as regular files in the storage folder you choose, and the App's settings are stored on your own device. All notes you create remain yours.
- The App does not need the internet. Images from the internet are not loaded and external links are not opened. The local network is only used for Send, Receive, trusted devices, and sync (see section 5).
- The App never connects to the internet, including to check for new versions.
- Spell check runs entirely on your device. Words in your notes and your personal dictionary are never sent anywhere.

## 4. Device permissions

The App only requests the permissions its features need:

- **All files access (Android):** to read and save notes in the folder you choose and for Auto-import Downloads.
- **Camera (Android):** only active while Scan QR is open. Camera images are processed on the device and are never stored or sent anywhere.
- **Local network:** to find other devices and transfer files over the same Wi-Fi or hotspot. On Windows, the system may ask for Firewall permission the first time you send files.
- **Vibration (Android):** for brief feedback when a QR code is scanned successfully.
- **Notifications and foreground service (Android):** when **Stay active in the background** is on, the App runs a service that keeps the device reachable by trusted devices on the local network and shows a notification while that service runs. The service never connects to the internet. You can turn it off in **Trusted devices**.

## 5. Send and Receive over the local network

- Files travel directly between devices on the same local network, without passing through any server or the internet.
- Each transfer uses a 6-digit code that is valid for 10 minutes and can only be used by one receiving device. Anyone on the same network who knows the code or scans the QR code can become the receiver, so share the code only with the person you intend.
- Data is sent without encryption. Use this feature only on networks you trust and avoid sending sensitive information over public Wi-Fi.

## 6. Auto-import Downloads (Android)

When enabled, OneType automatically moves `.md` files from the Download folder to your storage folder. Files are moved, not copied, so they no longer remain in the Download folder. You can turn this feature off at any time in Settings.

## 7. Your responsibilities

- You are responsible for the content of the notes and files you create, store, or send with the App.
- Deleting a file or folder in OneType removes it permanently and cannot be undone.
- If you choose App internal storage on Android, your notes are deleted when the App is uninstalled.
- Back up important data regularly, especially before changing your storage folder, uninstalling the App, or switching devices.
- Use the App in accordance with applicable law and do not use it to store or distribute content that infringes the rights of others.

## 8. No warranty

The App is provided "as is" and "as available", without warranty of any kind, express or implied, including but not limited to the warranties of merchantability, fitness for a particular purpose, and noninfringement. The Developer does not guarantee that the App is free of errors, runs without interruption, or works on every device.

## 9. Limitation of liability

To the extent permitted by applicable law, the Developer is not liable for any loss or damage, including loss or corruption of data, arising from the use of or inability to use the App.

## 10. Changes

The Developer may release new versions of the App and update these Terms and Conditions at any time. The latest terms are included in every release and can be read in the App under **Settings > About & terms**. By continuing to use the App after an update, you agree to the new terms.

## 11. Governing law

These Terms and Conditions are governed by and construed in accordance with the laws of the Republic of Indonesia.

## 12. Contact

Questions, suggestions, or problem reports can be sent to the Developer via GitHub: [github.com/Montsyy](https://github.com/Montsyy).

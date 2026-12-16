[На русском](../README.md) · [Download v0.1.0 for Apple Silicon](https://github.com/Neky777/music/releases/tag/v0.1.0) · [Report an issue](https://github.com/Neky777/music/issues/new/choose)

# BETWEEN Music for Mac

Keep Yandex Music in a corner of your screen while you work. Press **⌘3** to turn the main window into a 320 × 180 pt player. Drag the track title to move it. The colored pin keeps the player above other windows across macOS Spaces.

![BETWEEN Music in mini mode with the pin enabled](screenshots/mini-player.jpg)

This independent client has a **Russian interface**. It uses Rust, GPUI, Metal and AppKit, with AVFoundation for playback. No Electron or embedded browser. You can try a local audio file without signing in. Streaming uses an unofficial API and depends on your region, account and subscription.

## Before you install

- Apple Silicon only (ARM64, M1 or later). The app declares macOS 14 as its minimum. The player was tested on an M1 Pro running macOS 27.0.1. A separate [automated startup check](../CHECKS.md#проверка-публичного-dmg) passed on macOS 15.8.3 and 26.7.3. Native Liquid Glass requires macOS 26 or later. There is no Intel build. A Windows version is not planned.
- Version 0.1.0 is ad hoc signed. It has no Developer ID signature or Apple notarization. macOS may block it. Read [Apple’s guidance](https://support.apple.com/en-us/102445) before deciding whether to open it. Do not disable Gatekeeper.
- Download the DMG and its matching `.sha256` file from the [same release](https://github.com/Neky777/music/releases/tag/v0.1.0). From Terminal, with both in Downloads, run the following.

```sh
cd ~/Downloads
shasum -a 256 -c BETWEEN-Music-macOS-arm64.dmg.sha256
```

Stop if verification fails. A match confirms file integrity against that checksum, not the identity of the developer. If you trust the source, open the DMG and drag BETWEEN Music to Applications. A [source build guide](guide.md#сборка-из-исходников) is available in Russian.

## First listen

1. Open a local audio file with **⌘O** (Открыть аудиофайлы). Try **⌘3**, switch between two regular desktops, then press **⌘1** to restore the large window with the player focused. **⌘P** toggles the pin. Full-screen apps and system windows may behave differently.
2. For Yandex Music, choose **Войти с Яндекс ID**. The button that opens the browser also copies a temporary device code. Paste it on Yandex’s page and approve access there. Never share that code. Press **⌘F** to search or try **Моя волна** for recommendations.
3. Click the current cover to expand the player. **⌘J** opens the queue, **⌘S** toggles shuffle, **⌘W** hides the window while playback continues. Use the menu bar to bring it back. **⌘Q** quits.

![Expanded player with a violet accent](screenshots/player-violet.jpg)

## Account and feedback

Tokens are stored in macOS Keychain. Library metadata, playback state, file paths in the local queue and recent plays can be stored under `~/Library/Application Support/BETWEEN Music`. Signing out via **Выйти** removes the token and library cache, leaving local state. Playback reports and recommendation feedback go to Yandex.

If the player disappears when you switch Spaces, please [report the steps](https://github.com/Neky777/music/issues/new/choose) with the app version, macOS version, chip and window mode. Issues are public. Leave out tokens, device codes, authorization links, private file paths and library data.

[Testing and limitations, in Russian](../CHECKS.md) · [Source](https://github.com/Neky777/music)

## License

Original code is available under the [MIT License](../LICENSE). The BETWEEN Music brand, logo, artwork and media are excluded. See [licensing scope and third-party notices](../NOTICE.md).

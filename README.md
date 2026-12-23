<p align="center">
  <img src="assets/icon.png" width="112" alt="Youtube Music icon">
</p>

<h1 align="center">Youtube Music</h1>

<p align="center">
  A lightweight Windows desktop client for YouTube Music with Discord Rich Presence.<br>
  Built with Rust and a native WebView2 window — no Electron, no extra browser.
</p>

## ✨ Highlights

- **Native & lightweight** — Rust + `tao`/`wry` + WebView2; the app embeds `music.youtube.com` directly.
- **Discord Rich Presence** — shows the current track, artist, album art and live progress.
- **True playback state** — pause, resume and track changes are read from the actual HTML5 media element.
- **Custom controls** — title bar, floating mini-player, tray menu and Windows taskbar buttons.
- **Audio tools** — built-in 10-band equalizer, preamp, volume boost, mono audio and normalization.

## 🚀 Features

### YouTube Music experience
- Embeds YouTube Music in a clean native window (no browser needed).
- Custom now-playing title bar with album art, track title/artist, progress, media controls and custom window buttons.
- Home button and logo/song area click return to the YouTube Music home page.
- Interface themes and English/Türkçe language support.

### Discord Rich Presence
- Displays the currently playing song on Discord with song name, artist and album artwork.
- Live progress bar while playing; timestamps are removed on pause.
- Pause badge with `Paused` text (combined with repeat/shuffle info when active).
- Repeat-one, repeat-all and shuffle badges.
- Discord buttons for the current song and the project website (each can be hidden).
- Options to hide paused activity, disable progress, keep the music button while paused, or turn Discord presence off completely.

### Floating mini-player widget
- Small always-on-top window with track info, artwork, progress and media controls.
- Compact mode, lock and opacity controls; remembers its position on screen.
- Toggle from the title bar or settings; close/minimize actions can switch directly to the widget.

### Audio & equalizer
- 10-band Web Audio equalizer with presets and preamp.
- Volume boost, mono audio and loudness normalization with limiter protection.

### Windows integration
- System tray icon with quick settings and now-playing controls.
- Windows taskbar thumbnail buttons (previous / play-pause / next).
- Global shortcut `Ctrl+Shift+M` to show the main window; optional media hotkeys.
- Desktop notifications for track changes.
- Launch at Windows startup, single-instance lock and branded audio session in the Windows volume mixer.

### Connectivity & updates
- Internet connection check on startup with a localized retry/continue overlay.
- Automatic update check via GitHub and GitLab Releases.
- Forced in-app monochrome update screen: downloads, silently installs and restarts the app.

### Settings
- Choose what the close button does: minimize to tray, switch to floating widget or exit.
- Choose what the minimize button does: minimize to taskbar, tray or floating widget.
- Toggle Discord presence/buttons, widget visibility and always-on-top.
- Theme, language, notifications, global hotkeys, update check and launch-at-startup options.
- Settings search/filter and configuration backup/import/export.

## 🔒 Privacy

This project is developed under the auspices of [cihatksm.com](https://cihatksm.com) and is completely open source. No hidden data collection or tracking takes place.

- The project does not collect any personal data.
- Interactions with YouTube Music and Discord are only used to display song information.
- No analytics or tracking tools are used.
- Your YouTube session and cookies stay inside the local WebView2 profile; the app does not read or transmit them.
- **No ad blocking, bypassing or hiding** — advertisements play normally.

## 📋 Requirements

- Windows 10 or Windows 11
- Microsoft Edge WebView2 Runtime (pre-installed on Windows 11 and most Windows 10 systems)
- Discord desktop application
- Internet connection

## ⚙️ Installation

1. Download the latest setup from [GitHub Releases](https://github.com/cihatksm/youtube-music-discord-rpc/releases) or [GitLab Releases](https://gitlab.com/CihatKsm/youtube-music-discord-rpc/-/releases).
2. Run the installer (user-scoped install, no administrator rights required).
3. Open Discord and sign in.
4. Open **Youtube Music**, sign in to YouTube Music and start playing music.

## 🖱️ Usage tips

- The title bar gear opens settings; the equalizer and widget have their own buttons.
- Closing the window can keep the app running in the system tray or switch to the floating widget.
- Press `Ctrl+Shift+M` to bring the main window back.
- Settings are stored at `%APPDATA%/com.cihatksm.youtube-music-discord-rpc/config.json` (compatible with the previous Electron version).

## 🛠️ Development

Make sure stable Rust is installed: <https://rustup.rs>

```bash
# Run in development mode (debug logs + development Discord application ID)
cargo run

# Build the optimized release binary
cargo build --release
```

The release executable is written to `target/release/ytmusic-discord-rpc.exe`.

- Pass `--dev` to enable development logging with a release build.
- Pass `--minimized` to start minimized to the tray.
- Run the full local check with `./scripts/check` (Git Bash on Windows; Node.js is used for the JS tests).

## 📦 Installer

The Windows installer is built with NSIS:

```bash
cargo build --release
makensis installer.nsi
```

The generated setup file is written to `out/Youtube Music-v<version>-Setup.exe`.

## 🔐 Code Signing

See [`SIGNING.md`](SIGNING.md) for details on signing the Windows executable to reduce SmartScreen warnings.

## 🤝 Contributing

Contributions are welcome:

1. Fork the repository.
2. Create a branch from `main` for your change.
3. Follow the project rules in [`AGENTS.md`](AGENTS.md) and keep changes focused.
4. Make sure `./scripts/check` is green.
5. Commit your changes and open a pull request.

## 📝 License

Licensed under the [MIT License](LICENSE).

## 📞 Contact

- Website: [cihatksm.com](https://cihatksm.com)
- GitHub: [@cihatksm](https://github.com/cihatksm)
- GitLab: [@CihatKsm](https://gitlab.com/CihatKsm)

---

Developed by [cihatksm.com](https://cihatksm.com) — open to community contributions.

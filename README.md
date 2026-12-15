# YouTube Music Discord RPC

This project is an application that displays your currently playing tracks from YouTube Music as "Now Playing" on Discord. It is written in Rust using a native WebView (WebView2 on Windows) instead of Electron.

## 🛡️ Privacy Policy

This project is developed under the auspices of [cihatksm.com](https://cihatksm.com) and is completely open source. The open-source nature of the project serves as proof that the code is fully transparent and no hidden data collection is taking place.

### Data Collection and Privacy

- The project does not collect any personal data from users
- Interactions with YouTube Music and Discord platforms are only used to display song information
- No analytics or tracking tools are used
- All code is open source and distributed under the [MIT License](LICENSE)

## 🚀 Features

- Embeds YouTube Music in a lightweight native window (no browser needed)
- Custom now-playing title bar with album art, track title/artist, playback progress, media controls and custom window buttons
- Floating mini-player widget:
  - Small always-on-top window with track info, artwork, progress and media controls
  - Toggle from the title bar button or settings page
  - Remembers its position on screen
  - Close/minimize actions can switch directly to the widget
- Settings page (title bar gear icon or tray menu):
  - Choose what the close button does: minimize to tray, switch to floating widget or exit
  - Choose what the minimize button does: minimize to taskbar, tray or floating widget
  - Toggle Discord presence buttons
  - Show/hide the floating widget and toggle always-on-top
  - Switch the interface language between English and Türkçe
- Displays currently playing songs from YouTube Music on Discord
- Shows song name, artist, and album artwork
- Real-time updates
- System tray icon with quick settings:
  - Show/hide the YouTube Music button on Discord presence
  - Show/hide the ad/support button on Discord presence
- Windows taskbar thumbnail buttons (previous / play-pause / next)
- Global shortcut `Ctrl+Shift+M` to show the main window
- Playing track pause detection
- Automatic update check via GitHub and GitLab Releases
- Very low system resource usage

## 📋 Requirements

- Windows 10/11 (requires the Microsoft Edge WebView2 Runtime, pre-installed on Windows 11 and most Windows 10 systems)
- Discord desktop application
- Internet connection

## ⚙️ Installation

1. Download the latest version from the [GitHub Releases](https://github.com/cihatksm/youtube-music-discord-rpc/releases) or [GitLab Releases](https://gitlab.com/CihatKsm/youtube-music-discord-rpc/-/releases) page
2. Run the downloaded file
3. Open Discord
4. Use the bundled YouTube Music window to play music

## 🛠️ Development

Make sure Rust (stable) is installed: <https://rustup.rs>

```bash
# Run in development mode (debug logs + development Discord application ID)
cargo run

# Build optimized release binary
cargo build --release
```

The release executable is produced at `target/release/ytmusic-discord-rpc.exe`.

Configuration is stored in `%APPDATA%/com.cihatksm.youtube-music-discord-rpc/config.json` (compatible with the previous Electron version).

You can pass `--dev` to enable development logging with a release build.

## 📦 Installer

The Windows installer is built with NSIS:

```bash
cargo build --release
makensis installer.nsi
```

The generated setup file is written to `out/Youtube Music Discord RPC-v<version>-Setup.exe`.

## 🔐 Code Signing

See `SIGNING.md` for details on signing the Windows executable to reduce SmartScreen warnings.

## 🤝 Contributing

If you want to contribute to the project:

1. Fork this repository
2. Create a new branch (`git checkout -b feature/amazing-feature`)
3. Commit your changes (`git commit -m 'Add some amazing feature'`)
4. Push to the branch (`git push origin feature/amazing-feature`)
5. Open a Pull Request

## 📝 License

This project is licensed under the MIT License. See the [LICENSE](LICENSE) file for details.

## 📞 Contact

- Website: [cihatksm.com](https://cihatksm.com)
- GitHub: [@cihatksm](https://gitlab.com/CihatKsm)

---

This project is developed by [cihatksm.com](https://cihatksm.com) and is open to community contributions.

# Sharplay - Play music lightly!

A desktop music player for Windows 10/11 built in Rust with `rodio`, focused on local MP3 archives.

## Downloads
See the **Releases** tab for prebuilt Windows binaries.

## Features
- Local MP3 library (discover, tracks, playlists, artists, favorites, recently played)
- Playback queue, gapless playback, smooth transitions, and crossfade
- Equalizer and audio settings
- Minimize to system tray and optional Discord Rich Presence

## Building  Windows 10/11(x64)
1. Install Rust via [rustup.rs](https://rustup.rs) (`stable`, `x86_64-pc-windows-msvc`).
2. Install the "Desktop development with C++" workload from Visual Studio Build Tools.
3. In the project directory:
   ```powershell
   cargo build --release

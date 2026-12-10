![Make Audio Shine — Windows soundboard with global hotkeys and VB-Cable support](assets/banner.png)

# Make Audio Shine 0.5.5 Beta
P.s. Yes, it's vibe coded if you wanted to know

## Native setup wizard

Run `./installer/build-native.ps1` from Windows x64 with Rust, the MSVC build tools, and NSIS installed. If NSIS is outside your PATH, pass its absolute path with `-MakeNsis`. The output is `dist/MakeAudioShine-Native-Setup-x64.exe`. The wizard uses DirectX 12 and opens the classic installer if graphics initialization fails. Use `--classic` to open that installer directly, `--software` to request the DirectX software adapter, or `--preview` to try the graphical UI. The wizard checks for VB-Cable when selected and offers the vendor download on the Finish screen when needed.

Windows-first soundboard built with Rust, egui/eframe 0.31.1, and Rodio (CPAL/WASAPI on Windows). The native visual design follows the HTML v0.5 prototype in design/. The source includes Cargo.lock and the embedded visual assets. The original HTML file retains its prototype name.

## Build on Windows x64

This build targets 64-bit Windows 10 and 11. The soundboard uses DirectX 12 on Windows. Start it with `--software` to use the DirectX software adapter, or `--opengl` to use OpenGL. Windows 7, 8 and 8.1 require a separate compatibility build and testing. [Rust Windows target requirements](https://doc.rust-lang.org/rustc/platform-support/windows-msvc.html)
Install stable Rust with the MSVC toolchain from https://rustup.rs/ and Visual Studio Build Tools with Desktop development with C++. From a terminal in this directory:

```powershell
cargo run
cargo test
cargo build --release
```

The release executable is `target/release/make-audio-shine.exe`. Run `./build.ps1 -SkipInstaller` in PowerShell to create the portable ZIP. Omit the switch to also build the classic installer with NSIS installed (https://nsis.sourceforge.io/). The GitHub Actions workflow builds and tests the project on Windows. The installer keeps the existing per-user install path for upgrades. The uninstaller keeps collections and settings by default and offers to remove them.

## Storage
Default: `Collections/` next to the executable; configuration in `settings.json` next to executable. If that location is not writable, both use the same LetMemeShine folder under LocalAppData as earlier versions. Settings > General > Choose library folder opens or initializes a library at that path (it does **not** copy or migrate existing collections). Library metadata is in `library.json`; imported files are copied into `audio/`. Move the entire library directory manually with the application closed, then choose its new location. Audio remains local. Deletion removes entries but deliberately retains underlying files (including shared copies) for recovery. No cleanup or backup manager yet. Do not run multiple instances against the same library. If a JSON file cannot be parsed, the app blocks library edits until another folder is selected. Back up files before testing.

## Native features
- Native GUI with original Ocean palette plus four presets and custom colors; two layouts, independently scrolling sections and collection sidebar, square/horizontal cards, search, collection types.
- Collection creation, rename/type change, deletion; clip import by file picker or drag/drop, context menu, rename, per-clip volume/loop, duplicate, move, reorder, delete. Mixed collections classify dropped files as sounds; choose Add audio → Add tracks to import music. In mixed collections, drag a card between Sounds and Tracks or use the card context menu to change its type. The entry keeps its existing audio file, shortcut, and clip settings.
- Local speaker playback, overlapping sound instances with limit, one music track at a time, pause, seek where supported, independent Monitor and Mic send levels, plus category volume, stop all. Looping uses Rodio repeat_infinite (can buffer the decoded audio; long looping tracks require a better streaming implementation). No loudness normalization or limiter yet; overlapping loud clips can clip, so start at low volume.
- Settings → Audio has input and output device selectors, a test tone, and a live microphone level meter. The meter uses the selected input and stores only the peak level.
- Assign a letter or digit to a clip. In Settings → Hotkeys, choose which of Ctrl, Alt, and Shift to hold with that key in other Windows apps. All three are selected by default. Clearing all three disables background shortcuts. The assigned key alone works in Make Audio Shine. Shortcuts apply to the current collection.
- Locally embedded Encode Sans Semi Expanded typography and Lucide SVGs. See THIRD-PARTY-NOTICES.md for the asset licenses.


## Voice routing on Windows

When uninstalling Make Audio Shine, select **Also uninstall VB-Cable** if you want to open the installed VB-Audio removal utility. Confirm the driver removal in that utility and restart Windows if prompted.

1. Install VB-Cable if needed and restart Windows after the driver installation. VB-Cable is a third-party driver by VB-Audio. It is donationware and the vendor welcomes contributions. [VB-Audio download and support](https://vb-audio.com/Cable/)
2. On the first launch, the app opens Settings → Audio. Choose your physical microphone under Input device and your speakers or headphones under Monitor output. You can change these settings later.
3. Make Audio Shine selects the installed VB-Cable playback endpoint automatically. In Discord or another voice app, choose **CABLE Output** as the microphone.
4. Voice passthrough starts enabled when VB-Cable and your microphone are available. **Stop sending voice** closes the microphone stream and saves your preference.
5. In the bottom player, **Monitor** controls local clip playback, **Mic send** controls clips sent to the voice app, and **Voice** controls your microphone. Click the microphone icon beside **Voice** to mute it. Under Settings → Audio → Volume, **Mute microphone during playback** temporarily mutes your voice until all sounds and tracks have stopped or paused.

For automatic switching, set your usual microphone as the Windows default, select **Default** as the input in Discord, and check **Use CABLE Output on startup** in Settings → Audio. When VB-Cable is available and selected for clip output, Make Audio Shine changes the Windows default input when it starts and restores the previous input when it closes normally or you uncheck the option. Apps that follow the Windows default will share the change. If you select a different default while Make Audio Shine is open, it keeps your new choice. After a forced termination, you may need to select your usual microphone in Windows manually.

The app's installer can offer to open the original VB-Audio setup if the cable is missing. To include it in a build, pass `-VbCableDir` with the directory containing the complete original extracted vendor package. Installers built without that option offer the official download page instead. [VB-Audio distribution terms](https://vb-audio.com/Services/licensing.htm)


# Desktop portability

The shared application uses XCap for monitor/window capture, Tauri for windows,
tray and single instance, the Tauri global-shortcut/autostart plugins, arboard for
clipboard text/images, Enigo for copy/paste chords, keyring for credentials, and
zhconv with OpenCC tables for Chinese conversion. Translation HTTP, caching,
history, documents, model management and the inference protocol are shared code.

The selection overlay reproduces the original Qt interaction: drag and release
to recognize, reject tiny selections, right-click/Esc to cancel, language swap,
optional frozen background and dimming. The default live overlay is translucent;
it hides before capturing so it cannot recognize its own selection border.

## Remaining system adapters

- `src-tauri/src/platform/windows.rs`: legacy credential reading, rich clipboard
  snapshots/sequence numbers, child-process Job cleanup, and optional Windows
  capture exclusion. Windows 10 build 19041+ uses display affinity only while
  sampling; other systems or unsupported windows temporarily hide and restore
  the app windows through Tauri. These are optional
  Windows compatibility/safety helpers, not the shared screenshot or hotkey code.
- `platform/windows_ocr.rs`: optional Windows OCR; RapidOCR is the portable default.
- `desktop.rs`: conditional executable names, background process flags and optional
  Windows language settings. Keyring chooses the system credential store.
- Inference executables must be packaged for each OS/architecture. GGUF and Argos
  language packages are reusable. The automatic embedded EasyOCR installer and
  pinned llama.cpp runtime download currently target Windows x64; other systems
  need equivalent native runtime bundles before distribution.

Only Windows has been built and tested here. macOS screen-recording/accessibility
permissions and retina coordinates need hardware testing. Linux Wayland restricts
global shortcuts and simulated input; XCap itself documents partial Wayland
support. Generic non-Windows clipboard restoration currently covers text/images;
rich HTML/RTF round-trip needs platform testing before enabling automatic replace
in a release. An unknown focused window prevents automatic replacement.

## Building for a desktop OS

Build the inference runtime from `engine/PaperBridge-runtime.spec` using that OS's
Python/PyInstaller, then `cargo build --release --locked` in `src-tauri`. Package
the resulting runtime directory beside the UI binary under `runtime/` and the
matching CPU llama.cpp executables beside the GGUF under `translators/hymt/`.
The Windows artifact cannot be copied to macOS/Linux as an executable.

References: [XCap](https://docs.rs/crate/xcap/0.9.10),
[Tauri global shortcuts](https://v2.tauri.app/plugin/global-shortcut/),
[arboard](https://docs.rs/arboard/3.7.0/arboard/),
[Enigo](https://docs.rs/enigo/0.6.1/enigo/),
[keyring](https://docs.rs/keyring/3.6.3/keyring/),
[zhconv OpenCC features](https://docs.rs/zhconv/0.4.2/zhconv/).

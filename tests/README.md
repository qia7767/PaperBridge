# Verification

`cargo test --release --locked --manifest-path src-tauri/Cargo.toml` runs native
state, bounds, protocol, memory and persistence tests without loading a model.

`npm ci --ignore-scripts` then `npm run test:ui` runs headless browser checks. Set
`PLAYWRIGHT_BROWSER` to a Chromium/Edge executable; the Windows default is Edge.
IPC is mocked, real service APIs and the desktop are never used. Screenshots and
reports go to ignored `test-results/`. These are layout/protocol checks, not a
claim that native GPU/screenshot/clipboard behavior has been tested on hardware.

Optional native integration fixtures require an explicitly enabled test build:

```powershell
cargo build --release --locked --features test-harness --manifest-path src-tauri/Cargo.toml
python tests/native_context.py --binary path/to/test-harness.exe
```

The fixture uses a new temporary data directory and a loopback-only fake API. It
does not load models. **Never ship the test-harness binary**. Build the final
release again without that feature. `--core-request` in production builds exits
without opening a window and reports that the development interface is disabled.

`npm run test:toolbar` covers color resets, persistent number steppers and preview layouts.
`npm run test:presets` covers named-style CRUD/type isolation, folder controls,
language flags, normal versus forced translation and the optional OCR selector.

`npm run test:history` covers settings undo/redo, grouping, redo branches and page restoration.
`npm run test:colors` covers the app color chooser, screen-pick IPC, scaled pixel overlays and transparent icons.
`npm run test:live` clicks automatic translation on/off after toolbar reparenting and checks that play/pause and region icons paint correctly in all four languages and both themes.

`npm run test:hymt` covers independent HY-MT1.5/HY-MT3 profiles, delayed response isolation, explicit load routing, model compatibility gates, separate installation actions and long GPU-name layout in the four interface languages. It uses mocked IPC and does not download or load model weights.

`npm run test:popup` covers progressive right-tool wrapping, fixed window controls, measured minimum widths, per-type native shadow requests, dismissible timed notices with hover pause, OCR/translation placeholders and synchronized reuse controls. No desktop actions or actual capture/inference are performed.

`npm run test:style-save` verifies the three style-save decisions, custom edits without confirmation, cancellation, save failure recovery, detached settings scope, four-language descriptions and themed tooltips inside modal dialogs. Popup regression checks also cover focus-only Ctrl+wheel text zoom.

Windows native startup tests create/read/remove actual Shell Links in isolated temporary folders only. They verify ownership, idempotence, moved targets and rollback, while migration command matching is tested without registry writes. They never enable autostart in the real Startup folder.

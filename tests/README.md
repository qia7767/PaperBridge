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
checks that first use creates an empty termbase folder and that existing terms
and manual edits survive directory changes. It does not load models.
**Never ship the test-harness binary**. Build the final
release again without that feature. `--core-request` in production builds exits
without opening a window and reports that the development interface is disabled.

`npm run test:toolbar` covers color resets, persistent number steppers and preview layouts.
`npm run test:presets` covers named-style CRUD/type isolation, folder controls,
language flags, normal versus forced translation and the optional OCR selector.

`npm run test:history` covers settings undo/redo, grouping, redo branches and page restoration.
`npm run test:colors` covers the app color chooser, screen-pick IPC, scaled pixel overlays and transparent icons.
`npm run test:live` clicks automatic translation on/off after toolbar reparenting and checks that play/pause and region icons paint correctly in all four languages and both themes.

`npm run test:hymt` covers independent HY-MT1.5/HY-MT3 profiles, delayed response isolation, explicit load routing, model compatibility gates, separate installation actions and long GPU-name layout in the four interface languages. It uses mocked IPC and does not download or load model weights.

`npm run test:api` covers empty and existing API preset lists in all four languages, both inside Settings and in the detached model manager. It verifies first-preset creation, saving, selecting, distinct default names and switching away/back without losing the saved form. IPC is mocked; no API request or real credential write is performed.

`npm run test:model-status` distinguishes missing model files, missing engines, installed but unloaded models, active model profiles and online services in both HY-MT families and all four languages. No weights are downloaded or loaded.

`npm run test:model-selectors` covers blank model selections on clean installs and after model removal, selection of installed alternatives, and device/thread changes that preserve saved model IDs. It exercises HY-MT1.5, HY-MT3 and PaddleOCR in embedded/detached settings and model managers in all four languages, without installing or loading models.

`npm run test:install-busy` checks mouse/keyboard feedback for running and paused installations, stale cross-window state, backend-lock races, and repeated clicks while a sequential batch is running. New selections do not change the submitted batch. The four-language checks mock all downloads and cover embedded and detached model managers.

`npm run test:popup` covers progressive right-tool wrapping, fixed window controls, measured minimum widths, per-type native shadow requests, dismissible timed notices with hover pause, OCR/translation placeholders and synchronized reuse controls. No desktop actions or actual capture/inference are performed.

`npm run test:style-save` verifies the three style-save decisions, custom edits without confirmation, cancellation, save failure recovery, detached settings scope, four-language descriptions and themed tooltips inside modal dialogs. Popup regression checks also cover focus-only Ctrl+wheel text zoom.

Windows native startup tests create/read/remove actual Shell Links in isolated temporary folders only. They verify ownership, idempotence, moved targets and rollback, while migration command matching is tested without registry writes. They never enable autostart in the real Startup folder.

`npm run test:capture` verifies capture drawing/moving, all eight resize handles,
final pointer-release coordinates, DPI mapping, cancel/reset races, flat outside
shades, instant/adjust confirmation and four-language action-toolbar bounds. A
600-event pointer burst checks that layout and DOM writes stay bounded per frame.
This is a headless browser check; native desktop compositor latency is not measured.

`npm run test:reading` covers removal of the editor instruction bubble and keeping
readable text/selection while OCR or translation is pending, including errors,
four interface languages and all three popup types. Native edit-menu filtering
has a command-policy unit test; actual WebView2 menu interaction is not automated.

`npm run test:region` checks native move/resize dispatch for all handles, a single
command per gesture, no pointermove IPC backlog, retry after errors and four UI
languages. Capture/region borders use four thin SVG edge surfaces instead of a
full-selection transparent SVG. Desktop compositor smoothness requires a real
user trial; headless layout counts do not measure that latency.

Capture and region regressions also hold the mouse stationary mid-gesture and
resume: the frame clock must stay active without idle DOM writes, then stop on
release/cancel. Native end events are scoped by gesture token. Diagnostic summary
validation is covered by a native unit test; on-screen presentation remains a
separate Windows hardware measurement.

# Build the independent PaperBridge application

The UI and desktop core are in `src-tauri` and `web`. The separate inference
runtime is built only from `engine/runtime.py`. It does not import the original
Qt application or require `PaperBridge-backend.exe`.

## Windows

Install Rust, the Visual Studio C++ build tools, Windows SDK, WebView2 and Python
3.11 or newer. Run these commands from the repository root. Use a clean virtual
environment; large translation weights are not needed to build the application.

```powershell
python -m venv engine/.venv
engine/.venv/Scripts/python.exe -m pip install --no-deps -r engine/runtime-lock.txt
engine/.venv/Scripts/python.exe -m PyInstaller --noconfirm engine/PaperBridge-runtime.spec --distpath engine/dist --workpath engine/build
python scripts/build_locales.py
python scripts/build_toolbar_defaults.py
python scripts/build_settings_windows.py
cargo test --release --locked --manifest-path src-tauri/Cargo.toml
cargo build --release --locked --manifest-path src-tauri/Cargo.toml
```

For changes to interface translations, run `python scripts/build_locales.py`
before the Rust build. The four language catalogues are bundled in the executable;
see `locales/README.md` for editing and user-content preservation rules.

The executable is `src-tauri/target/release/paperbridge-ui.exe` unless
`CARGO_TARGET_DIR` overrides it. Copy the Rust binary as `PaperBridge.exe`, place the collected inference bundle
under `runtime/`, and copy `engine/runtime.py`, `engine/downloads.py`, `engine/install_progress.py`,
`engine/task_control.py`, and `engine/parallel_download.py` into that directory for the optional
embedded EasyOCR interpreter. Preserve the existing `data/`, `argos/`, and
`translators/hymt/` directories. The HY-MT CPU model and matching llama.cpp CPU
executables live together under `translators/hymt/`.

The earlier project's Python environment was used as the build environment on
this workstation; it is not a runtime dependency. The requirements file records
the tested package versions so a fresh environment can be created independently.
Qt packages are explicitly excluded from the inference bundle.

Run `npm ci --ignore-scripts` and `npm run test:ui` for headless UI/language
checks. `PLAYWRIGHT_BROWSER` may select a Chromium/Edge executable. Reports go to
`test-results/`; no desktop or real translation service is used. Native integration
fixtures are opt-in and documented in `tests/README.md`. Do not enable the
`test-harness` feature for public binaries.

Download/control tests use only local HTTP fixtures:

```powershell
python -m unittest discover -s engine -p test_downloads.py -v
python -m unittest discover -s engine/tests -v
```

For sanitized source/Core archives and dependency notices, see
`docs/RELEASING.md`. A normal public build does not contain fixture commands or
environment-triggered desktop probes. Only Windows x64 has been validated.

For other operating systems, see `PORTABILITY.md`. Build native artifacts on each
system; only the Windows package has been tested here.

Popup toolbar defaults are shared by Rust and JavaScript. Edit `web/toolbar-defaults.json`, then run `python scripts/build_toolbar_defaults.py` before building.

Detached settings windows share the main settings markup and event handlers. After changing `web/index.html` or `web/settings-page-fields.json`, run `python scripts/build_settings_windows.py` before building. Each detached window saves only its own page fields.

The public runtime uses the exact pinned environment in `engine/runtime-lock.txt`.
See [RUNTIME_BUILD.md](docs/RUNTIME_BUILD.md) for native-library build settings,
source archives, redistribution notices, and the headless runtime smoke check.

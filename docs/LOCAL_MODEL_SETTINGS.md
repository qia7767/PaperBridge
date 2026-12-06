# Local model settings contract

Selectable local models should expose the same controls as HY-MT and PaddleOCR:
model, execution device, CPU threads, manual load/release, startup preload where
supported, and automatic release policy. Keep this layout consistent in Settings,
the detached Translation & OCR window and Model management.

`web/engine-catalog.js` owns local-engine capabilities. Its `local()` metadata
drives model controls and release-policy visibility. Future adapters register a
local engine with a `category`, `runtimeKey` and `options` renderer; selectable
large models should set `configurable: true`. Both OCR and translation engines
can use the shared configuration host. Online/API engines do not receive these
local lifetime controls.

`web/local-model-options.js` supplies the common model/device/thread form. A
renderer supplies a label, native state key, three configuration field names,
and an asynchronous metadata reader. The reader returns `models`, `devices`,
`selected_model`, `selected_device`, `cpu_threads` and optional `active` metadata.
Each model has `id`, `name`, `installed` and optional `available` fields. Format
captions and device normalization are optional adapter callbacks. PaddleOCR's
thin adapter is in `web/paddle-options.js`; the established HY editor keeps its
generation-specific behavior and uses the same layout styles.

Model/profile edits use the existing immediate-save behavior; the page's engine,
preload and release-policy choices use Save settings. Wait for pending profile
saves before loading or detaching. Metadata reads must never download files or
load inference weights. Keep reads off the native UI thread, and do not probe
unrelated model families to populate an editor.

For each new native adapter:

- Validate its model/device/thread fields and add them to the providers scope in
  `web/settings-page-fields.json`. A `null` DOM mapping denotes a profile field
  owned by the model editor rather than the main Save settings form.
- Reuse the common local-model form and the existing translation/OCR lifetime
  controls. Add its runtime to `model_lifecycle`, including pinned manual loads,
  scoped popup leases, cancellation and state events.
- Preserve the actually resident profile while a pending model is selected.
  Refresh metadata across settings windows without overwriting unsaved engine or
  release-policy choices.
- Regenerate detached shells with `scripts/build_settings_windows.py`. Never
  maintain a separate hand-written copy of a settings page.
- Check lazy browsing, scoped saves, the four interface languages and window
  synchronization. `tests/providers-window.cjs` includes a future-engine fixture
  that exercises reuse of the common form and automatic release controls.

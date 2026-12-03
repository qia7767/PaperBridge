# 0.2.0-rc.1 development and verification

Release date: 2026-12-03. See [release notes](RELEASE_NOTES.md) for user-facing
changes and download choices. This candidate includes the previously local
HY-MT3, immersive styling and selection-response work.

## Model generation isolation

HY-MT1.5 and HY-MT3 have separate profiles, pending selections, process lifecycles,
load/cancel states and installation folders. Browsing and saving settings never
implicitly loads or releases a model. Official revisions, filenames, sizes,
license paths and SHA-256 values are pinned in the catalogue.

HY-MT3 1.8B / 7B GGUF headers use `hunyuan-dense`, supported by the pinned b9048
backend. Full-weight inference has not been validated in this release work.
The 30B-A3B `hy_v3` architecture is unsupported by that backend; its entries and
FP8-format entries remain disabled. No large-model CPU loading was used for tests.

## Interaction and reading

Capture drawing/moving/resizing uses a frame clock throughout held-button
interaction, including stationary pauses. Idle ticks do not rewrite the DOM;
release and cancellation stop the clock. Borders use four thin SVG edge surfaces.
Live-region window geometry follows the native OS drag loop, with coalesced
state notifications and automatic OCR paused while a region is being edited.
Native release events carry gesture tokens, avoiding stale end-event races.

Existing reading text stays visible while replacements are pending. Empty
editors show progress placeholders. Popup styles, toolbars, scrollbars and native
shadows are independently configured for each popup type. Named-style saving
provides explicit update/apply choices. Ctrl+wheel changes text size only when
the popup has focus. Windows autostart uses a per-user Startup shortcut.

The latest 16 interaction timing summaries are stored locally in
`data/interaction-timing.json`. They measure renderer frame gaps and
input-to-paint latency; they do not measure physical display presentation.

## Release checks

- 88 native tests, including generation isolation, persistence, startup shortcuts
  in isolated folders and numeric/bounded interaction-summary validation.
- 69 localized UI states, plus headless capture, region, popup and reading checks.
- Held-button stop/resume checks verify an active clock, no idle DOM writes and
  stopping on release/cancel. Native command routing is exercised through mocks.
- Local user feedback reports improved stop/resume selection responsiveness.
- Production builds disable the development test interface. Tests do not load
  model weights or manipulate the user's desktop.

Multi-monitor, GPU/model combinations, full-weight HY-MT3 inference and clean
Windows installations still need hardware acceptance. Runtime components are
unchanged from the reviewed initial release; matching sources and notices are
provided with the candidate. Public packages exclude personal data, caches,
large translation weights and development interfaces.

# Local next-version preview

Held-button stop/resume follow-up: capture and native-region renderers keep an
animation-frame clock for the duration of the gesture, including stationary
pauses. Idle ticks perform no DOM writes and release/cancel stops the clock.
Windows reports native drag release with a gesture token so a late end event
cannot stop a newer gesture. Bounded timing summaries (last 16 gestures) are
written in the background to `data/interaction-timing.json`; they record renderer
frame gaps and input-to-paint delays, not native display-presentation latency.

Follow-up to visual drag feedback: live recognition regions now use the native OS
move/resize loop, avoiding per-pointer IPC/geometry roundtrips. Geometry is saved
immediately while toolbar state notifications are coalesced. Automatic OCR waits
for drag release and settling. Both overlays use four thin SVG edge surfaces,
avoiding large transparent SVG repaint targets during resize. Non-frozen capture
metadata no longer clones the full screen bitmap; capture overlays disable native
window shadows. These changes need a user trial on the actual Windows compositor;
zero headless layout flushes alone do not establish visual smoothness.

Capture selection now batches high-rate pointer updates into animation frames,
uses transforms for movement and four flat outside shades instead of a large
spread shadow. Resize/move/release coordinates and interrupted gestures are
covered by headless regression checks, including physical-pixel conversion.

Reading popups keep the previous translation while its replacement is pending;
empty editors continue to show OCR/translation progress placeholders. The sentence
alignment instruction tooltip is removed. Windows popup context menus retain
native undo/redo, cut/copy, paste/plain-text paste and select-all commands, with
browser/OS tools omitted. These changes remain local and are not published.

This work stays on `local/hymt3`; it is not part of GitHub v0.1.0-rc.1.

## Included

- Separate HY-MT1.5 / HY-MT3 engine tabs, popup and document selectors.
- Independent pending model/device/thread/preload settings, process state,
  active selection, CPU/Vulkan installation folders and cancellation.
- Official pinned HY-MT3 1.8B / 7B GGUF installation entries. Unsupported
  30B-A3B and FP8 entries are labelled and disabled before installation/load.
- Compact device names with full hover descriptions in embedded and detached
  settings. Browsing models and saving settings never loads/unloads models.
- Local immersive changes: header action icons, independently controlled
  scrollbars, narrower immersive windows and 10–200% text zoom.

## Verification and release gate

81 native tests pass. Headless checks cover the independent generation profiles,
late response isolation, explicit load routing, installation dispatch, four UI
languages, existing performance/localization checks, and live play/pause and
region feedback in both themes. IPC tests do not access the user's desktop or
perform downloads/inference. The production binary disables the test harness.

HY-MT3 metadata, license paths, SHA256 values and GGUF architecture headers have
been checked against official repositories. Full-weight HY-MT3 CPU/GPU inference
has not been validated. Verify a small model on the chosen GPU before declaring
the next version stable. No 7B CPU loading is used for testing on this machine.
The 30B-A3B `hy_v3` architecture requires a newer backend adaptation; it remains
unavailable in this preview.

The preview executable is staged separately. The running application, installed
models and GitHub release are unchanged. Do not publish this local preview as
v0.1.0-rc.1 or include personal data / model weights in a public release package.


## Popup interaction refinements

Regular popup toolbars keep the visible left controls and window buttons on the
first row. Right-side tools move individually to a second row as space shrinks;
the native minimum width follows the actual left controls instead of a fixed
480 px limit. Immersive mode retains its separate compact layout.

Each popup style now has an independent **Show window shadow** switch. This
controls the system shadow directly, including zero shadow when disabled, and
is carried by named preset save/import/export. Regular notices last five seconds,
errors eight seconds; both have a close button and pause expiry while hovered
or keyboard-focused. Loading notices remain until completion or dismissal.

An empty translator opened through popup settings participates in shortcut
reuse when the corresponding reuse setting is enabled. Reuse never crosses into
OCR-only/live popup types. Advanced and Live settings expose the same live-window
reuse value, including detached settings page synchronization. Empty text panes
show OCR/translation progress placeholders without overwriting existing text.

Verification: 82 native tests; responsive popup regression checks; toolbar,
preset, live-control, performance and four-language UI suites. System shadow
rendering and native resizing were not exercised on the user's desktop in this
iteration. The test binary uses mocked desktop IPC.


## Style-save choices and popup shortcuts

Modified named presets now prompt before settings are saved. The three actions
are **Update preset only**, **Update preset and apply**, and **Apply current style
only**. Hover descriptions spell out what each saves. The first action leaves
active styles and other settings unchanged; the last leaves named presets
unchanged and selects the current custom preset. X/Esc returns to editing.
Custom-preset edits save without this confirmation. Saving a preset followed by
a settings failure reports the partial result and keeps the draft available.

Ctrl+wheel changes text zoom by ten percentage points, within 10–200%, while the
popup has focus. It also works in immersive mode. Background popups do not
intercept the wheel, and other application pages retain their default behavior.
Rapid wheel events are coalesced and pending zoom stops on focus loss.

All entry pages share rounded, theme-aware hover hints. They suppress native
browser title bubbles while hovered, retain accessible descriptions, clamp to
the viewport, and render inside modal dialogs when needed. Text is localized
without translating user-owned preset names. Pointer/keyboard focus and Escape
are supported; there is no continuous tooltip polling.

Headless checks cover all three save actions, cancellation, failure recovery,
detached settings, four-language labels, themed modal tooltips and focus-only
Ctrl+wheel. This iteration does not operate or restart the user's desktop app.


## Windows startup folder

Windows no longer registers the autostart plugin or creates/updates Run registry
values. Explicitly saving the startup setting creates or removes **PaperBridge.lnk**
in the current user's `FOLDERID_Startup` folder. The link targets the running EXE,
sets its working directory and icon, and passes `--startup`, retaining the existing
start-minimized preference. Re-saving an enabled setting repairs the target after
moving the portable application. No all-users Startup shortcut is created.

Legacy Run values are checked only under this app's known names in HKCU/HKLM.
Only commands matching our executable in the same installation folder and the
exact `--startup` argument can be deleted. No other Run value or StartupApproved
record is changed; no Run value is created. A protected legacy system-wide entry
reports the permissions failure instead of requesting elevation. Existing unrelated
startup files are preserved; a cleanup failure restores our prior shortcut.
Other platforms retain their existing launch-agent/autostart backend.

85 native tests pass, including real Shell Link roundtrips with Unicode/spaces,
idempotence, target updates, removal, ownership and rollback in isolated temporary
directories. Migration ownership rules are tested without writing the registry.
No actual user Startup directory, registry entry or running app was changed during
verification. Four-language UI/performance checks pass as well.

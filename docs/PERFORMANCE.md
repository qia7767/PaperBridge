# Responsiveness review · 2026-12-01

The following changes remove repeated work rather than changing translation
quality or silently selecting a smaller model:

- Concurrent settings reads in one webview share an in-flight request, with
  independent result objects and event invalidation. The native cache uses file
  path, size and modification time; saving or externally replacing settings
  invalidates the result.
- Reapplying the same interface language no longer relocalizes the entire DOM.
  Mutation batches drop redundant descendants. Unchanged native theme, toolbar
  and popup skin configuration avoid repeated layout work.
- The toolbar editor is built when its settings page is visited. Its three
  profiles and drafts remain independent.
- Termbase filtering/pagination run on a background worker. Only the current
  page (5–100 rows) is serialized to the webview. Preferences use an immutable
  shared snapshot instead of cloning the term store. Search results reject late
  responses from older requests.
- New history entries append to JSONL instead of rewriting all previous entries.
  Existing JSON history is still readable and is left intact. The journal reader
  streams records; only the selected page is retained. Interrupted final writes
  are repaired before appending. Explicit export still reads the full history.
- Waiting real-time sessions no longer reread configuration every polling tick.
  Region capture uses the backend's region API and avoids a full-screen capture
  followed by a second crop allocation.
- Live translation sessions are independent per window; the global capture command targets the last-used session or all sessions without blocking the UI. Re-selecting a reused region invalidates late work while keeping its window and controls.
- Download controls/state reads, background-download notifications and resetting
  saved window geometry dispatch blocking work away from the UI command thread.
  Model/network/OCR/document work remains on background workers/processes.
- Development fixture commands and environment-triggered desktop probes are
  excluded from public builds. The packager rejects a test-harness executable.

Verification: 77 native unit tests, 9 Python download/control tests, isolated
loopback context/history/directory integration, and 69 localized headless UI
states passed. Additional UI checks covered lazy rendering, shared reads, paged
IPC, detached settings, independent profile widths and immersive layouts.
The isolated cache fixture performed 1,000 settings reads with zero physical
JSON reads after warm-up, and detected an external settings change.

Limits: paging still filters the term snapshot and scans the history journal;
legacy JSON history still needs parsing. These operations run in the background
but are not constant-time database queries. A later SQLite migration may help
very large collections. Background loading also cannot remove GPU/RAM pressure
from a model that barely fits the machine. No 7B CPU loading or desktop operation
was performed for this review; GPU and real capture behavior need hardware testing.

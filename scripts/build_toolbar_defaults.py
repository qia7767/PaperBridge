"""Regenerate the shared toolbar defaults consumed by the web UI and Rust core."""
from pathlib import Path
import json
root = Path(__file__).resolve().parents[1]
value = json.loads((root / "web/toolbar-defaults.json").read_text(encoding="utf-8"))
(root / "web/toolbar-defaults.js").write_text("// Generated from toolbar-defaults.json.\nwindow.PAPERBRIDGE_TOOLBAR_DEFAULTS=" + json.dumps(value, ensure_ascii=False, indent=2) + ";\n", encoding="utf-8")

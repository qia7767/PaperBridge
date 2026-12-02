# Attribution

PaperBridge / 研译 is maintained by qia7767: https://github.com/qia7767/

This desktop application was developed with reference to, and adaptations from,
ClicknTranslate by jabrailkhalil and its contributors:
https://github.com/jabrailkhalil/clickntranslate

The original project's GNU General Public License version 3 is preserved in
`LICENSE`. PaperBridge replaces the original Qt interface with a Tauri webview
interface and an independent desktop core. The Python inference runtime remains
part of the corresponding source provided in `engine/`.

Flag artwork in `web/flags/` is from flag-icons by Panayiotis Lipiridis and
contributors, under the MIT license reproduced in `web/flags/LICENSE`.

External engines, model weights and bundled dependencies retain their own
copyright and license notices. See `docs/THIRD_PARTY_NOTICES.md`. This notice
does not grant rights to redistribute a model contrary to its original terms.

The Standard document runtime also includes AGPL-3.0-covered PyMuPDF/MuPDF
components. The full AGPL text and runtime licensing explanation are in
`engine/LICENSE-AGPL-3.0.txt` and `engine/NOTICE.md`. Original GPLv3 licensing
and individual dependency licenses are preserved. Corresponding sources and
build instructions accompany the same public Release.

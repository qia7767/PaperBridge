# Runtime licensing

PaperBridge's own source retains the GPL version 3 license in the repository
root. The frozen document runtime uses PyMuPDF, MuPDF, PyMuPDF Layout and
PyMuPDF4LLM under the GNU AGPL version 3; its full text is in
`LICENSE-AGPL-3.0.txt`. GPLv3 section 13 permits combination with AGPLv3 code.
The AGPL requirements apply to the AGPL-covered portions of that combination.
Do not represent the Standard bundle as wholly MIT/BSD/Apache software.

Every dependency keeps its original copyright and license. The Standard
archive includes `licenses/runtime/inventory.json`, original notices for its
Python packages and native libraries, model provenance, and `SOURCES.txt`.
Matching runtime source archives are supplied beside the application source
in the same GitHub Release. See `docs/RUNTIME_BUILD.md` for exact versions and
build instructions. No commercial PyMuPDF entitlement is claimed.

HY-MT weights and optional engines downloaded after installation are separate
components governed by their upstream terms. They are not licensed by this
notice and are not included in the default release archive.

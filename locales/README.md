# Interface languages

The application supports `zh` (Simplified Chinese), `zht` (Traditional Chinese),
`en` (English), and `ja` (Japanese). Select a language in Settings → General →
Interface language. The choice is saved with the portable application settings
and applied to open windows, native titles, file dialogs, and the tray menu.
Translation directions and model languages are independent of this preference.

`messages.tsv` is the reviewed UTF-8 source catalogue. Each row has four
tab-separated columns: Simplified Chinese source, English, Traditional Chinese,
Japanese. Numbered placeholders such as `{0}` must be preserved in every column.
For labels with different meanings in different contexts, use `data-i18n-key` on
the owning element (for example, the Translation category versus Translate).

After changing a translation, regenerate the bundled catalogues before building:

```powershell
python scripts/build_locales.py
```

The script requires only Python's standard library and checks empty values,
duplicate keys, and placeholder consistency. Both generated files are committed
with the source: `web/messages.js` serves the webviews and `web/messages.json`
serves native Rust windows and menus. No translation service or extra download
is used for the interface.

`web/i18n.js` updates application-owned labels and tooltips without reloading the
page. Editable values, source/translated content, preset names, credentials, and
document text must not be passed through interface translation. Use
`data-i18n-ignore` for elements containing raw user data, or insert user content
as a placeholder argument to a catalogue message. New windows load the saved
preference; open windows subscribe to `interface-language-changed`.

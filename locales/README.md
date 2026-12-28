# Translations / Traduzioni

Interface texts of KiCad 3Dxplorer, one folder per language, in the
[Fluent](https://projectfluent.org/) format (`.ftl`):

| Folder | Language   |
|--------|------------|
| `en`   | English (main language, fallback for missing texts) |
| `it`   | Italiano   |
| `fr`   | Français   |
| `es`   | Español    |
| `pt`   | Português  |
| `de`   | Deutsch    |

Each line is `key = text`. Keep the key on the left as it is and translate
only the text on the right; `{ $name }` marks a value the program fills in
(a file name, a number…) and must stay as written.

## How the language is chosen

- By default the program follows the language of the operating system
  (English when the system language is not one of the above).
- The person can pick a language by hand in **Appearance → Language**; the
  choice is remembered in `%APPDATA%\KiCad 3Dxplorer\settings.ini`.
- `--lang xx` on the command line forces a language for one run.

## Changing a translation without rebuilding

The files are built into the program. A `locales` folder placed **next to the
program** (same layout: `locales/<code>/main.ftl`) takes their place at the
next start, so a text can be corrected by editing that copy.

## Adding a language

Copy `en/main.ftl` to a new folder named with the language code, translate
it, then add the code and the language's own name to `LANGUAGES` and the file
to `BUILT_IN` in `src/i18n.rs`.

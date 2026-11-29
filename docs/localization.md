# Localization (interface language)

Portmanteau's menus, buttons, headings and messages can be shown in other languages. Languages are plain JSON files, so anyone can add or correct one without touching the program. What is translated is the **interface**. A writer's own text, project data and every export are never translated.

## For writers: using a language

**Settings > Preferences > Interface language.** Pick one from the list. **Import…** adds a language file someone sent you. **Export template…** saves an empty file you can translate. Anything not yet translated stays in English, so a half-finished language is perfectly usable.

Language files live in a `languages` folder beside the app's settings (`~/.config/portmanteau/languages` on Linux; the exact location is shown on the Settings page).

## For translators: making or fixing a language

1. In Settings, press **Export template…**. (Or copy `assets/languages/template.json` from the source.) The sample welcome project has its own template: **Export welcome template…**, below.
2. Edit it in any text editor:
   ```json
   {
     "code": "fr",
     "name": "Français",
     "strings": {
       "File": "Fichier",
       "{count} words in the project": "{count} mots dans le projet"
     }
   }
   ```
   - `code`: letters, digits, `-` or `_` (for example `fr`, `pt-BR`). It is also the file name (`fr.json`).
   - `name`: the language written in itself. It is what the picker shows.
   - `strings`: each **English text** (the key, exactly as it appears in the template) and its translation. Leave a translation as `""` (or delete the line) to keep the English.
   - **In the template** each entry is an object, so the meaning travels with the text: `"Draft": { "translation": "", "context": "A document status…", "used_in": "inspector.rs" }`. Type your translation into `"translation"`; `context` says what the text is for (read it for short ones: "Label" or "Action" mean something specific here) and `used_in` names the source file. You may leave `context` and `used_in` in, delete them, or simplify the whole entry to `"Draft": "Borrador"`; all forms load.
   - `{placeholders}` such as `{count}` or `{title}` must be kept, exactly, in the translation. They are replaced by the program. You can move them wherever the grammar needs.
3. Put the file in the `languages` folder (or use **Import…**) and choose it in Settings.

A file whose `code` matches a built-in language (for example `fr`) **replaces** that language, which is how you correct a built-in translation without rebuilding the app. English is built in and cannot be replaced. Files that cannot be read are skipped, and the Settings page says why.

To contribute a language to the program itself, add `assets/languages/<code>.json` (French and Spanish are built in; both are machine translations awaiting native review) and list it in `BUILTIN` in `src/i18n.rs`.

### Limits to know about

- **Fonts.** The app bundles Latin fonts (plus a symbol font). Languages written in other scripts (Chinese, Japanese, Korean, Arabic, Hebrew, Hindi…) need glyphs the app does not ship yet, so they would show empty boxes. Right-to-left layout is not supported.
- **Not translated:** your text and notes, names you type (labels, tags, characters), file formats, dates, and the Command desk's technical commands. Document status names and labels (Draft, Revised, Opening…) are translated for display only; the saved value stays English so projects stay compatible between languages.
- **Plurals.** Texts carry a `{count}` and are not pluralised; word them so they read well for any number (the French file uses forms like "ajouté(s)").

## For developers: adding text to the program

Write every user-visible English text through `tr`:

```rust
use crate::i18n::{tr, trf};

ui.button(tr("Save checkpoint"));
RichText::new(trf("{count} words in the project", &[("count", n.to_string())]));
```

- `tr("literal")` returns the active language's text for that English text (or the English). It returns `&'static str`, so it can be passed anywhere a `&str` is.
- `trf("template {name}", &[("name", value)])` translates a text with placeholders and fills them in. Never build a sentence with `format!` and translate the pieces; translate the whole sentence with placeholders.
- `tr_dyn(&string)` is for text that is not a literal (a value from data). Prefer listing the literals with `tr(..)` next to it so the template picks them up; see the status dropdown in `src/ui/inspector.rs`.
- The English text is the key. **Changing an English text changes its key**, so translations of the old wording stop applying until the language files are updated. Rewording is therefore a localisation decision, not just a copy edit.
- `template.json` is **generated**: a test rebuilds it from the source (the list of texts and the files using them) plus the hand-written notes in `assets/languages/context.json`, which is the only place to edit notes. The built-in files (`fr.json`, `es.json`) are plain `"English": "translation"` pairs and carry no notes, because notes describe the English source. A new translator copies the template and fills in `translation`; nothing has to be removed (`context` and `used_in` are ignored on loading).

To correct or finish an existing language, choose it in Settings and press **Export this language…**: it saves the template with that language's current translations filled in, so the English, the translation and the notes are all in one file. Fix what is wrong and **Import…** it (same code, so it replaces the built-in); then send the file back to be added to the program.

Context notes live in `assets/languages/context.json` (English text → note). A test requires a note for every single-word text, and rejects notes for texts that no longer exist; longer texts are usually self-explanatory, but add a note when they are not. After adding or changing texts run
  ```sh
  UPDATE_LANGUAGE_TEMPLATE=1 cargo test the_template
  cargo test
  ```
  (twice: the first run rewrites `assets/languages/template.json`, which is compiled in). The tests fail when the template is out of date, and when a built-in translation has a key that no longer exists or has lost a `{placeholder}`.
- Run the app in a language for a screenshot with `PORTMANTEAU_LANG=fr` (together with `--screenshot`). Screenshot runs never write the user's settings.

## How it works

`src/i18n.rs` holds the active language as a map from English text to translation. `Language` is read from JSON (`from_json` validates the code and name and ignores empty translations). `src/i18n/files.rs` finds language files in the `languages` folder, mirroring the themes folder. The choice is stored in `AppSettings.interface_language`. Translations are interned once for the life of the program so `tr` can hand out `&'static str` without allocating on every frame.

## Status

First pass: menus, rail, page headings, Settings, Compile, the inspector, the binder and most buttons and messages are wrapped. The built-in French translation is a first draft written by an AI assistant and needs a native speaker's review. Some dynamic messages (for example error text built from system errors) are still English-only.

## The welcome project and the first launch

The sample welcome project is not part of the interface template. Its text lives
in `assets/welcome/`: `en.json` is the source (every text has a stable **id**, the
English and a note for the translator; the project is built in
`portmanteau_core::sample::welcome_with`, which asks for each text by id), and
`fr.json` / `es.json` carry the built-in translations. `template.json` there is
generated from `en.json` (`UPDATE_LANGUAGE_TEMPLATE=1 cargo test the_welcome_template`).
Because texts are keyed by id and not by their English, rewording the English
never loses a translation.

A translated welcome file is a language file with a `"welcome"` object instead
of `"strings"`: `{ "code": "fr", "name": "Français", "welcome": { "project.title": "…" } }`.
**Export welcome template…** (and **Export this welcome text…** for a language
that is already translated) in Settings saves one; **Import…** adds it. A language
file may also carry both `"strings"` and `"welcome"`, and two files with the same
code (one of each kind) are merged. Anything left out stays English. When the
language is changed while the welcome project is still untouched, it is rebuilt
in the new language. To change the welcome project's text, edit `en.json` (keep
the ids) and update the translations; tests check that every built-in language
has every id and no stale ones.

On the very first launch the app reads the system language (`sys-locale`; the
browser's language on the web) and uses the closest language it has (`fr-CA`
finds `fr`). If the system language is not available, or cannot be read, a small
"Choose your language" window asks instead. `PORTMANTEAU_LANGUAGE_PICKER=1` shows
that window in a screenshot.

## Spelling dictionaries

Choosing French or Spanish as the interface language also switches the spelling
dictionary (`spellcheck::for_interface`); English keeps the English variant the
writer chose; a new install defaults to Canadian English (`en_CA`,
`spellcheck::DEFAULT_LANGUAGE`). Dictionaries are Hunspell files in `assets/dict/` (en_CA, en_US, en_GB,
fr_FR, es_ES), compiled in. The Spelling language setting can still be changed
separately afterwards. A new interface language with no dictionary leaves the
spelling language alone.

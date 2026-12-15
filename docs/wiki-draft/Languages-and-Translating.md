# Languages and translating

Portmanteau's menus, buttons and messages, and the sample welcome project, can be shown in other languages. **French** and **Spanish** are built in. Anyone can add or correct a language with a plain text file; no programming is needed.

Only the **interface** is translated. Your own writing, your project data and every export are never translated.

> The built-in French and Spanish are machine translations and need a native speaker's review. Corrections are very welcome (see below).

## Using a language

- **First launch.** Portmanteau reads your computer's language (or your browser's, in the web version) and uses the closest language it has, so French Canadian finds French. If your language isn't available, a small **Choose your language** window asks instead. You only see it once.
- **Any time later.** Settings › Preferences › **Interface language**. The change applies immediately.
- **The welcome project** is translated too. If you change language while it is still untouched, it is rebuilt in the new language.
- **Spelling.** Choosing French or Spanish also switches the spelling dictionary to match. English keeps whichever English you already use (Canada, US or UK); a new install starts with Canadian English. You can still change **Spelling language** separately afterwards.

Anything not yet translated stays in English, so a half-finished language is perfectly usable.

## Adding a new language

1. In Settings › Preferences, press **Export template…** and save the file. It lists every text in the app.
2. Rename it (for example `de.json`). Inside, change `"code"` to a short code like `de` (or `pt-BR`) and `"name"` to the language written in itself, for example `"Deutsch"`.
3. For each entry, type your translation into `"translation"`:
   ```json
   "Draft": {
     "translation": "Entwurf",
     "context": "A document status: a first rough version…",
     "used_in": "inspector.rs"
   }
   ```
   `context` explains what the English text is for (read it for short ones: "Label" or "Action" mean something specific here). `used_in` names the part of the program that shows it. Leave both as they are; they are ignored when the file loads. Entries you leave empty stay in English.
4. Keep `{placeholders}` such as `{count}` or `{title}` exactly as they are; the program fills them in. You can move them wherever your grammar needs.
5. The sample welcome project has its own, smaller file. Press **Export welcome template…**, translate it the same way (each entry has the English, a note saying where it appears, and an empty `"translation"`), and give it the same `"code"` as your language. It is a few dozen paragraphs of ordinary writing, so you can translate it freely rather than word for word.
6. Press **Import…** in Settings for each file (the language, and the welcome text if you made one), then pick the language in the list. You can edit the files and import them again to see changes.

## Correcting an existing language

Choose the language in Settings, then press **Export this language…**. You get the same kind of file with every current translation filled in, next to the English and its notes. Fix what is wrong and **Import…** it. The welcome project's text is separate: **Export this welcome text…** gives you that language's welcome file the same way. A file with the same code as a built-in language replaces it, so you see your corrections at once.

## Where language files live

Imported files are copied into a `languages` folder beside the app's settings file. The exact path is shown under the language list in Settings, and you can also drop files in by hand. A file that can't be read is skipped, and Settings says why.

## Sharing your translation

Please send it back so everyone can use it: open a pull request adding the file to `assets/languages/` on [GitHub](https://github.com/davidroberthoare/portmanteau), or open an issue and attach it. See the full guide for developers and translators: [Internationalization documentation](https://github.com/davidroberthoare/portmanteau/blob/master/docs/localization.md).

## Limits

- The bundled fonts cover Latin scripts only. Languages written in other scripts (Chinese, Arabic, Cyrillic and so on) would show empty boxes for now, and right-to-left layout isn't supported.
- A few technical messages are still English-only.

## Examples

The interface in French and in Spanish (the project's own text stays as written):

![French](images/lang-fr-write.png)

![Spanish corkboard](images/lang-es-corkboard.png)

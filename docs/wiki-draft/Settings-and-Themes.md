# Settings and themes

Open Settings with the cog at the bottom of the rail. It has three tabs.

## Preferences

![Preferences](images/view-settings-0.png)

- **Writing**: spell-checking on or off.
- **Software updates**: check for updates automatically (at most once a day, at startup), or press **Check now**. The check only asks GitHub for the newest version number; nothing about you or your projects is sent. When a new version is out you can install it from the update panel.
- **Interface text size**: Standard, Large or Larger. This scales the app's own text, not your manuscript.
- **Interface language**: the language of menus and messages; also **Import…**, **Export template…** and **Export this language…** for translators. See [Languages and translating](Languages-and-Translating).
- **Spelling language**: which dictionary to use. New installs start with **English (Canada)** (the other choices are English (US), English (UK), French and Spanish). Choosing French or Spanish as the interface language switches this to match.
- **Workspace**: show or hide the binder and inspector in Write.

## Display

![Display](images/view-settings-1.png)

The **Writing styles** the new projects start from, next to a live preview of how a manuscript looks. Pick the kind of manuscript (novel, film, TV, stage) and a style, and set its look. For each style you also choose:

- **Enter →**: which style the next paragraph gets when you press Enter (or *Repeat current*);
- **All caps**, **Bold**, **Italic**, **Underline**, **Strikethrough**: the style's text look, in the editor, the preview and every export;
- for the script formats, the **page margins**.

The **Editing** switch at the top of Display chooses between the new-project defaults and **This project** (the open project's own styles, including ones imported with a Word file).

The Compile screen has its own settings for each output format and does not use *Enter →* from here. **Reset defaults** restores every style, in every kind of manuscript, to the industry standard. See [Styles and formats](Styles-and-Formats).

## Appearance: themes

![Appearance](images/view-settings-2.png)

Themes change how the **app** looks, never your exports.

- Pick one from the dropdown. Built-ins: **Light, Dark, Colourful, Monochrome, Cobalt, Solarized Light, Solarized Dark, Nord, Dracula, One Dark** and **Monokai**.
- **Duplicate** makes an editable copy of the selected theme. Built-in themes are read-only; your copies can be recoloured freely.
- In the editor, every colour has a short description of where it is used, and the **preview** on the right updates as you change it.
- The **Global** sliders at the top (hue, saturation, lightness) shift every colour at once. They start at zero each time; only the resulting colours are kept.
- Themes also colour parts of the page you write on: chapter headings, scene headings, character names, links, find highlights and the page itself.

### Sharing a theme

- **Export…** saves the theme as a small `.json` file you can send to someone.
- **Import…** adds a theme file from someone else.
- Your themes are just files in a `themes` folder beside the app's settings (the folder's location is shown on the Appearance tab), so you can also copy a file in by hand. A file that can't be read is skipped, and the Appearance tab says why.

### Making a theme file by hand

A theme file looks like this. Any colour you leave out takes the Light theme's value.

```json
{
  "name": "My theme",
  "colors": {
    "bg": "#f4f5f6",
    "panel": "#f8f8f9",
    "text": "#282b30",
    "accent": "#366862"
  }
}
```

The colour names (such as `bg`, `panel`, `raised`, `hover`, `border`, `text`, `muted`, `accent`, `accent_soft`, `on_accent`, `folder`, `success`, `info`, `danger`, `special`, `warning`, `paper`, `paper_text`, `heading`, `scene_heading`, `character`, `find_match`, `find_current`) are listed, with descriptions, in the editor. Colours are `#rrggbb`, or `#rrggbbaa` when you want transparency (used by the find highlights).

## Theme gallery

The same chapter of the sample project *The Salt Road* in a few of the built-in themes:

![Dark](images/theme-dark.png)

![Nord](images/theme-nord.png)

![Dracula](images/theme-dracula.png)

![Solarized light](images/theme-solarized-light.png)

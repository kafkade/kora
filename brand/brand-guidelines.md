# kora brand

These are kora's name, mark and icons: the listening fold, paper on deep teal,
holding the ember. The files are generated: kafkade draws them in its own brand
repository and copies them in here. Don't edit them in this repository; CI
checks every file against [SHA256SUMS](SHA256SUMS), so a hand edit fails the
build. To suggest a change to the mark, open an issue.

## Files

| Path | Contents |
| --- | --- |
| `assets/kora-icon-{light,dark,tinted}.svg` | Rounded icon for documents and websites |
| `assets/kora-icon-dimensional.svg` | Dimensional icon, for marketing only |
| `assets/kora-glyph.svg` | One-colour glyph on a transparent ground |
| `assets/kora-wordmark.svg` | Outlined wordmark |
| `assets/kora-lockup-horizontal-{paper,night,teal}.svg` | Horizontal lockup with **by kafkade** |
| `assets/kora-lockup-stacked-{paper,night}.svg` | Stacked lockup with **by kafkade** |
| `assets/app-icon/kora-appicon-{light,dark,tinted}-1024.{svg,png}` | Full-bleed 1024 px Apple app icon masters, square, with no rounded corners |
| `assets/app-icon/layers/{page,shape,dot}.svg` | The icon's foreground layers, back to front, for Icon Composer |
| `social/banner-github-1280x640.{svg,png}` | The repository's social preview image |
| `SHA256SUMS` | The hash of every file above |

The Apple apps copy the PNG masters into their asset catalog with
`python3 scripts/apple.py icons`.

## Using the logo

- Always write **kora** in lowercase, in the app name and the wordmark.
- Use the files as they are. Don't recolour, stretch, rotate, outline or crop
  the mark, or add shadows, gradients or other effects.
- Don't redraw the wordmark, change its typeface or capitalise it.
- Don't move the ember, fill the gap around it, or add to the mark.
- Keep one ember's width of clear space around a lockup. At small sizes use the
  glyph or icon, not the wordmark.
- Don't use the mark as a control (such as a play button), or in a way that
  suggests kafkade made, checked or endorses something it didn't.

The name and logos aren't covered by the code's licence; the
[names policy](../TRADEMARKS.md) says how they may be used.

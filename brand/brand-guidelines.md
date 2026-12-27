# kora brand guidelines

kora is a listener-owned podcast app for iPhone and Mac, **by kafkade**.
The approved identity is the **listening fold**: paper on deep teal, holding
the family ember, with a tinted page turning behind it. Open [preview.html](preview.html) to see the generated assets.

## Name and meaning

The name comes from the [West African kora](https://www.metmuseum.org/art/collection/search/501115),
an instrument associated with musicians and storytellers. The earlier terminal
project already used that name; the podcast app retains its connection to
listening and stories, rather than the old player's multi-source feature set.

The mark is a listening curve opening into a fold, with an ember for the voice
at its centre: **a voice held within an unfolding story**. It suggests listening
and storytelling without depicting the instrument or borrowing cultural ornament.
This is the identity's interpretation, not a claim that the glyph is a literal ear.

Always write **kora** in lowercase, including the app name and wordmark.
Use **by kafkade**, in IBM Plex Mono, for the endorsement.

## The mark

One contour, a tinted page behind it, and one circular ember on the shared 1024-unit superellipse tile:

- The selected C silhouette keeps its curved opening and tapered lower fold.
- **The page behind** is the same contour turned **13°** about the fold's foot,
  `(499, 846)`. Solid is now; a tint is what came before, what comes next, or the
  surface underneath. Here it is what comes next: more of the story behind the
  voice you are hearing. It is the glyph colour at **52 %** opacity, so every
  appearance stays one ink, and the fold masks it, so the overlap never darkens.
- Ember centre `(398, 510)`, radius **102**. Fold and ember moved 42 units left
  together to make room for the page; their shapes are unchanged.
- The supporting shape reaches radius **154** around the ember.
- A radius-**122** mask leaves **20 units of genuine transparent clearance**.
  Never paint that gap in a background colour.
- Keep this geometry in light, dark, tinted, monochrome and layer exports.
  Do not simplify the fold into a map pin, add a play triangle or move the dot. Do not add a second page, draw the page
  at full strength or bring it in front of the fold.

The source is [build.py](build.py); never edit generated SVGs by hand.
The approved paper/control from round five matches the refined C from round four.
[Concept history](https://github.com/kafkade/brand/tree/main/explorations/kora)
retains the image-generated direction studies and exact-vector refinements.
**A remains an unassigned reserve concept**, not a second kora identity.

## Colour

| Colour | Hex | Role |
| --- | --- | --- |
| Deep teal | `#1C6C66` | Tile; kora's own colour (Flexoki cyan-700) |
| Paper | `#FFFCF0` | Main shape on teal; light ground |
| Ember | `#AF3029` | The dot in light appearance |
| Light teal | `#3AA99F` | Main shape in dark appearance |
| Bright ember | `#D14D41` | Dot in dark appearance |
| Night | `#1C1B1A` | Dark tile |

Paper on teal is **6.0 : 1**; light teal on night is **6.0 : 1**.
The page tint is **2.8 : 1** on teal, **2.6 : 1** on night and **3.0 : 1** in
the tinted appearance.
Ember against paper is **6.2 : 1**, but against teal only **1.0 : 1**, so
the light appearance keeps its supporting shape and clearance.
Measurements use the shared
[colour registry tool](https://github.com/kafkade/brand/blob/main/tools/contrast.py);
the [registry](https://github.com/kafkade/brand/blob/main/docs/colour-registry.md)
owns the assignment. kora took deep teal from toku on 2026-12-16, when toku moved
to havana leather; its burnt umber `#63281A` would have sat next to toku's havana.

The owner's choice supersedes purple, orange, petrol and coloured-shape trials.
Do not treat passing contrast figures as proof of perceived colour separation.
Tinted uses a neutral shape and a brighter dot; it is not a second brand palette.

## Type and usage

Space Grotesk SemiBold 600, tracking -0.02em, is the outlined wordmark.
Display uses Space Grotesk, body IBM Plex Sans, labels and endorsement IBM Plex Mono.
Native application interfaces use system type, not these brand fonts.

Keep one dot diameter clear around lockups. At very small sizes use the glyph,
not the wordmark or endorsement. Review the native-size 29/16 px samples before
using an icon in a small control; the mark is not a playback or location control.
Do not rotate, stretch, outline or add effects to the flat master.

## Assets

| Use | Path |
| --- | --- |
| Rounded icon for documents and websites | `assets/kora-icon-{light,dark,tinted}.svg` |
| Optional dimensional marketing treatment | `assets/kora-icon-dimensional.svg` |
| Transparent one-colour glyph | `assets/kora-glyph.svg` |
| Outlined wordmark | `assets/kora-wordmark.svg` |
| Horizontal and stacked endorsed lockups | `assets/kora-lockup-*.svg` |
| Full-bleed Apple sources | `assets/app-icon/kora-appicon-{light,dark,tinted}-1024.{svg,png}` |
| Icon Composer input layers | `assets/app-icon/layers/{page,shape,dot}.svg` |
| GitHub social image | `social/banner-github-1280x640.{svg,png}` |
| Raster derivation hashes and renderer | [raster-provenance.json](raster-provenance.json) |

Apple masters are opaque 1024 by 1024 **squares with no rounded corners**.
The operating system supplies the mask and effects. The dimensional treatment is
for marketing only, not a baked-in Apple master. Icon Composer inputs are
transparent foreground layers, stacked `page`, `shape`, `dot` from back to front;
configure the background and appearance colours in the future Apple project. The
page is drawn as an opaque tint (`#92B7AE`) so the layers stack cleanly; in dark,
recolour it `#2C655F` and the shape `#3AA99F`. A layer export is not an integrated `.icon` bundle.

## Regenerating

With Python 3.11+ and `rsvg-convert` (librsvg), from the repository root:

```sh
python3 -m venv /tmp/kora-brand
/tmp/kora-brand/bin/pip install -r brand/requirements.txt
/tmp/kora-brand/bin/python brand/build.py
/tmp/kora-brand/bin/python -m unittest discover -s brand
```

The shared generator is pinned by commit in [requirements.txt](requirements.txt).
`build.py` owns SVGs, PNG exports, copied fonts, the self-contained preview and
raster provenance. Its small preview adapter keeps flat Apple masters explicit
and refreshes the download list after PNG generation. Two clean runs must produce
identical outputs. The generator and renderer versions are recorded or pinned;
a renderer change may change raster hashes without changing the vector mark.

## Rollout and licensing

These are approved local brand assets, **not an available Apple app**.
Apple-target integration, asset-catalog/Icon Composer validation and the social
image upload remain tracked by [#87](https://github.com/kafkade/kora/issues/87).
No app website or public-site product entry is created by generating this package.

The code is licensed AGPL-3.0-only. The kora name, mark, wordmark, lockups and
app icon aren't part of that licence: they identify kafkade's app, and the
[names policy](../TRADEMARKS.md) says how they may be used. Canonical font copies
retain their SIL Open Font License files in `fonts/`. Shared family rules live in
[kafkade/brand](https://github.com/kafkade/brand/blob/main/docs/app-system.md).

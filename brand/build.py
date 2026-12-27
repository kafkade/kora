#!/usr/bin/env python3
"""Build the approved kora identity; see brand-guidelines.md for regeneration."""

import hashlib
import itertools
import json
from pathlib import Path
import subprocess

from kafkade_brand import App, C, TILE, _page, build

ROOT = Path(__file__).resolve().parent
TEAL, LIGHT_TEAL = "#1C6C66", "#3AA99F"
DOT_X, DOT_Y = 398, 510
DOT_RADIUS, CUTOUT_RADIUS, SEAT_RADIUS = 102, 122, 154
TRANSFORM = (2.28, 0, 0, 2.28, -2369, -107)
# The page behind: the same contour swung about the fold's foot, in the glyph colour at TINT.
PAGE_ANGLE, PAGE_HINGE = 13, (499, 846)
TINT = 0.52
PAGE_TINT = "#92B7AE"  # paper at TINT over deep teal, drawn opaque for the Icon Composer layer
OUTER = (
    "M1296 138 C1325 121 1348 122 1350 151 L1350 320 "
    "C1350 356 1337 377 1305 396 L1262 418 "
    "C1252 424 1246 418 1245 407 C1240 363 1211 348 1179 330 "
    "C1154 316 1140 295 1141 270 C1142 243 1153 222 1175 207 Z"
)
INNER = (
    "M1262 383 C1255 355 1246 343 1223 330 L1191 311 "
    "C1171 300 1162 287 1164 267 C1166 242 1183 221 1208 220 "
    "C1243 219 1263 243 1263 277 L1263 340 C1263 359 1263 371 1262 383 Z"
)
_ids = itertools.count(1)


def matrix():
    return "matrix(" + " ".join(map(str, TRANSFORM)) + ")"


def page_path(opacity=1.0):
    x, y = PAGE_HINGE
    return (
        f'<path d="{OUTER}" transform="rotate({PAGE_ANGLE} {x} {y}) {matrix()}" '
        f'fill="white" fill-opacity="{opacity}"/>'
    )


def shape(ink, ink_opacity=1.0, page=True):
    """The fold, with the page behind it. One ink painted once through one mask: the page is
    partly open, the fold fully open over it, so the overlap never darkens."""
    number = next(_ids)
    outline, mask = f"kora-outline-{number}", f"kora-ink-{number}"
    transform = matrix()
    return (
        f'<defs><clipPath id="{outline}"><path d="{OUTER}" transform="{transform}"/></clipPath>'
        f'<mask id="{mask}" maskUnits="userSpaceOnUse" x="0" y="0" width="1024" height="1024" '
        'style="mask-type:luminance">'
        + (page_path(TINT) if page else "") +
        f'<path d="{OUTER} {INNER}" transform="{transform}" fill="white" fill-rule="evenodd"/>'
        f'<circle cx="{DOT_X}" cy="{DOT_Y}" r="{SEAT_RADIUS}" fill="white" '
        f'clip-path="url(#{outline})"/>'
        f'<circle cx="{DOT_X}" cy="{DOT_Y}" r="{CUTOUT_RADIUS}" fill="black"/>'
        '</mask></defs>'
        f'<rect width="1024" height="1024" fill="{ink}" opacity="{ink_opacity}" '
        f'mask="url(#{mask})"/>'
    )


def page_layer(colour):
    """The page alone, opaque, for Icon Composer; the fold's layer sits on top of it."""
    mask = f"kora-page-{next(_ids)}"
    return (
        f'<defs><mask id="{mask}" maskUnits="userSpaceOnUse" x="0" y="0" width="1024" height="1024" '
        f'style="mask-type:luminance">{page_path()}'
        f'<circle cx="{DOT_X}" cy="{DOT_Y}" r="{CUTOUT_RADIUS}" fill="black"/></mask></defs>'
        f'<rect width="1024" height="1024" fill="{colour}" mask="url(#{mask})"/>'
    )


def point(colour, brighten=False):
    style = ' style="filter:brightness(1.12)"' if brighten else ""
    return f'<circle cx="{DOT_X}" cy="{DOT_Y}" r="{DOT_RADIUS}" fill="{colour}"{style}/>'


def glyph(ink, dot, ink_opacity=1.0, shadow=False):
    effect = ' filter="url(#lift)"' if shadow else ""
    return f'<g{effect}>' + shape(ink, ink_opacity) + point(dot) + "</g>"


def export_pngs():
    renderer = subprocess.check_output(["rsvg-convert", "--version"], text=True).splitlines()[0]
    exports = []
    sources = [
        (f"assets/app-icon/kora-appicon-{mode}-1024.svg", 1024, 1024, background)
        for mode, background in (("light", TEAL), ("dark", C["night2"]), ("tinted", "#000000"))
    ]
    sources.append(("social/banner-github-1280x640.svg", 1280, 640, C["paper"]))
    for name, width, height, background in sources:
        source = ROOT / name
        output = source.with_suffix(".png")
        subprocess.run(
            ["rsvg-convert", "-w", str(width), "-h", str(height), "-b", background,
             str(source), "-o", str(output)], check=True,
        )
        exports.append({
            "svg": name, "svg_sha256": hashlib.sha256(source.read_bytes()).hexdigest(),
            "png": output.relative_to(ROOT).as_posix(),
            "png_sha256": hashlib.sha256(output.read_bytes()).hexdigest(),
            "width": width, "height": height,
        })
    (ROOT / "raster-provenance.json").write_text(json.dumps({
        "kind": "Raster exports from the approved app-owned vector geometry",
        "renderer": renderer,
        "generator": "build.py",
        "generator_sha256": hashlib.sha256(Path(__file__).read_bytes()).hexdigest(),
        "dependency_manifest": "requirements.txt",
        "dependency_manifest_sha256": hashlib.sha256((ROOT / "requirements.txt").read_bytes()).hexdigest(),
        "concept_history": "https://github.com/kafkade/brand/tree/main/explorations/kora",
        "exports": exports,
    }, indent=2) + "\n")


def preview(app):
    # Refresh the pinned template after PNG export so the first build lists the same files.
    page = _page(app, ROOT / "assets", ROOT / "social", ROOT)
    png_links = "".join(
        f'<li><a href="{name}" download>{name}</a></li>'
        for path in sorted((ROOT / "assets").rglob("*.png"))
        for name in [path.relative_to(ROOT).as_posix()]
    )
    corrections = {
        '<ul class="dl">': '<ul class="dl">' + png_links,
        "Flat is the master and the source for every other size. The dimensional finish adds a soft top light and a short lift under the glyph, the way Apple's own icons sit on the Home Screen; use it only for the full-colour app icon.":
            "Flat is the master for Apple source images and small sizes. The optional dimensional finish is a marketing treatment only. The Apple masters remain flat; let the operating system apply its own mask and effects.",
        "<small>Home Screen · Dock · App Store</small>":
            "<small>marketing only · not an Apple master</small>",
        "Every asset on this page is a standalone SVG in <code>assets/</code>, drawn on a 1024-unit grid.":
            "Downloads include vector assets, opaque 1024 px Apple PNG masters and the GitHub social banner.",
    }
    for old, new in corrections.items():
        if page.count(old) != 1:
            raise RuntimeError("The pinned family preview changed; review its app-specific copy")
        page = page.replace(old, new)
    (ROOT / "preview.html").write_text(page)


def main():
    global _ids
    _ids = itertools.count(1)
    construction = (
        '<svg viewBox="0 0 1024 1024" role="img" aria-label="Construction of the listening fold">'
        f'<path d="{TILE}" fill="{C["paper2"]}"/>'
        + glyph(TEAL, C["ember"])
        + '</svg>'
    )
    app = App(
        name="kora", root=ROOT, glyph=glyph, tile=TEAL, tile_light=LIGHT_TEAL,
        tile_name="teal", dimensional=("#247E77", TEAL, "#06211F"),
        lockups=[
            ("horizontal-paper", "light", C["ink"], C["muted"], False),
            ("horizontal-night", "light", C["paper"], "#878580", False),
            ("stacked-paper", "light", C["ink"], C["muted"], True),
            ("stacked-night", "light", C["paper"], "#878580", True),
            ("horizontal-teal", "dark", C["paper"], "#BFDCD8", False),
        ],
        layers={
            "page.svg": page_layer(PAGE_TINT),
            "shape.svg": shape(C["paper"], page=False),
            "dot.svg": point(C["ember"]),
        },
        tinted_body=(
            shape("var(--tfg,#D6D4CC)", .82)
            + point("var(--tfg,#D6D4CC)", brighten=True)
        ),
        swatches=[
            ("Deep teal", TEAL, "kora's tile colour", "paper"),
            ("Light teal", LIGHT_TEAL, "Shape on the dark tile", "ink"),
            ("Paper", C["paper"], "Light shape and light ground", "ink"),
            ("Ember", C["ember"], "The voice within the fold", "paper"),
            ("Bright ember", C["emberDark"], "Dot in dark appearance", "paper"),
            ("Night", C["night2"], "Dark tile", "paper"),
        ],
        tints=[
            ("Graphite", "#D6D4CC", "#2B2A29"), ("Teal", "#6FC5BC", "#0F2826"),
            ("Blue", "#9BC1E8", "#111C2C"), ("Sage", "#C5D6AF", "#1D2616"),
        ],
        tagline="A listener-owned podcast app for iPhone and Mac.",
        ascender="k", descender="kora",
        hero=(
            "A listener-owned podcast app for iPhone and Mac, in alpha development. "
            "The name comes from the West African kora and its connection with musicians "
            "and storytellers. A listening curve opens into a fold around an ember: "
            "a voice held within an unfolding story, with the next page already turning behind it."
        ),
        hero_alt="kora: a paper listening fold holding an ember dot, a tinted page behind it, on deep teal",
        hero_shadow="rgba(6,33,31,.18)",
        clear_gradient=("#3AA99F", "#1C6C66", "#282726"),
        appear_lead=(
            "Brand assets for the planned Apple apps, not an integrated or released app. "
            "Light uses paper on deep teal. Dark uses light teal on night with bright ember. "
            "Tinted keeps the dot brightest; clear is an illustrative wallpaper treatment. "
            "The same contours, page tint and transparent clearance serve every appearance."
        ),
        light_caption="deep teal tile · paper fold",
        dark_caption="night tile · light-teal fold",
        sizes_lead=(
            "The selected C geometry, with a radius-102 ember and a 20-unit transparent "
            "clearance. At 16 px the page behind softens into the tile; the fold and dot carry the mark. "
            "Inspect at native size, especially the 29 and 16 px samples."
        ),
        construction=construction,
        rules=(
            "<li><b>The listening fold</b><span>One continuous contour, opening like a fold "
            "while curving around the voice. Keep the approved curve and tapered lower point.</span></li>"
            "<li><b>The page behind</b><span>Solid is now; the tint is what comes next: more of the story "
            "behind the voice you are hearing. The same contour, turned 13° about the fold's foot, in the "
            "glyph colour at 52 %. The fold masks it, so the overlap never darkens.</span></li>"
            "<li><b>The ember</b><span>The voice held within the story: radius 102 at "
            "(398, 510) on the 1024 grid. The paper seat has radius 154.</span></li>"
            "<li><b>Real clearance</b><span>A radius-122 mask leaves 20 units around the dot. "
            "This is transparency, never a disc painted to match the background.</span></li>"
        ),
        palette_lead=(
            "Deep teal (Flexoki cyan-700) is kora's tile, alongside the family's Flexoki paper "
            "and ember. Paper on teal measures 6.0 : 1; light teal on night 6.0 : 1. "
            "The page tint measures 2.8 : 1 on teal and 2.6 : 1 on night. "
            "Ember against paper is 6.2 : 1. Those are contrast checks, not a substitute "
            "for judging the colours together."
        ),
    )
    build(app)
    export_pngs()
    preview(app)


if __name__ == "__main__":
    main()

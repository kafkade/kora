#!/usr/bin/env python3
"""Build the approved kora identity; see brand-guidelines.md for regeneration."""

import hashlib
import itertools
import json
from pathlib import Path
import subprocess

from kafkade_brand import App, C, TILE, _page, build

ROOT = Path(__file__).resolve().parent
UMBER, LIGHT_UMBER = "#63281A", "#DBAA91"
DOT_X, DOT_Y = 440, 510
DOT_RADIUS, CUTOUT_RADIUS, SEAT_RADIUS = 102, 122, 154
TRANSFORM = (2.28, 0, 0, 2.28, -2327, -107)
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


def shape(ink, ink_opacity=1.0):
    number = next(_ids)
    outline, mask = f"kora-outline-{number}", f"kora-ink-{number}"
    transform = "matrix(" + " ".join(map(str, TRANSFORM)) + ")"
    return (
        f'<defs><clipPath id="{outline}"><path d="{OUTER}" transform="{transform}"/></clipPath>'
        f'<mask id="{mask}" maskUnits="userSpaceOnUse" x="0" y="0" width="1024" height="1024" '
        'style="mask-type:luminance">'
        f'<path d="{OUTER} {INNER}" transform="{transform}" fill="white" fill-rule="evenodd"/>'
        f'<circle cx="{DOT_X}" cy="{DOT_Y}" r="{SEAT_RADIUS}" fill="white" '
        f'clip-path="url(#{outline})"/>'
        f'<circle cx="{DOT_X}" cy="{DOT_Y}" r="{CUTOUT_RADIUS}" fill="black"/>'
        '</mask></defs>'
        f'<rect width="1024" height="1024" fill="{ink}" opacity="{ink_opacity}" '
        f'mask="url(#{mask})"/>'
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
        for mode, background in (("light", UMBER), ("dark", C["night2"]), ("tinted", "#000000"))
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
        + glyph(UMBER, C["ember"])
        + '</svg>'
    )
    app = App(
        name="kora", root=ROOT, glyph=glyph, tile=UMBER, tile_light=LIGHT_UMBER,
        tile_name="umber", dimensional=("#81432E", UMBER, "#2B100A"),
        lockups=[
            ("horizontal-paper", "light", C["ink"], C["muted"], False),
            ("horizontal-night", "light", C["paper"], "#878580", False),
            ("stacked-paper", "light", C["ink"], C["muted"], True),
            ("stacked-night", "light", C["paper"], "#878580", True),
            ("horizontal-umber", "dark", C["paper"], "#D5BBAA", False),
        ],
        layers={"shape.svg": shape(C["paper"]), "dot.svg": point(C["ember"])},
        tinted_body=(
            shape("var(--tfg,#D6D4CC)", .82)
            + point("var(--tfg,#D6D4CC)", brighten=True)
        ),
        swatches=[
            ("Burnt umber", UMBER, "kora's tile colour", "paper"),
            ("Light umber", LIGHT_UMBER, "Shape on the dark tile", "ink"),
            ("Paper", C["paper"], "Light shape and light ground", "ink"),
            ("Ember", C["ember"], "The voice within the fold", "paper"),
            ("Bright ember", C["emberDark"], "Dot in dark appearance", "paper"),
            ("Night", C["night2"], "Dark tile", "paper"),
        ],
        tints=[
            ("Graphite", "#D6D4CC", "#2B2A29"), ("Umber", "#DDB69F", "#2B160E"),
            ("Blue", "#9BC1E8", "#111C2C"), ("Sage", "#C5D6AF", "#1D2616"),
        ],
        tagline="A listener-owned podcast app for iPhone and Mac.",
        ascender="k", descender="kora",
        hero=(
            "A listener-owned podcast app for iPhone and Mac, in alpha development. "
            "The name comes from the West African kora and its connection with musicians "
            "and storytellers. A listening curve opens into a fold around an ember: "
            "a voice held within an unfolding story."
        ),
        hero_alt="kora: a paper listening fold holding an ember dot, on burnt umber",
        hero_shadow="rgba(43,16,10,.18)",
        clear_gradient=("#DBAA91", "#63281A", "#282726"),
        appear_lead=(
            "Brand assets for the planned Apple apps, not an integrated or released app. "
            "Light uses paper on burnt umber. Dark uses light umber on night with bright ember. "
            "Tinted keeps the dot brightest; clear is an illustrative wallpaper treatment. "
            "The same contour and transparent clearance serve every appearance."
        ),
        light_caption="burnt umber tile · paper fold",
        dark_caption="night tile · light-umber fold",
        sizes_lead=(
            "The selected C geometry, with a radius-102 ember and a 20-unit transparent "
            "clearance. Inspect at native size, especially the 29 and 16 px samples."
        ),
        construction=construction,
        rules=(
            "<li><b>The listening fold</b><span>One continuous contour, opening like a fold "
            "while curving around the voice. Keep the approved curve and tapered lower point.</span></li>"
            "<li><b>The ember</b><span>The voice held within the story: radius 102 at "
            "(440, 510) on the 1024 grid. The paper seat has radius 154.</span></li>"
            "<li><b>Real clearance</b><span>A radius-122 mask leaves 20 units around the dot. "
            "This is transparency, never a disc painted to match the background.</span></li>"
        ),
        palette_lead=(
            "Burnt umber is kora's approved custom tile, alongside the family's Flexoki paper "
            "and ember. Paper on umber measures 11.1 : 1; light umber on night 8.3 : 1. "
            "Ember against paper is 6.2 : 1. Those are contrast checks, not a substitute "
            "for judging the colours together."
        ),
    )
    build(app)
    export_pngs()
    preview(app)


if __name__ == "__main__":
    main()

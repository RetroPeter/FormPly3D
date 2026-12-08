#!/usr/bin/env python3
"""Builds the FormPly3D wordmark and lockup (logo + wordmark) as SVG with the letters as
paths (no font needed to show them), and PNG renders of every logo file in several sizes.

Needs: fontTools, the Inter ExtraBold/Bold fonts, rsvg-convert. Output: branding/."""
import pathlib, re, subprocess, sys
from fontTools.ttLib import TTFont
from fontTools.pens.svgPathPen import SVGPathPen
from fontTools.pens.transformPen import TransformPen

ROOT = pathlib.Path(__file__).resolve().parent.parent / "branding"
FONTS = pathlib.Path("/usr/share/fonts/opentype/inter")
XBOLD = TTFont(FONTS / "Inter-ExtraBold.otf")
BOLD = TTFont(FONTS / "Inter-Bold.otf")

LIGHT = {"form": "#111318", "ply": "#D6304F", "three": "#4A505C", "bg": None}
DARK = {"form": "#FFFFFF", "ply": "#D6304F", "three": "#C9BFD1", "bg": "#1B1020"}


def text_path(font, text, size, x, baseline, tracking_em):
    """SVG path data for `text` at `size` px, left edge x, on `baseline`; returns (d, width)."""
    upm = font["head"].unitsPerEm
    scale = size / upm
    cmap = font.getBestCmap()
    glyphs = font.getGlyphSet()
    hmtx = font["hmtx"]
    d = []
    pen_x = x
    for ch in text:
        name = cmap[ord(ch)]
        pen = SVGPathPen(glyphs)
        # font units: y up; SVG: y down
        glyphs[name].draw(TransformPen(pen, (scale, 0, 0, -scale, pen_x, baseline)))
        d.append(pen.getCommands())
        pen_x += hmtx[name][0] * scale + tracking_em * size
    return " ".join(d), pen_x - x - tracking_em * size


def wordmark_parts(colors, size=88, x=0.0, baseline=0.0):
    """The paths of "Form", "Ply" and the raised "3D"; returns (svg elements, width)."""
    t = -0.03  # letter-spacing −0.03 em, as in the final design
    d_form, w_form = text_path(XBOLD, "Form", size, x, baseline, t)
    d_ply, w_ply = text_path(XBOLD, "Ply", size, x + w_form + t * size, baseline, t)
    small = size * 0.5
    x3 = x + w_form + w_ply + 2 * t * size + size * 0.18
    d_3d, w_3d = text_path(BOLD, "3D", small, x3, baseline - size * 0.36, 0.0)
    parts = [
        f'<path d="{d_form}" fill="{colors["form"]}"/>',
        f'<path d="{d_ply}" fill="{colors["ply"]}"/>',
        f'<path d="{d_3d}" fill="{colors["three"]}"/>',
    ]
    return parts, x3 + w_3d - x


def svg(width, height, body, bg=None, radius=0):
    back = f'<rect width="{width}" height="{height}" rx="{radius}" fill="{bg}"/>' if bg else ""
    return (f'<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 {width:.1f} {height:.1f}" '
            f'width="{width:.0f}" height="{height:.0f}">{back}{body}</svg>\n')


def icon_inner():
    """The app icon's SVG without its outer <svg> tag (for placing it in the lockup)."""
    src = (ROOT / "logo" / "formply3d-icon.svg").read_text()
    inner = re.sub(r"^<svg[^>]*>", "", src.strip())
    return re.sub(r"</svg>\s*$", "", inner)


def main():
    out = ROOT
    (out / "wordmark").mkdir(parents=True, exist_ok=True)
    (out / "lockup").mkdir(parents=True, exist_ok=True)
    size, pad = 88.0, 24.0
    asc = size * 0.73  # cap height above the baseline
    for name, colors in (("light", LIGHT), ("dark", DARK)):
        parts, w = wordmark_parts(colors, size, pad, pad + asc)
        width, height = w + 2 * pad, asc + size * 0.30 + 2 * pad
        (out / "wordmark" / f"formply3d-wordmark-{name}.svg").write_text(svg(width, height, "".join(parts), colors["bg"], 24))
        # lockup: icon on the left, wordmark beside it
        icon = 112.0
        parts, w = wordmark_parts(colors, size, pad + icon + 28, pad + (icon + asc) / 2)
        width, height = pad + icon + 28 + w + pad, icon + 2 * pad
        body = f'<g transform="translate({pad},{pad}) scale({icon / 512})">{icon_inner()}</g>' + "".join(parts)
        bg = colors["bg"] or "#FFFFFF"
        (out / "lockup" / f"formply3d-lockup-{name}.svg").write_text(svg(width, height, body, bg, 28))
    # transparent wordmark (no background), for placing on any light surface
    parts, w = wordmark_parts(LIGHT, size, 0, asc)
    (out / "wordmark" / "formply3d-wordmark-transparent.svg").write_text(svg(w, asc + size * 0.30, "".join(parts)))

    # PNG renders
    renders = [
        ("logo/formply3d-icon.svg", "png/icon", [16, 24, 32, 48, 64, 128, 256, 512, 1024]),
        ("logo/formply3d-icon-square.svg", "png/icon-square", [180, 512, 1024]),
        ("wordmark/formply3d-wordmark-light.svg", "png/wordmark", [400, 800, 1600]),
        ("wordmark/formply3d-wordmark-dark.svg", "png/wordmark", [400, 800, 1600]),
        ("wordmark/formply3d-wordmark-transparent.svg", "png/wordmark", [400, 800, 1600]),
        ("lockup/formply3d-lockup-light.svg", "png/lockup", [600, 1200, 2400]),
        ("lockup/formply3d-lockup-dark.svg", "png/lockup", [600, 1200, 2400]),
    ]
    for src, folder, widths in renders:
        (out / folder).mkdir(parents=True, exist_ok=True)
        stem = pathlib.Path(src).stem
        for w in widths:
            target = out / folder / f"{stem}-{w}.png"
            subprocess.run(["rsvg-convert", "-w", str(w), "-o", str(target), str(out / src)], check=True)
    print("fertig:", out)


if __name__ == "__main__":
    sys.exit(main())

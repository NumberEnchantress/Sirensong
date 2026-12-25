# Android icons from the icon as drawn (sirensong.svg, and sirensong-small.svg
# for the status bar). The drawing is only scaled and moved as a whole:
#   drawable/ic_launcher_background.xml   the ink square, full bleed
#   drawable/ic_launcher_foreground.xml   the head, in colour, inside the safe circle
#   drawable/ic_launcher_monochrome.xml   the head in one colour, for themed icons
#   drawable/ic_notification.xml          the small drawing in one colour, for the status bar
#   mipmap-anydpi/ic_launcher.xml         the adaptive icon (also the round icon)
# python android.py SVGDIR RESDIR
import math, os, re, sys

ADAPTIVE = 108.0  # dp; the safe zone is the circle of diameter 66 at its centre
SAFE_R = 33.0
MARGIN = 1.5  # dp kept clear inside the safe circle
WHITE = "#FFFFFFFF"


def f(v):
    return f"{v:.2f}".rstrip("0").rstrip(".")


def attrs(tag):
    return dict(re.findall(r'([\w-]+)="([^"]*)"', tag))


def load(path):
    """The SVG's shapes: (kind, params, colour, stroke width or None).
    The full-size rounded square at the back is the background, returned apart."""
    text = open(path, encoding="utf-8").read()
    shapes, background = [], None
    for kind, tag in re.findall(r"<(rect|circle|path)\b([^>]*)/>", text):
        a = attrs(tag)
        if kind == "rect":
            p = tuple(float(a[k]) for k in ("x", "y", "width", "height")) + (float(a.get("rx", 0)),)
            if p[:4] == (0, 0, 128, 128):
                background = a["fill"]
                continue
            shapes.append(("rrect", p, a["fill"], None))
        elif kind == "circle":
            shapes.append(("circle", tuple(float(a[k]) for k in ("cx", "cy", "r")), a["fill"], None))
        else:
            pts = [tuple(map(float, xy)) for xy in re.findall(r"([-\d.]+) ([-\d.]+)", a["d"])]
            shapes.append(("poly", pts, a["stroke"], float(a["stroke-width"])))
    return shapes, background


def bounds(shapes):
    xs, ys = [], []
    for k, p, c, w in shapes:
        if k == "rrect":
            xs += [p[0], p[0] + p[2]]; ys += [p[1], p[1] + p[3]]
        elif k == "circle":
            xs += [p[0] - p[2], p[0] + p[2]]; ys += [p[1] - p[2], p[1] + p[2]]
        else:
            xs += [x - w / 2 for x, _ in p] + [x + w / 2 for x, _ in p]
            ys += [y - w / 2 for _, y in p] + [y + w / 2 for _, y in p]
    return min(xs), max(xs), min(ys), max(ys)


def reach(shapes, cx, cy):
    """How far the drawing reaches from (cx, cy)."""
    far = 0.0
    for k, p, c, w in shapes:
        if k == "rrect":
            x, y, ww, h, r = p
            for px in (x + r, x + ww - r):
                for py in (y + r, y + h - r):
                    far = max(far, math.hypot(px - cx, py - cy) + r)
        elif k == "circle":
            far = max(far, math.hypot(p[0] - cx, p[1] - cy) + p[2])
        else:
            far = max(far, max(math.hypot(x - cx, y - cy) for x, y in p) + w / 2)
    return far


def circle_d(cx, cy, r):
    return (f"M{f(cx - r)},{f(cy)}a{f(r)},{f(r)} 0 1,0 {f(2 * r)},0"
            f"a{f(r)},{f(r)} 0 1,0 {f(-2 * r)},0z")


def rrect_d(x, y, w, h, r):
    return (f"M{f(x + r)},{f(y)}h{f(w - 2 * r)}a{f(r)},{f(r)} 0 0,1 {f(r)},{f(r)}"
            f"v{f(h - 2 * r)}a{f(r)},{f(r)} 0 0,1 {f(-r)},{f(r)}h{f(-(w - 2 * r))}"
            f"a{f(r)},{f(r)} 0 0,1 {f(-r)},{f(-r)}v{f(-(h - 2 * r))}a{f(r)},{f(r)} 0 0,1 {f(r)},{f(-r)}z")


def poly_d(pts, closed=False):
    return "M" + " L".join(f"{f(x)},{f(y)}" for x, y in pts) + ("z" if closed else "")


def stroke_outline(pts, w):
    """A round-capped stroke along `pts` as one closed outline, for cutting
    it out of the face in the one-colour icons."""
    h = w / 2
    def normal(i):
        a, b = pts[max(i - 1, 0)], pts[min(i + 1, len(pts) - 1)]
        dx, dy = b[0] - a[0], b[1] - a[1]
        n = math.hypot(dx, dy)
        return -dy / n, dx / n
    left = [(x + h * nx, y + h * ny) for (x, y), (nx, ny) in ((p, normal(i)) for i, p in enumerate(pts))]
    right = [(x - h * nx, y - h * ny) for (x, y), (nx, ny) in ((p, normal(i)) for i, p in enumerate(pts))]
    def cap(centre, start):
        a0 = math.atan2(start[1] - centre[1], start[0] - centre[0])
        return [(centre[0] + h * math.cos(a0 - math.pi * i / 12),
                 centre[1] + h * math.sin(a0 - math.pi * i / 12)) for i in range(1, 12)]
    return left + cap(pts[-1], left[-1]) + right[::-1] + cap(pts[0], right[0])


def argb(c):
    return "#FF" + c[1:].upper()


def colour_paths(shapes):
    out = []
    for k, p, c, w in shapes:
        if k == "rrect":
            out.append({"fillColor": argb(c), "pathData": rrect_d(*p)})
        elif k == "circle":
            out.append({"fillColor": argb(c), "pathData": circle_d(*p)})
        else:
            out.append({"strokeColor": argb(c), "strokeWidth": f(w), "strokeLineCap": "round",
                        "strokeLineJoin": "round", "pathData": poly_d(p)})
    return out


def mono_paths(shapes, ink):
    """One colour: the face with what is drawn on it in ink cut out
    (even-odd), then everything drawn in the other colours over it."""
    face_i = max((i for i, s in enumerate(shapes) if s[0] == "circle"), key=lambda i: shapes[i][1][2])
    holes = []
    for k, p, c, w in shapes[face_i + 1:]:
        if c.lower() == ink.lower():
            holes.append(circle_d(*p) if k == "circle" else poly_d(stroke_outline(p, w), closed=True))
    out = []
    for i, (k, p, c, w) in enumerate(shapes):
        if i == face_i:
            out.append({"fillColor": WHITE, "fillType": "evenOdd",
                        "pathData": circle_d(*p) + "".join(holes)})
        elif c.lower() == ink.lower():
            continue
        elif k == "rrect":
            out.append({"fillColor": WHITE, "pathData": rrect_d(*p)})
        elif k == "circle":
            out.append({"fillColor": WHITE, "pathData": circle_d(*p)})
        else:
            out.append({"strokeColor": WHITE, "strokeWidth": f(w), "strokeLineCap": "round",
                        "strokeLineJoin": "round", "pathData": poly_d(p)})
    return out


def vector(paths, size_dp, viewport, scale, tx, ty):
    o = ['<?xml version="1.0" encoding="utf-8"?>',
         "<!-- Sirensong's icon, written by packaging/icon/android.py from the SVG;",
         "     edit the SVG and run the script, not this file. -->",
         '<vector xmlns:android="http://schemas.android.com/apk/res/android"',
         f'    android:width="{f(size_dp)}dp"', f'    android:height="{f(size_dp)}dp"',
         f'    android:viewportWidth="{f(viewport)}"', f'    android:viewportHeight="{f(viewport)}">',
         f'    <group android:scaleX="{scale:.5f}" android:scaleY="{scale:.5f}"'
         f' android:translateX="{tx:.4f}" android:translateY="{ty:.4f}">']
    for p in paths:
        o.append("        <path")
        for k, v in p.items():
            o.append(f'            android:{k}="{v}"')
        o[-1] += " />"
    o += ["    </group>", "</vector>", ""]
    return "\n".join(o)


def main(svgdir, res):
    full, ink = load(os.path.join(svgdir, "sirensong.svg"))
    small, _ = load(os.path.join(svgdir, "sirensong-small.svg"))
    os.makedirs(f"{res}/drawable", exist_ok=True)
    os.makedirs(f"{res}/mipmap-anydpi", exist_ok=True)
    # The drawing's own middle goes to the middle of the icon, and its
    # farthest point just inside the safe circle.
    x0, x1, y0, y1 = bounds(full)
    cx, cy = (x0 + x1) / 2, (y0 + y1) / 2
    s = (SAFE_R - MARGIN) / reach(full, cx, cy)
    tx, ty = ADAPTIVE / 2 - cx * s, ADAPTIVE / 2 - cy * s
    files = {
        "drawable/ic_launcher_foreground.xml": vector(colour_paths(full), ADAPTIVE, ADAPTIVE, s, tx, ty),
        "drawable/ic_launcher_monochrome.xml": vector(mono_paths(full, ink), ADAPTIVE, ADAPTIVE, s, tx, ty),
        "drawable/ic_launcher_background.xml": (
            '<?xml version="1.0" encoding="utf-8"?>\n'
            '<vector xmlns:android="http://schemas.android.com/apk/res/android"\n'
            '    android:width="108dp"\n    android:height="108dp"\n'
            '    android:viewportWidth="108"\n    android:viewportHeight="108">\n'
            f'    <path\n        android:fillColor="{argb(ink)}"\n'
            '        android:pathData="M0,0h108v108h-108z" />\n</vector>\n'),
    }
    # The status bar icon: the small drawing filling a 24 dp square less a
    # 1 dp edge, as Android's own icons do.
    x0, x1, y0, y1 = bounds(small)
    ns = 22.0 / max(x1 - x0, y1 - y0)
    files["drawable/ic_notification.xml"] = vector(
        mono_paths(small, ink), 24, 24, ns, 12 - (x0 + x1) / 2 * ns, 12 - (y0 + y1) / 2 * ns)
    files["mipmap-anydpi/ic_launcher.xml"] = (
        '<?xml version="1.0" encoding="utf-8"?>\n'
        '<adaptive-icon xmlns:android="http://schemas.android.com/apk/res/android">\n'
        '    <background android:drawable="@drawable/ic_launcher_background" />\n'
        '    <foreground android:drawable="@drawable/ic_launcher_foreground" />\n'
        '    <monochrome android:drawable="@drawable/ic_launcher_monochrome" />\n'
        '</adaptive-icon>\n')
    for name, xml in files.items():
        open(f"{res}/{name}", "w", newline="\n", encoding="utf-8").write(xml)
        print(name, len(xml))
    print(f"launcher scale {s:.4f}, centre ({cx:.2f}, {cy:.2f}), reach {reach(full, cx, cy) * s:.2f} dp of {SAFE_R}; notification scale {ns:.4f}")


if __name__ == "__main__":
    main(sys.argv[1], sys.argv[2])

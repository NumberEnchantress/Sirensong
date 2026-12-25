# Android icons from the polished shapes (make2.py):
#   drawable/ic_launcher_background.xml   the ink square, full bleed
#   drawable/ic_launcher_foreground.xml   the head, in colour, inside the safe circle
#   drawable/ic_launcher_monochrome.xml   the head in one colour, for themed icons
#   drawable/ic_notification.xml          the head in one colour, small, for the status bar
#   mipmap-anydpi/ic_launcher.xml         the adaptive icon (also used as the round icon)
# python packaging/icon/android.py android/app/src/main/res
import math, os, runpy, sys

HERE = os.path.dirname(os.path.abspath(__file__))
m = runpy.run_path(os.path.join(HERE, "make.py"))
shapes, arc_pts, hexc = m["shapes"], m["arc_pts"], m["hexc"]
INK, GREEN, PURPLE = m["INK"], m["GREEN"], m["PURPLE"]

ADAPTIVE = 108.0  # dp; the safe zone is the circle of diameter 66 at its centre
SAFE_R = 33.0
MARGIN = 1.5  # dp kept clear inside the safe circle


def f(v):
    return f"{v:.2f}".rstrip("0").rstrip(".")


def circle_d(cx, cy, r):
    return (f"M{f(cx - r)},{f(cy)}a{f(r)},{f(r)} 0 1,0 {f(2 * r)},0"
            f"a{f(r)},{f(r)} 0 1,0 {f(-2 * r)},0z")


def rrect_d(x, y, w, h, r):
    return (f"M{f(x + r)},{f(y)}h{f(w - 2 * r)}a{f(r)},{f(r)} 0 0,1 {f(r)},{f(r)}"
            f"v{f(h - 2 * r)}a{f(r)},{f(r)} 0 0,1 {f(-r)},{f(r)}h{f(-(w - 2 * r))}"
            f"a{f(r)},{f(r)} 0 0,1 {f(-r)},{f(-r)}v{f(-(h - 2 * r))}a{f(r)},{f(r)} 0 0,1 {f(r)},{f(-r)}z")


def poly_d(pts, closed=False):
    d = "M" + " L".join(f"{f(x)},{f(y)}" for x, y in pts)
    return d + ("z" if closed else "")


def thick_arc_outline(cx, cy, r, w, a0, a1, n=48):
    """A stroked arc with round caps, as one closed outline."""
    outer = arc_pts(cx, cy, r + w / 2, a0, a1, n)
    inner = arc_pts(cx, cy, r - w / 2, a1, a0, n)
    def cap(a, start, end):
        x = cx + r * math.cos(math.radians(a)); y = cy - r * math.sin(math.radians(a))
        return [(x + w / 2 * math.cos(math.radians(t)), y - w / 2 * math.sin(math.radians(t)))
                for t in [start + (end - start) * i / 12 for i in range(1, 12)]]
    return outer + cap(a1, a1, a1 - 180) + inner + cap(a0, a0 + 180, a0)


def extent(shape_list):
    """How far the drawing reaches from the centre (64, 64)."""
    far = 0.0
    for k, p, c in shape_list:
        if k in ("rrect", "rect"):
            x, y, w, h = p[:4]
            r = p[4] if k == "rrect" else 0
            for cx in (x + r, x + w - r):
                for cy in (y + r, y + h - r):
                    far = max(far, math.hypot(cx - 64, cy - 64) + r)
        elif k == "circle":
            x, y, r = p
            far = max(far, math.hypot(x - 64, y - 64) + r)
        else:
            pts, w = (arc_pts(*p[:3], p[4], p[5]), p[3]) if k == "arc" else p
            far = max(far, max(math.hypot(x - 64, y - 64) for x, y in pts) + w / 2)
    return far


def vector(paths, size_dp, viewport, scale, tx, ty):
    o = ['<?xml version="1.0" encoding="utf-8"?>',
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


def colour_paths(shape_list):
    out = []
    for k, p, c in shape_list:
        col = "#FF" + hexc(c)[1:].upper()
        if k == "rrect":
            out.append({"fillColor": col, "pathData": rrect_d(*p)})
        elif k == "rect":
            x, y, w, h = p
            out.append({"fillColor": col, "pathData": f"M{f(x)},{f(y)}h{f(w)}v{f(h)}h{f(-w)}z"})
        elif k == "circle":
            out.append({"fillColor": col, "pathData": circle_d(*p)})
        else:
            pts, w = (arc_pts(*p[:3], p[4], p[5]), p[3]) if k == "arc" else p
            out.append({"strokeColor": col, "strokeWidth": f(w), "strokeLineCap": "round",
                        "strokeLineJoin": "round", "pathData": poly_d(pts)})
    return out


def mono_paths(shape_list):
    """One colour: the face with its eyes and mouth cut out (even-odd), and
    whatever is drawn inside the eyes (spirals or dots) on top."""
    face = next(p for k, p, c in shape_list if k == "circle" and c == GREEN)
    holes, inner, rest = [], [], []
    for k, p, c in shape_list:
        if c == INK and k == "circle":
            holes.append(circle_d(*p))
        elif c == INK and k == "arc":
            holes.append(poly_d(thick_arc_outline(*p), closed=True))
        elif c == INK and k == "rect":
            x, y, w, h = p
            holes.append(f"M{f(x)},{f(y)}h{f(w)}v{f(h)}h{f(-w)}z")
        elif c == PURPLE and k in ("poly",) or (c == PURPLE and k == "circle"):
            inner.append((k, p))
        elif c == PURPLE:
            rest.append((k, p))
    W = "#FFFFFFFF"
    out = [{"fillColor": W, "fillType": "evenOdd", "pathData": circle_d(*face) + "".join(holes)}]
    for k, p in rest + inner:
        if k == "rrect":
            out.append({"fillColor": W, "pathData": rrect_d(*p)})
        elif k == "circle":
            out.append({"fillColor": W, "pathData": circle_d(*p)})
        else:
            pts, w = (arc_pts(*p[:3], p[4], p[5]), p[3]) if k == "arc" else p
            out.append({"strokeColor": W, "strokeWidth": f(w), "strokeLineCap": "round",
                        "strokeLineJoin": "round", "pathData": poly_d(pts)})
    return out


def placed(shape_list, viewport, radius):
    """Scale and move the 128-unit drawing so it reaches `radius` from the
    viewport's centre."""
    s = radius / extent(shape_list)
    t = viewport / 2 - 64 * s
    return s, t


HEADER = ("<!-- Sirensong's icon, written by packaging/icon/android.py from the\n"
          "     artwork's shapes: change the script, not this file. -->\n")


def with_header(xml):
    first, rest = xml.split("\n", 1)
    return first + "\n" + HEADER + rest


def main(res, preview=None):
    full = shapes("full", bg=False)
    small = shapes("small", bg=False)
    os.makedirs(f"{res}/drawable", exist_ok=True)
    os.makedirs(f"{res}/mipmap-anydpi", exist_ok=True)
    s, t = placed(full, ADAPTIVE, SAFE_R - MARGIN)
    files = {
        "drawable/ic_launcher_foreground.xml": vector(colour_paths(full), ADAPTIVE, ADAPTIVE, s, t, t),
        "drawable/ic_launcher_monochrome.xml": vector(mono_paths(full), ADAPTIVE, ADAPTIVE, s, t, t),
        "drawable/ic_launcher_background.xml": (
            '<?xml version="1.0" encoding="utf-8"?>\n'
            '<vector xmlns:android="http://schemas.android.com/apk/res/android"\n'
            '    android:width="108dp"\n    android:height="108dp"\n'
            '    android:viewportWidth="108"\n    android:viewportHeight="108">\n'
            f'    <path\n        android:fillColor="#FF{hexc(INK)[1:].upper()}"\n'
            '        android:pathData="M0,0h108v108h-108z" />\n</vector>\n'),
    }
    # The status bar icon: the small drawing, filling a 24 dp square less a
    # 1 dp edge, as Android's own icons do.
    ns, nt = placed(small, 24.0, 11.5)
    # Its height is the limit, not its reach from the centre: fit the box.
    x0, x1, y0, y1 = m["bounds"]("small")
    ns = 22.0 / max(x1 - x0, y1 - y0)
    nt = 12 - 64 * ns
    files["drawable/ic_notification.xml"] = vector(mono_paths(small), 24, 24, ns, nt, nt)
    files["mipmap-anydpi/ic_launcher.xml"] = (
        '<?xml version="1.0" encoding="utf-8"?>\n'
        '<adaptive-icon xmlns:android="http://schemas.android.com/apk/res/android">\n'
        '    <background android:drawable="@drawable/ic_launcher_background" />\n'
        '    <foreground android:drawable="@drawable/ic_launcher_foreground" />\n'
        '    <monochrome android:drawable="@drawable/ic_launcher_monochrome" />\n'
        '</adaptive-icon>\n')
    for name, xml in files.items():
        if name.endswith(".xml") and "<vector" in xml and "<!--" not in xml:
            xml = with_header(xml)
        open(f"{res}/{name}", "w", newline="\n", encoding="utf-8").write(xml)
        print(name, len(xml))
    print(f"launcher scale {s:.4f} (reach {extent(full) * s:.2f} dp of {SAFE_R}), notification scale {ns:.4f}")


if __name__ == "__main__":
    main(sys.argv[1])

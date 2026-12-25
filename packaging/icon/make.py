# Sirensong's icon: one set of shapes, written to SVG and rasterised here.
# - the drawing truly centred on the square,
# - the headband sitting a small even gap above the head and meeting each
#   ear cup at its top centre, the cups resting on the sides of the head,
# - two even, mirror-image Archimedean spirals,
# - small variants laid on the pixel grid: one for 24-48 px, one for 16 px.
# Colours stay as given: #ae5ada, #0ada00, #0a0d0a.
#
# python make2.py OUTDIR   -> SVGs, PNG sizes, preview sheets
import math, sys, os
import numpy as np
from PIL import Image

INK, GREEN, PURPLE = (0x0a, 0x0d, 0x0a), (0x0a, 0xda, 0x00), (0xae, 0x5a, 0xda)


def band_through_cups(face_cx, face_top, gap, width, cup_cx, cup_top):
    """The headband circle: its inner edge `gap` above the head's top, and
    its centre line through the top centre of each cup. Returns (cy, r, a)
    with `a` the angle (degrees) where it meets the cups."""
    dx = face_cx - cup_cx
    k = face_top - gap - width / 2  # top of the band's centre line: cy - r
    # dx^2 + (cy - cup_top)^2 = r^2, cy = r + k
    # dx^2 + (r + k - cup_top)^2 = r^2  ->  r = -(dx^2 + m^2) / (2m), m = k - cup_top
    m = k - cup_top
    r = -(dx * dx + m * m) / (2 * m)
    cy = r + k
    a = math.degrees(math.asin((cy - cup_top) / r))
    return cy, r, a


def spiral(cx, cy, r0, r1, turns, end_angle, mirror=False, n=240):
    """An Archimedean spiral from radius r0 out to r1, its outer end at
    `end_angle` (degrees, 0 = right, 90 = up); mirrored left to right."""
    pts = []
    total = turns * 2 * math.pi
    for i in range(n + 1):
        t = i / n
        a = math.radians(end_angle) - (1 - t) * total
        rr = r0 + (r1 - r0) * t
        x, y = rr * math.cos(a), -rr * math.sin(a)
        if mirror:
            x = -x
        pts.append((cx + x, cy + y))
    return pts


def arc_pts(cx, cy, r, a0, a1, n=96):
    return [
        (cx + r * math.cos(math.radians(a0 + (a1 - a0) * i / n)),
         cy - r * math.sin(math.radians(a0 + (a1 - a0) * i / n)))
        for i in range(n + 1)
    ]


def head(face_cx, face_cy, face_r, gap, band_w, cup_w, cup_h, cup_in, cup_rx):
    """Band, face and cups; the cups centred on the face's middle height,
    reaching `cup_in` over its edge."""
    s = []
    left_x = face_cx - face_r - cup_w + cup_in
    cup_top = face_cy - cup_h / 2
    cup_cx = left_x + cup_w / 2
    bcy, br, ba = band_through_cups(face_cx, face_cy - face_r, gap, band_w, cup_cx, cup_top)
    s.append(("arc", (face_cx, bcy, br, band_w, ba, 180 - ba), PURPLE))
    s.append(("circle", (face_cx, face_cy, face_r), GREEN))
    for x in (left_x, 2 * face_cx - left_x - cup_w):
        s.append(("rrect", (x, cup_top, cup_w, cup_h, cup_rx), PURPLE))
    top = bcy - br - band_w / 2
    return s, top


def shapes(variant, bg=True):
    """(kind, params, colour), back to front, on a 128 square.
    variant: 'full' (64 px and up), 'small' (32-48 px), 'tiny' (16 px)."""
    s = [("rrect", (0, 0, 128, 128, 28), INK)] if bg else []
    if variant == "full":
        r = 35.0
        # Centre: band top to face bottom. Solve once for the band's top,
        # then shift so the drawing's middle is 64.
        cy = 69.5
        for _ in range(3):
            h, top = head(64, cy, r, 3.0, 8.0, 16.0, 38.0, 1.5, 7.0)
            cy += 64 - (top + cy + r) / 2
        h, top = head(64, cy, r, 3.0, 8.0, 16.0, 38.0, 1.5, 7.0)
        s += h
        ey = cy - 6
        for x, mirror in ((64 - 16, False), (64 + 16, True)):
            s.append(("circle", (x, ey, 12), INK))
            s.append(("poly", (spiral(x, ey, 1.2, 9.3, 2.25, 60, mirror), 2.3), PURPLE))
        s.append(("arc", (64, cy + 8, 12, 4.5, 210, 330), INK))
    elif variant == "small":
        # On a 4-unit grid (1 px at 32): even widths, centred on 64.
        r = 34.0
        cy = 70.0
        h, top = head(64, cy, r, 4.0, 8.0, 16.0, 40.0, 2.0, 6.0)
        s += h
        ey = 64.0
        for x in (48, 80):
            s.append(("circle", (x, ey, 12), INK))
            s.append(("circle", (x, ey, 6), PURPLE))
        s.append(("arc", (64, cy + 9, 12, 6, 215, 325), INK))
    else:
        # 16 px: on the 8-unit grid, one pixel per 8 units.
        r = 32.0
        cy = 72.0
        h, top = head(64, cy, r, 8.0, 8.0, 16.0, 48.0, 0.0, 6.0)
        s += h
        # One dark pixel per eye, and a smile two pixels deep.
        for x, y, w in ((48, 64, 8), (72, 64, 8), (48, 80, 8), (72, 80, 8), (56, 88, 16)):
            s.append(("rect", (x, y, w, 8), INK))
    return s


def bounds(variant):
    xs, ys = [], []
    for k, p, c in shapes(variant, bg=False):
        if k == "rrect" or k == "rect":
            x, y, w, hh = p[:4]
            xs += [x, x + w]; ys += [y, y + hh]
        elif k == "circle":
            x, y, rr = p
            xs += [x - rr, x + rr]; ys += [y - rr, y + rr]
        else:
            pts, w = (arc_pts(*p[:3], p[4], p[5]), p[3]) if k == "arc" else p
            xs += [x - w / 2 for x, _ in pts] + [x + w / 2 for x, _ in pts]
            ys += [y - w / 2 for _, y in pts] + [y + w / 2 for _, y in pts]
    return min(xs), max(xs), min(ys), max(ys)


def hexc(c):
    return "#%02x%02x%02x" % c


def svg(variant, bg=True):
    o = ['<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 128 128">']
    for k, p, c in shapes(variant, bg):
        if k == "rrect":
            x, y, w, h, r = p
            o.append(f'<rect x="{x:g}" y="{y:g}" width="{w:g}" height="{h:g}" rx="{r:g}" fill="{hexc(c)}"/>')
        elif k == "rect":
            x, y, w, h = p
            o.append(f'<rect x="{x:g}" y="{y:g}" width="{w:g}" height="{h:g}" fill="{hexc(c)}"/>')
        elif k == "circle":
            x, y, r = p
            o.append(f'<circle cx="{x:g}" cy="{y:.2f}" r="{r:g}" fill="{hexc(c)}"/>')
        else:
            if k == "arc":
                cx, cy, r, w, a0, a1 = p
                pts = arc_pts(cx, cy, r, a0, a1)
            else:
                pts, w = p
            d = "M" + " L".join(f"{x:.2f} {y:.2f}" for x, y in pts)
            o.append(f'<path d="{d}" fill="none" stroke="{hexc(c)}" stroke-width="{w:g}" stroke-linecap="round" stroke-linejoin="round"/>')
    o.append("</svg>")
    return "\n".join(o) + "\n"


def seg_dist(px, py, pts):
    d = np.full(px.shape, 1e9)
    for (ax, ay), (bx, by) in zip(pts, pts[1:]):
        ex, ey = bx - ax, by - ay
        L = ex * ex + ey * ey or 1e-9
        t = np.clip(((px - ax) * ex + (py - ay) * ey) / L, 0, 1)
        d = np.minimum(d, np.hypot(px - ax - ex * t, py - ay - ey * t))
    return d


def render_shapes(shape_list, size, ss=None):
    ss = ss or max(3, min(8, 1024 // size))
    n = size * ss
    u = 128.0 / n
    ys, xs = np.mgrid[0:n, 0:n]
    px = (xs + 0.5) * u
    py = (ys + 0.5) * u
    img = np.zeros((n, n, 4))
    for k, p, c in shape_list:
        if k == "rrect":
            x, y, w, h, r = p
            qx = np.abs(px - (x + w / 2)) - (w / 2 - r)
            qy = np.abs(py - (y + h / 2)) - (h / 2 - r)
            m = (np.hypot(np.maximum(qx, 0), np.maximum(qy, 0)) + np.minimum(np.maximum(qx, qy), 0) - r) <= 0
        elif k == "rect":
            x, y, w, h = p
            m = (px >= x) & (px < x + w) & (py >= y) & (py < y + h)
        elif k == "circle":
            x, y, r = p
            m = np.hypot(px - x, py - y) <= r
        else:
            if k == "arc":
                cx, cy, r, w, a0, a1 = p
                pts = arc_pts(cx, cy, r, a0, a1)
            else:
                pts, w = p
            m = seg_dist(px, py, pts) <= w / 2
        img[m, :3] = c
        img[m, 3] = 255
    img = img.reshape(size, ss, size, ss, 4).mean(axis=(1, 3))
    return Image.fromarray(np.round(img).astype(np.uint8), "RGBA")


def variant_for(size):
    return "tiny" if size <= 20 else "small" if size <= 48 else "full"


def render(size, variant=None):
    return render_shapes(shapes(variant or variant_for(size)), size)


if __name__ == "__main__":
    OUT = sys.argv[1]
    os.makedirs(OUT, exist_ok=True)
    for v, name in (("full", "sirensong.svg"), ("small", "sirensong-small.svg"), ("tiny", "sirensong-16.svg")):
        open(f"{OUT}/{name}", "w", newline="\n").write(svg(v))
        x0, x1, y0, y1 = bounds(v)
        print(f"{v}: x {x0:.2f}..{x1:.2f} (mid {(x0 + x1) / 2:.2f}), y {y0:.2f}..{y1:.2f} (mid {(y0 + y1) / 2:.2f})")
    for size in (16, 20, 24, 32, 40, 48, 64, 96, 128, 256):
        render(size).save(f"{OUT}/sirensong-{size}.png")
    print("ok")

# The Windows icon: every size, each from the drawing meant for it.
#
# python windows_ico.py OUT.ico
#
# The sizes are the ones Windows asks for at 100-200 % scaling (the title
# bar, taskbar, tray, Explorer's lists and its large views). Each is
# rendered by make.py from the drawing for its size: the small drawing,
# with its heavier band and plainer eyes, up to 32, the full one above, so
# the small sizes are not a big picture shrunk. 256 is stored as PNG, as
# Windows expects; the rest as 32-bit bitmaps, which every reader takes.
import io, os, struct, sys

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import make  # noqa: E402

SIZES = (16, 20, 24, 32, 40, 48, 64, 96, 128, 256)


def bitmap(image):
    """A 32-bit DIB: header, bottom-up BGRA rows, then the 1-bit mask."""
    size = image.width
    rgba = image.tobytes()
    rows = []
    for y in range(size - 1, -1, -1):
        row = bytearray()
        for x in range(size):
            r, g, b, a = rgba[(y * size + x) * 4:(y * size + x) * 4 + 4]
            row += bytes((b, g, r, a))
        rows.append(bytes(row))
    # The mask is all clear: the alpha channel says what shows. Rows are
    # padded to four bytes.
    mask_row = ((size + 31) // 32) * 4
    header = struct.pack("<IiiHHIIiiII", 40, size, size * 2, 1, 32, 0,
                         size * size * 4 + mask_row * size, 0, 0, 0, 0)
    return header + b"".join(rows) + bytes(mask_row * size)


def png(image):
    out = io.BytesIO()
    image.save(out, "PNG", optimize=True)
    return out.getvalue()


def ico(images):
    entries, blobs = [], []
    offset = 6 + 16 * len(images)
    for image in images:
        blob = png(image) if image.width >= 256 else bitmap(image)
        side = image.width % 256  # 0 means 256
        entries.append(struct.pack("<BBBBHHII", side, side, 0, 0, 1, 32, len(blob), offset))
        blobs.append(blob)
        offset += len(blob)
    return struct.pack("<HHH", 0, 1, len(images)) + b"".join(entries) + b"".join(blobs)


if __name__ == "__main__":
    images = [make.render(size, size <= 32).convert("RGBA") for size in SIZES]
    for size, image in zip(SIZES, images):
        assert image.size == (size, size), (size, image.size)
    with open(sys.argv[1], "wb") as out:
        out.write(ico(images))
    print(f"{sys.argv[1]}: {', '.join(map(str, SIZES))}")

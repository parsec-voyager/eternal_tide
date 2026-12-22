"""Two pictures of one view, the share of their pixels apart (tools/floor_truth.sh: the build-free floor's picture
against the built one's at a held moment). A pixel is apart where a channel differs by more than THRESHOLD of 255.
Standard library only (no imaging package on the Mac): an 8-bit RGB or RGBA PNG, not interlaced, as Godot saves.

    python3 tools/png_diff.py a.png b.png        prints "apart 0.0123 (of 921600 pixels)"
    python3 tools/png_diff.py --block=8 --skip-top=90 a.png b.png

--block=N: the pictures' N x N blocks averaged first, each block a pixel (those at the right and bottom
edges of what's left over): a bar or a cell's inside there in one and
not the other counts, sub-pixel lines that fall on other pixels (cells drawn as a patch or as a build's polygons)
don't. --skip-top=P: the top P rows left out (a test's text lines).
"""
import struct
import sys
import zlib

THRESHOLD = 40


def read_png(path):
    """(width, height, channels, rows): each row a bytes of width * channels"""
    data = open(path, 'rb').read()
    if data[:8] != b'\x89PNG\r\n\x1a\n':
        sys.exit(f'{path}: not a PNG')
    at, idat, width = 8, b'', None
    while at < len(data):
        size, kind = struct.unpack('>I4s', data[at:at + 8])
        body = data[at + 8:at + 8 + size]
        if kind == b'IHDR':
            width, height, depth, color, _, _, interlace = struct.unpack('>IIBBBBB', body)
            if depth != 8 or color not in (2, 6) or interlace:
                sys.exit(f'{path}: only 8-bit RGB or RGBA, not interlaced')
            channels = 3 if color == 2 else 4
        elif kind == b'IDAT':
            idat += body
        elif kind == b'IEND':
            break
        at += 12 + size
    raw = zlib.decompress(idat)
    stride = width * channels
    rows, previous = [], bytearray(stride)
    for y in range(height):
        kind = raw[y * (stride + 1)]
        line = bytearray(raw[y * (stride + 1) + 1:(y + 1) * (stride + 1)])
        for i in range(stride):
            a = line[i - channels] if i >= channels else 0
            b = previous[i]
            c = previous[i - channels] if i >= channels else 0
            if kind == 1:
                line[i] = (line[i] + a) & 255
            elif kind == 2:
                line[i] = (line[i] + b) & 255
            elif kind == 3:
                line[i] = (line[i] + (a + b) // 2) & 255
            elif kind == 4:
                p = a + b - c
                pa, pb, pc = abs(p - a), abs(p - b), abs(p - c)
                line[i] = (line[i] + (a if pa <= pb and pa <= pc else b if pb <= pc else c)) & 255
        rows.append(bytes(line))
        previous = line
    return width, height, channels, rows


def blocks(width, height, channels, rows, n, top):
    """The picture's n x n blocks' mean colors from row `top` down: a list of rows of (r, g, b)"""
    out = []
    for by in range(top, height, n):
        line = []
        down = range(by, min(by + n, height))
        for bx in range(0, width, n):
            total = [0, 0, 0]
            across = range(bx, min(bx + n, width))
            for y in down:
                row = rows[y]
                for x in across:
                    for k in range(3):
                        total[k] += row[x * channels + k]
            line.append(tuple(t / (len(down) * len(across)) for t in total))
        out.append(line)
    return out


def main():
    options = {a.split('=')[0]: int(a.split('=')[1]) for a in sys.argv[1:] if a.startswith('--')}
    paths = [a for a in sys.argv[1:] if not a.startswith('--')]
    if len(paths) != 2:
        sys.exit(__doc__)
    (w1, h1, c1, a), (w2, h2, c2, b) = read_png(paths[0]), read_png(paths[1])
    if (w1, h1) != (w2, h2):
        sys.exit(f'sizes differ: {w1}x{h1} and {w2}x{h2}')
    n, top = options.get('--block', 1), options.get('--skip-top', 0)
    ba, bb = blocks(w1, h1, c1, a, n, top), blocks(w2, h2, c2, b, n, top)
    apart = sum(1 for ra, rb in zip(ba, bb) for pa, pb in zip(ra, rb) if max(abs(pa[k] - pb[k]) for k in range(3)) > THRESHOLD)
    count = sum(len(r) for r in ba)
    if not count:
        sys.exit(f'no rows left under --skip-top={top} of {h1}')
    print(f'apart {apart / count:.4f} (of {count} {"blocks of " + str(n) + "x" + str(n) if n > 1 else "pixels"})')


if __name__ == '__main__':
    main()

"""Draws the app icon: assets/rose.ico and the raw pixels the window uses."""
import math, struct, io, cairocffi as C
from PIL import Image

def draw(n):
    s = C.ImageSurface(C.FORMAT_ARGB32, n, n); c = C.Context(s); c.scale(n/256, n/256)
    r, a, b = 62, 8, 248
    c.new_sub_path()
    for x, y, t in ((b-r, a+r, -.5), (b-r, b-r, 0), (a+r, b-r, .5), (a+r, a+r, 1)):
        c.arc(x, y, r, t*math.pi, (t+.5)*math.pi)
    c.close_path()
    g = C.LinearGradient(0, 0, 256, 256)
    g.add_color_stop_rgb(0, .42, .66, 1); g.add_color_stop_rgb(1, .10, .27, .86)
    c.set_source(g); c.fill()
    # Earbud: head, stem and ear tip.
    c.set_source_rgb(1, 1, 1)
    c.save(); c.translate(112, 102); c.rotate(-.12)
    c.arc(0, 0, 46, 0, 2*math.pi); c.fill()
    c.new_sub_path()
    c.arc(4, 92, 15, 0, math.pi); c.line_to(-11, 0); c.line_to(19, 0); c.close_path()
    c.fill(); c.restore()
    c.set_source_rgb(.16, .36, .90)
    c.arc(104, 98, 17, 0, 2*math.pi); c.fill()
    # Sound waves.
    c.set_source_rgb(1, 1, 1); c.set_line_cap(C.LINE_CAP_ROUND); c.set_line_width(14)
    for k, al in ((72, 1), (102, .62)):
        c.set_source_rgba(1, 1, 1, al); c.arc(112, 102, k, -.62, .62); c.stroke()
    buf = io.BytesIO(); s.write_to_png(buf); buf.seek(0)
    return Image.open(buf).convert('RGBA')

sizes = [16, 24, 32, 48, 64, 128, 256]
im = [draw(n) for n in sizes]
im[-1].save('assets/rose.ico', sizes=[(n, n) for n in sizes], append_images=im[:-1])
open('assets/icon128.rgba', 'wb').write(draw(128).tobytes())
im[-1].save('assets/icon.png')

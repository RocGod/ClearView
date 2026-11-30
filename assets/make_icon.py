# Regenerates icon.png and icon.ico: python assets/make_icon.py
from PIL import Image, ImageDraw
S = 1024
im = Image.new("RGBA", (S, S), (0, 0, 0, 0))
d = ImageDraw.Draw(im)
d.rounded_rectangle([0, 0, S - 1, S - 1], 224, fill=(31, 34, 42))
# photo frame with blue sky
f = [176, 208, 848, 816]
sky = Image.new("RGBA", (S, S), (0, 0, 0, 0))
sd = ImageDraw.Draw(sky)
for y in range(f[1], f[3]):
    t = (y - f[1]) / (f[3] - f[1])
    sd.line([(f[0], y), (f[2], y)], fill=(int(96 + 60 * t), int(142 + 50 * t), 255, 255))
mask = Image.new("L", (S, S), 0)
ImageDraw.Draw(mask).rounded_rectangle(f, 72, fill=255)
im.paste(sky, (0, 0), mask)
# sun, mountains (clipped to frame)
layer = Image.new("RGBA", (S, S), (0, 0, 0, 0))
ld = ImageDraw.Draw(layer)
ld.ellipse([620, 290, 740, 410], fill=(255, 236, 170, 255))
ld.polygon([(120, 840), (400, 440), (600, 700), (700, 580), (900, 840)], fill=(31, 34, 42, 255))
ld.polygon([(120, 840), (330, 640), (470, 840)], fill=(60, 68, 92, 255))
im.paste(layer, (0, 0), Image.composite(layer.split()[3], Image.new("L", (S, S), 0), mask))
im.resize((256, 256), Image.LANCZOS).save("assets/icon.png")
im.save("assets/icon.ico", sizes=[(16, 16), (32, 32), (48, 48), (64, 64), (128, 128), (256, 256)])

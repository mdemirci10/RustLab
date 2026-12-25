"""Writes the small pictures that t_images.m reads, with Pillow."""
from PIL import Image, ImageDraw

p = Image.new("P", (2, 2))
p.putpalette([0, 0, 0, 255, 0, 0, 0, 255, 0, 0, 0, 255])
p.putdata([0, 1, 2, 3])
p.save("palette.png", bits=2, transparency=0)
p.save("palette.tif", compression="tiff_lzw")

# Later frames cover only what changes and show the earlier ones through.
frames = [Image.new("RGB", (8, 8), "red")]
for box, color in [((2, 2, 3, 3), "blue"), ((5, 5, 6, 6), "lime")]:
    f = frames[-1].copy()
    ImageDraw.Draw(f).rectangle(box, fill=color)
    frames.append(f)
frames[0].save("moving.gif", save_all=True, append_images=frames[1:], duration=100, loop=0, disposal=1)

b = Image.new("1", (3, 2))
b.putdata([255, 0, 255, 0, 255, 255])
b.save("bilevel.bmp")

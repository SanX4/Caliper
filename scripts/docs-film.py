"""Joins the frames in .cache/film into docs/images/caliper.webp (needs Pillow).

    python scripts/docs-film.py [width] [quality]
"""
import json
import sys
from pathlib import Path

from PIL import Image, ImageChops

root = Path(__file__).resolve().parent.parent
film = root / ".cache/film"
width = int(sys.argv[1]) if len(sys.argv) > 1 else 960
quality = int(sys.argv[2]) if len(sys.argv) > 2 else 72
times = json.loads((film / "times.json").read_text())

frames, starts = [], []
for i, time in enumerate(times):
    if starts and time - starts[-1] < 38:
        continue
    picture = Image.open(film / f"{i:04}.jpg").convert("RGB")
    picture = picture.resize((width, round(picture.height * width / picture.width)), Image.LANCZOS)
    # A picture that stands still is kept once, for longer.
    if frames and max(high for _, high in ImageChops.difference(frames[-1], picture).getextrema()) < 14:
        continue
    frames.append(picture)
    starts.append(time)
lasts = [b - a for a, b in zip(starts, starts[1:] + [times[-1] + 900])]
out = root / "docs/images/caliper.webp"
frames[0].save(out, save_all=True, append_images=frames[1:], duration=lasts, loop=0, quality=quality, method=4)
print(f"{len(frames)} of {len(times)} frames, {sum(lasts) / 1000:.1f} s, {out.stat().st_size / 1e6:.1f} MB")

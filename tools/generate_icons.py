#!/usr/bin/env python3
"""Builds every icon asset of Caxi from assets/caxi-original.png.

    pip install pillow numpy scipy
    python tools/generate_icons.py

The original artwork has no alpha channel (opaque white background), which
would show up as a white square in the taskbar and tray. This script:

  1. makes the *outer* background transparent (flood fill from the border, so
     white areas *inside* the drawing - screws, blade highlight - stay white),
  2. recovers soft anti-aliased edges against the dark outline,
  3. trims the empty margin (so the art stays legible at 16 px),
  4. writes assets/caxi.ico (16,24,32,48,64,128,256), a 256 px PNG and raw
     RGBA blobs used by the window, the GUI and the tray icon.

The drawing itself is not modified.
"""
from pathlib import Path

import numpy as np
from PIL import Image
from scipy import ndimage

ROOT = Path(__file__).resolve().parent.parent
ASSETS = ROOT / "assets"
SIZES = [16, 24, 32, 48, 64, 128, 256]
WHITE_THRESHOLD = 235     # "background white" if all channels >= this
OUTLINE_LUMA = 25         # darkest outline value, used to un-blend edges
PADDING = 0.04            # transparent margin kept around the art


def remove_background(rgb: np.ndarray) -> np.ndarray:
    h, w, _ = rgb.shape
    whitish = (rgb >= WHITE_THRESHOLD).all(axis=2)
    labels, _ = ndimage.label(whitish)
    border = np.unique(np.concatenate([labels[0], labels[-1], labels[:, 0], labels[:, -1]]))
    border = border[border != 0]
    background = np.isin(labels, border)

    alpha = np.where(background, 0.0, 1.0)
    # Edge band: partially covered pixels next to the background.
    band = ndimage.binary_dilation(background, iterations=3) & ~background
    f = rgb.astype(float)
    minc = f.min(axis=2)
    est = np.clip((255.0 - minc) / (255.0 - OUTLINE_LUMA), 0.0, 1.0)
    a = np.where(band, est, alpha)
    # Only soften pixels that really are a blend with white (bright ones).
    a = np.where(band & (minc < 60), 1.0, a)
    a = np.clip(a, 0.0, 1.0)
    out = np.zeros((h, w, 4), dtype=float)
    safe = np.maximum(a, 1e-3)[..., None]
    un = (f - (1.0 - a)[..., None] * 255.0) / safe
    out[..., :3] = np.clip(np.where(band[..., None], un, f), 0, 255)
    out[..., 3] = a * 255.0
    return out.round().astype(np.uint8)


def trim_square(img: Image.Image) -> Image.Image:
    bbox = img.getchannel("A").point(lambda v: 255 if v > 8 else 0).getbbox()
    img = img.crop(bbox)
    side = int(max(img.size) * (1 + 2 * PADDING))
    canvas = Image.new("RGBA", (side, side), (0, 0, 0, 0))
    canvas.paste(img, ((side - img.width) // 2, (side - img.height) // 2))
    return canvas


def main() -> None:
    src = Image.open(ASSETS / "caxi-original.png").convert("RGB")
    rgba = Image.fromarray(remove_background(np.array(src)), "RGBA")
    master = trim_square(rgba).resize((512, 512), Image.LANCZOS)

    master.resize((256, 256), Image.LANCZOS).save(ASSETS / "caxi-256.png")
    master.save(ASSETS / "caxi.ico", format="ICO", sizes=[(s, s) for s in SIZES])
    for s in (32, 64, 256):
        (ASSETS / f"caxi-{s}.rgba").write_bytes(
            master.resize((s, s), Image.LANCZOS).tobytes()
        )
    print("generated:", ", ".join(sorted(p.name for p in ASSETS.iterdir())))


if __name__ == "__main__":
    main()

"""Makes the moving sample wallpapers in assets/moving out of the still ones: a video of the lake
and an animated GIF of rain over the city. Both end where they begin. Needs numpy, Pillow and ffmpeg."""
import os
import subprocess
import numpy as np
from PIL import Image

HERE = os.path.dirname(os.path.abspath(__file__))
OUT = os.path.join(HERE, "moving")
TAU = 2 * np.pi


def still(name, w, h):
    im = Image.open(os.path.join(HERE, "wallpapers", name + ".jpg")).convert("RGB").resize((w, h), Image.LANCZOS)
    return np.asarray(im, np.float32) / 255


def ffmpeg(name, w, h, fps, frames, *how):
    path = os.path.join(OUT, name)
    cmd = ["ffmpeg", "-y", "-loglevel", "error", "-f", "rawvideo", "-pix_fmt", "rgb24", "-s", f"{w}x{h}", "-r", str(fps), "-i", "-", *how, path]
    p = subprocess.Popen(cmd, stdin=subprocess.PIPE)
    for f in frames:
        p.stdin.write((np.clip(f, 0, 1) * 255 + 0.5).astype(np.uint8).tobytes())
    p.stdin.close()
    if p.wait():
        raise SystemExit("ffmpeg failed")
    print(path, os.path.getsize(path) // 1024, "KB")


def lake(w=1280, h=720, fps=30, secs=8):
    """Waves run towards the shore, stars twinkle, and one falls."""
    img = still("dusk-lake", w, h)
    rng = np.random.default_rng(4)
    shore = int(0.62 * h)
    n = h - shore
    d = np.arange(n, dtype=np.float32)[:, None] / n
    x = np.arange(w, dtype=np.float32)[None, :]
    stars = [(rng.integers(0, w), rng.integers(0, int(0.30 * h)), rng.integers(1, 4), rng.random()) for _ in range(110)]
    for i in range(fps * secs):
        t = i / (fps * secs)
        out = img.copy()
        # Far away the waves are narrow and close to each other.
        depth = 1 / (d + 0.06)
        wave = np.sin(depth * 9 + x / w * 5 + TAU * 3 * t) + 0.6 * np.sin(depth * 15 - x / w * 11 + TAU * 5 * t)
        wave += 0.5 * np.sin(depth * 4 + x / w * 23 - TAU * 2 * t)
        far = np.clip(d * 3, 0, 1)
        dx = wave * (0.8 + 7.0 * d) * far
        dy = 0.7 * wave * (0.4 + 2.4 * d) * far
        ys = np.clip(shore + d * n + dy, shore, h - 1.001)
        xs = np.clip(x + dx, 0, w - 1.001)
        y0, x0 = ys.astype(int), xs.astype(int)
        fy, fx = (ys - y0)[..., None], (xs - x0)[..., None]
        top = img[y0, x0] * (1 - fx) + img[y0, x0 + 1] * fx
        low = img[np.minimum(y0 + 1, h - 1), x0] * (1 - fx) + img[np.minimum(y0 + 1, h - 1), x0 + 1] * fx
        out[shore:] = (top * (1 - fy) + low * fy) * (1 + 0.05 * wave * far)[..., None]
        for sx, sy, k, phase in stars:
            v = 0.5 + 0.5 * np.sin(TAU * (k * t + phase))
            out[sy, sx] += 0.55 * v * (1 - sy / (0.34 * h))
        fall = (t - 0.55) / 0.10
        if 0 < fall < 1:
            for s in np.linspace(0, 1, 90):
                px, py = 0.20 * w + (fall * 0.22 - s * 0.07) * w, 0.07 * h + (fall * 0.22 - s * 0.07) * h
                a = (1 - s) ** 2 * np.sin(np.pi * fall)
                out[int(py), int(px)] += a * 0.8
                out[int(py) + 1, int(px)] += a * 0.35
        yield out


def rain(w=480, h=270, fps=15, secs=2):
    img = still("night-city", w, h)
    rng = np.random.default_rng(8)
    drops = [(rng.random(), rng.random(), rng.integers(2, 4), rng.uniform(5, 12), rng.uniform(0.10, 0.28)) for _ in range(150)]
    for i in range(fps * secs):
        t = i / (fps * secs)
        out = img.copy()
        for x, y, speed, length, light in drops:
            # Whole rounds, so that the end meets the beginning.
            head = ((y + speed * t) % 1.0) * (h + 20) - 10
            for s in np.arange(0, length):
                py, px = int(head - s), int(x * w - s * 0.18) % w
                if 0 <= py < h:
                    out[py, px] += light * (1 - s / length)
        yield out


if __name__ == "__main__":
    os.makedirs(OUT, exist_ok=True)
    ffmpeg("dusk-lake.mp4", 1280, 720, 30, lake(), "-c:v", "libx264", "-preset", "slow", "-crf", "24", "-pix_fmt", "yuv420p", "-colorspace", "bt709",
           "-color_primaries", "bt709", "-color_trc", "bt709", "-vf", "scale=out_color_matrix=bt709", "-threads", "2", "-movflags", "+faststart")
    ffmpeg("rain.gif", 480, 270, 15, rain(), "-vf", "split[a][b];[a]palettegen=max_colors=96[p];[b][p]paletteuse=dither=none", "-loop", "0")

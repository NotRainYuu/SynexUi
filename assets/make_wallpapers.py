"""Draws the sample wallpapers in assets/wallpapers. Needs numpy, scipy and Pillow."""
import os
import numpy as np
from PIL import Image
from scipy.ndimage import gaussian_filter, zoom

W, H = 2560, 1440
OUT = os.path.join(os.path.dirname(os.path.abspath(__file__)), "wallpapers")
Y, X = np.mgrid[0:H, 0:W].astype(np.float32)
U, V = X / W, Y / H


def hexc(s):
    return np.array([int(s[i:i + 2], 16) for i in (0, 2, 4)], np.float32) / 255


def ramp(t, stops):
    """Colour ramp; stops are (position, hex)."""
    p = [s[0] for s in stops]
    c = np.array([hexc(s[1]) for s in stops])
    return np.stack([np.interp(t, p, c[:, k]) for k in range(3)], -1).astype(np.float32)


def noise(rng, cells, octaves=5, gain=0.5):
    out, amp, total = np.zeros((H, W), np.float32), 1.0, 0.0
    for o in range(octaves):
        cx, cy = cells * 2 ** o, max(2, cells * 2 ** o * H // W)
        g = rng.random((cy + 4, cx + 4), np.float32)
        z = zoom(g, (H / cy, W / cx), order=3)[:H, :W]
        out += amp * z
        total += amp
        amp *= gain
    return out / total


def save(name, img, rng):
    img = img + rng.normal(0, 0.006, img.shape[:2])[..., None]
    path = os.path.join(OUT, name + ".jpg")
    Image.fromarray((np.clip(img, 0, 1) * 255).astype(np.uint8)).save(path, quality=90)
    print(path)


def ridge(rng, base, amp, rough):
    x = np.zeros(W, np.float32)
    a, n = 1.0, 3
    while n < W // 4:
        k = rng.random(n + 4)
        x += a * np.interp(np.linspace(0, n, W), np.arange(n + 4), k)
        a *= rough
        n *= 2
    x = (x - x.min()) / (x.max() - x.min())
    return base - amp * gaussian_filter(x, 1.2)


def lake(seed=5):
    """Mountains at dusk, mirrored in a lake."""
    rng = np.random.default_rng(seed)
    horizon = 0.62
    t = np.clip(V / horizon, 0, 1)
    img = ramp(t, [(0, "14163c"), (0.35, "4a3a86"), (0.62, "c2578f"), (0.85, "ff9b6b"), (1, "ffd59a")])
    sun = np.hypot((U - 0.63) * W / H, V - 0.50)
    img += hexc("ffb27a") * np.exp(-sun * 5.5)[..., None] * 0.55
    # Its red is above 1, like that of the sky around it, or the mirror image would be greyer than the water.
    img = np.where((sun < 0.045)[..., None], hexc("ffe2a8") * np.array([1.35, 1, 1], np.float32), img)
    clouds = noise(rng, 5, 6)
    streak = np.clip((clouds - 0.50) * 5, 0, 1) * np.exp(-((V - 0.30) / 0.13) ** 2)
    img = img * (1 - 0.55 * streak[..., None]) + ramp(t, [(0, "3a2f70"), (1, "ff7f7a")]) * 0.55 * streak[..., None]
    stars = (rng.random((H, W)) > 0.99965) * np.clip(0.42 - V, 0, 1) * 2.6
    img += gaussian_filter(stars.astype(np.float32), 0.9)[..., None] * 4
    layers = [(0.60, 0.26, 0.55, "7a4a86"), (0.61, 0.17, 0.52, "4b3170"), (0.622, 0.09, 0.50, "271d4c")]
    grain = noise(rng, 90, 3)
    for base, amp, rough, col in layers:
        r = ridge(rng, base, amp, rough)[None, :]
        m = np.clip((V - r) * H / 1.6, 0, 1) * (V < horizon)
        shade = 0.80 + 0.42 * grain + 0.35 * np.clip(1 - (V - r) * 9, 0, 1) * 0.5
        img = img * (1 - m[..., None]) + hexc(col) * shade[..., None] * m[..., None]
    h = int(horizon * H)
    depth = np.arange(H - h)
    wob = (np.sin(depth[:, None] * 0.55 + noise(rng, 14, 2)[h:] * 22) * (1 + depth[:, None] * 0.035)).astype(int)
    src = np.clip(h - 1 - (depth[:, None] * 0.92).astype(int) + wob // 2, 0, h - 1)
    refl = img[src, np.clip(np.arange(W)[None, :] + wob, 0, W - 1)]
    refl = gaussian_filter(refl, (1.4, 3.0, 0))
    img[h:] = refl * 0.78 + hexc("10183c") * 0.14
    save("dusk-lake", img, rng)


def petals(seed=11):
    """Overlapping translucent petals: many crisp curved edges."""
    rng = np.random.default_rng(seed)
    img = ramp(V * 0.6 + U * 0.4, [(0, "fbe9f3"), (0.5, "f6c9dd"), (1, "c9c4f4")])
    cols = ["ff5c8a", "ff8a5c", "ffc45c", "8f6bff", "4fa8ff", "39d0b8", "ff6fc4"]
    for i in range(64):
        cx, cy = rng.uniform(-0.05, 1.05) * W, rng.uniform(-0.05, 1.05) * H
        L, B = rng.uniform(260, 640), rng.uniform(90, 230)
        a = rng.uniform(0, 2 * np.pi)
        dx, dy = X - cx, Y - cy
        u = (dx * np.cos(a) + dy * np.sin(a)) / L
        v = (-dx * np.sin(a) + dy * np.cos(a)) / B
        width = np.sqrt(np.clip(1 - u * u, 0, 1)) * (0.62 + 0.38 * u)
        d = (width - np.abs(v + 0.16 * np.sin(u * 2.4))) * B
        m = np.clip(d / 1.5, 0, 1)
        fall = np.exp(-np.clip(-d, 0, None) / 26) * (np.abs(u) < 1.05) * 0.16
        img *= (1 - fall * (1 - m))[..., None]
        c = hexc(cols[i % len(cols)])
        light = 0.58 + 0.42 * np.clip(0.5 + 0.5 * u - 0.25 * v, 0, 1)
        vein = 0.05 * np.sin(v * 16 + u * 3) * np.clip(d / 30, 0, 1)
        body = c * light[..., None] + 0.28 * np.exp(-np.clip(d, 0, None) / 7)[..., None] + vein[..., None]
        k = (0.86 * m)[..., None]
        img = img * (1 - k) + body * k
    save("petals", img, rng)


def city(seed=3):
    """Rainy night street: dark, with sharp points of light."""
    rng = np.random.default_rng(seed)
    img = ramp(V, [(0, "070a18"), (0.55, "14183a"), (1, "0a0c1c")])
    glow = np.zeros_like(img)
    cols = ["ffb35c", "ff5c6c", "5cc8ff", "b58cff", "ffe6b0", "4dffc3"]
    x = -20
    while x < W:
        w, top = rng.integers(70, 190), rng.uniform(0.14, 0.52)
        y0, y1 = int(top * H), int(0.70 * H)
        img[y0:y1, max(x, 0):x + w] = hexc("0d1126") * rng.uniform(0.7, 1.7)
        c = hexc(cols[rng.integers(len(cols))])
        for yy in range(y0 + 14, y1 - 12, 20):
            for xx in range(max(x, 0) + 10, min(x + w - 10, W - 10), 16):
                if rng.random() < 0.38:
                    img[yy:yy + 9, xx:xx + 7] = c * rng.uniform(0.45, 1.0) + 0.08
        x += w + rng.integers(0, 14)
    for _ in range(90):
        cx, cy, r = rng.uniform(0, W), rng.normal(0.70, 0.045) * H, rng.uniform(9, 52)
        d = np.hypot(X - cx, Y - cy)
        c = hexc(cols[rng.integers(len(cols))])
        disc = np.clip((r - d) / 1.6, 0, 1) * (0.55 + 0.45 * np.clip(d / r, 0, 1) ** 4)
        glow += c * disc[..., None] * 0.42
    img += glow
    h = int(0.72 * H)
    below = img[:h][::-1][: H - h]
    wet = gaussian_filter(below, (16, 2.2, 0))
    img[h:] = img[h:] * 0.35 + wet[: H - h] * 0.80
    img += gaussian_filter(np.clip(img - 0.55, 0, 1), (14, 14, 0)) * 1.1
    save("night-city", img, rng)


def dunes(seed=21):
    """Bright sand dunes, for the light theme."""
    rng = np.random.default_rng(seed)
    img = ramp(V, [(0, "9fd0ee"), (0.38, "e6f1f4"), (0.5, "fdeedd")])
    for i in range(7):
        k = i / 6
        r = gaussian_filter(ridge(rng, 0.44 + 0.105 * i, 0.10 + 0.05 * k, 0.30), 26)[None, :]
        d = (V - r)
        m = np.clip(d * H / 1.6, 0, 1)
        slope = np.gradient(r[0])[None, :] * W / 8
        lit = np.clip(0.62 - slope * 1.5, 0, 1)
        c = hexc("f7d9ae") * lit[..., None] + hexc("c9875a") * (1 - lit)[..., None]
        ripple = 0.035 * np.sin((V * 900 + np.sin(U * 26 + i) * 9 + r * 700) * (0.55 + 0.25 * k)) * k
        c = c * (1 - 0.25 * np.clip(d * 3, 0, 1))[..., None] + ripple[..., None]
        haze = (1 - k) * 0.5
        c = c * (1 - haze) + hexc("fbeee2") * haze
        img = img * (1 - m[..., None]) + c * m[..., None]
    save("dunes", img, rng)


if __name__ == "__main__":
    import sys
    from concurrent.futures import ProcessPoolExecutor
    os.makedirs(OUT, exist_ok=True)
    with ProcessPoolExecutor(4) as ex:
        for f in [ex.submit(fn) for fn in (lake, petals, city, dunes)]:
            f.result()

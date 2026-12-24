"""
Generate Official OrbyNotes Brand Identity V1.0 master SVGs, transparent PNG exports,
multi-size Windows ICO, Android launcher & adaptive icon assets, splash screens, and Web assets.
Uses mathematical vector SVGs + 4x supersampled Pillow rendering (never fake vectors from raster).
"""

from pathlib import Path
from PIL import Image, ImageDraw, ImageFont

ROOT = Path(__file__).resolve().parent.parent
BRANDING = ROOT / "branding"
TAURI_ICONS = ROOT / "src-tauri" / "icons"
PUBLIC_DIR = ROOT / "public"
ANDROID_RES = ROOT / "apps" / "mobile" / "android" / "app" / "src" / "main" / "res"

DARK_BG = "#070D1B"
NAVY_SURFACE = "#0D172B"
BORDER_COLOR = "#243758"
ELECTRIC_BLUE = "#1685FF"
ELECTRIC_CYAN = "#00D4FF"
PURPLE = "#9B72FF"
WHITE = "#F4F7FF"


def ensure_dirs() -> None:
    for sub in [
        "source",
        "logo",
        "icons",
        "windows",
        "android",
        "splash",
        "web",
        "social",
        "guidelines",
    ]:
        (BRANDING / sub).mkdir(parents=True, exist_ok=True)
    TAURI_ICONS.mkdir(parents=True, exist_ok=True)
    PUBLIC_DIR.mkdir(parents=True, exist_ok=True)
    for d in ["mipmap-mdpi", "mipmap-hdpi", "mipmap-xhdpi", "mipmap-xxhdpi", "mipmap-xxxhdpi", "mipmap-anydpi-v26", "drawable", "drawable-v21"]:
        (ANDROID_RES / d).mkdir(parents=True, exist_ok=True)


def symbol_svg(*, dark: bool = True, monochrome: bool = False) -> str:
    bg = NAVY_SURFACE if dark else "#FFFFFF"
    border = BORDER_COLOR if dark else "#CBD7E8"
    blue = (WHITE if dark else DARK_BG) if monochrome else ELECTRIC_BLUE
    cyan = (WHITE if dark else DARK_BG) if monochrome else ELECTRIC_CYAN
    core = WHITE if dark else DARK_BG
    return f"""<svg width="512" height="512" viewBox="0 0 64 64" fill="none" xmlns="http://www.w3.org/2000/svg">
  <rect x="4" y="4" width="56" height="56" rx="15" fill="{bg}" stroke="{border}" stroke-width="2"/>
  <ellipse cx="32" cy="32" rx="19" ry="10.5" transform="rotate(-28 32 32)" stroke="{blue}" stroke-width="3.6" stroke-linecap="round"/>
  <ellipse cx="32" cy="32" rx="19" ry="10.5" transform="rotate(28 32 32)" stroke="{cyan}" stroke-width="3.2" stroke-linecap="round"/>
  <circle cx="32" cy="32" r="5.4" fill="{core}"/>
  <circle cx="48.5" cy="23.5" r="3" fill="{cyan}"/>
</svg>
"""


def horizontal_svg(*, dark: bool = True) -> str:
    text = WHITE if dark else DARK_BG
    sub = "#A9B9D3" if dark else "#3E506E"
    bg = DARK_BG if dark else "#F4F7FB"
    border = BORDER_COLOR if dark else "#CBD7E8"
    return f"""<svg width="360" height="84" viewBox="0 0 360 84" fill="none" xmlns="http://www.w3.org/2000/svg">
  <rect x="1" y="1" width="358" height="82" rx="14" fill="{bg}" stroke="{border}" stroke-width="1.5"/>
  <g transform="translate(14,10)">
    <rect x="4" y="4" width="56" height="56" rx="15" fill="{NAVY_SURFACE if dark else '#FFFFFF'}" stroke="{border}" stroke-width="2"/>
    <ellipse cx="32" cy="32" rx="19" ry="10.5" transform="rotate(-28 32 32)" stroke="{ELECTRIC_BLUE}" stroke-width="3.6" stroke-linecap="round"/>
    <ellipse cx="32" cy="32" rx="19" ry="10.5" transform="rotate(28 32 32)" stroke="{ELECTRIC_CYAN}" stroke-width="3.2" stroke-linecap="round"/>
    <circle cx="32" cy="32" r="5.4" fill="{text}"/>
    <circle cx="48.5" cy="23.5" r="3" fill="{ELECTRIC_CYAN}"/>
  </g>
  <text x="90" y="40" fill="{text}" font-family="Inter, Segoe UI, sans-serif" font-size="24" font-weight="700">OrbyNotes</text>
  <text x="90" y="60" fill="{sub}" font-family="Inter, Segoe UI, sans-serif" font-size="11.5" font-weight="500">Capture • Organize • Learn • Achieve</text>
</svg>
"""


def vertical_svg(*, dark: bool = True) -> str:
    text = WHITE if dark else DARK_BG
    sub = "#A9B9D3" if dark else "#3E506E"
    bg = DARK_BG if dark else "#F4F7FB"
    border = BORDER_COLOR if dark else "#CBD7E8"
    return f"""<svg width="240" height="220" viewBox="0 0 240 220" fill="none" xmlns="http://www.w3.org/2000/svg">
  <rect x="2" y="2" width="236" height="216" rx="20" fill="{bg}" stroke="{border}" stroke-width="1.5"/>
  <g transform="translate(56,22) scale(2)">
    <rect x="4" y="4" width="56" height="56" rx="15" fill="{NAVY_SURFACE if dark else '#FFFFFF'}" stroke="{border}" stroke-width="1.5"/>
    <ellipse cx="32" cy="32" rx="19" ry="10.5" transform="rotate(-28 32 32)" stroke="{ELECTRIC_BLUE}" stroke-width="3.6" stroke-linecap="round"/>
    <ellipse cx="32" cy="32" rx="19" ry="10.5" transform="rotate(28 32 32)" stroke="{ELECTRIC_CYAN}" stroke-width="3.2" stroke-linecap="round"/>
    <circle cx="32" cy="32" r="5.4" fill="{text}"/>
    <circle cx="48.5" cy="23.5" r="3" fill="{ELECTRIC_CYAN}"/>
  </g>
  <text x="120" y="176" text-anchor="middle" fill="{text}" font-family="Inter, Segoe UI, sans-serif" font-size="22" font-weight="700">OrbyNotes</text>
  <text x="120" y="198" text-anchor="middle" fill="{sub}" font-family="Inter, Segoe UI, sans-serif" font-size="11" font-weight="500">Capture • Organize • Learn • Achieve</text>
</svg>
"""


def draw_orbital_png(size: int, *, transparent_bg: bool = False, monochrome: bool = False) -> Image.Image:
    scale = 4
    s = size * scale
    img = Image.new("RGBA", (s, s), (0, 0, 0, 0))
    draw = ImageDraw.Draw(img)

    pad = int(s * 0.06)
    rad = int(s * 0.22)
    if not transparent_bg:
        draw.rounded_rectangle(
            [pad, pad, s - pad, s - pad],
            radius=rad,
            fill=(13, 23, 43, 255),
            outline=(36, 55, 88, 255),
            width=max(2, s // 32),
        )

    blue_col = (244, 247, 255, 255) if monochrome else (22, 133, 255, 255)
    cyan_col = (244, 247, 255, 255) if monochrome else (0, 212, 255, 255)
    core_col = (244, 247, 255, 255)

    # Render rotated elliptical orbital rings cleanly on separate layers
    ring_w = max(2, int(s * 0.056))
    for angle, col in [(-28, blue_col), (28, cyan_col)]:
        layer = Image.new("RGBA", (s, s), (0, 0, 0, 0))
        ld = ImageDraw.Draw(layer)
        rx = int(s * 0.30)
        ry = int(s * 0.16)
        cx = cy = s // 2
        ld.ellipse([cx - rx, cy - ry, cx + rx, cy + ry], outline=col, width=ring_w)
        rotated = layer.rotate(angle, resample=Image.Resampling.BICUBIC)
        img = Image.alpha_composite(img, rotated)

    draw = ImageDraw.Draw(img)
    cr = max(3, int(s * 0.088))
    cx = cy = s // 2
    draw.ellipse([cx - cr, cy - cr, cx + cr, cy + cr], fill=core_col)

    # Orbital satellite node
    nx, ny = int(s * 0.74), int(s * 0.37)
    nr = max(2, int(s * 0.048))
    draw.ellipse([nx - nr, ny - nr, nx + nr, ny + nr], fill=cyan_col)

    return img.resize((size, size), Image.Resampling.LANCZOS)


def generate_splash_png(path: Path, dark: bool) -> None:
    w, h = 1080, 1920
    bg = (7, 13, 27, 255) if dark else (244, 247, 251, 255)
    fg = (244, 247, 255, 255) if dark else (13, 23, 43, 255)
    sub = (169, 185, 211, 255) if dark else (62, 80, 110, 255)
    canvas = Image.new("RGBA", (w, h), bg)
    icon = draw_orbital_png(280, transparent_bg=not dark)
    canvas.alpha_composite(icon, ((w - 280) // 2, h // 2 - 260))

    draw = ImageDraw.Draw(canvas)
    try:
        font_title = ImageFont.truetype("arialbd.ttf", 56)
        font_sub = ImageFont.truetype("arial.ttf", 28)
    except Exception:
        font_title = ImageFont.load_default()
        font_sub = ImageFont.load_default()

    draw.text((w // 2, h // 2 + 70), "OrbyNotes", fill=fg, anchor="mm", font=font_title)
    draw.text((w // 2, h // 2 + 130), "Capture • Organize • Learn • Achieve", fill=sub, anchor="mm", font=font_sub)
    canvas.convert("RGB").save(path, format="PNG")


def main() -> None:
    ensure_dirs()

    # Master Vector SVGs
    (BRANDING / "source" / "orbynotes-symbol-dark.svg").write_text(symbol_svg(dark=True), encoding="utf-8")
    (BRANDING / "source" / "orbynotes-symbol-light.svg").write_text(symbol_svg(dark=False), encoding="utf-8")
    (BRANDING / "source" / "orbynotes-symbol-mono.svg").write_text(symbol_svg(dark=True, monochrome=True), encoding="utf-8")
    (BRANDING / "logo" / "orbynotes-horizontal-dark.svg").write_text(horizontal_svg(dark=True), encoding="utf-8")
    (BRANDING / "logo" / "orbynotes-horizontal-light.svg").write_text(horizontal_svg(dark=False), encoding="utf-8")
    (BRANDING / "logo" / "orbynotes-vertical-dark.svg").write_text(vertical_svg(dark=True), encoding="utf-8")
    (BRANDING / "logo" / "orbynotes-vertical-light.svg").write_text(vertical_svg(dark=False), encoding="utf-8")
    (BRANDING / "web" / "favicon.svg").write_text(symbol_svg(dark=True), encoding="utf-8")
    (PUBLIC_DIR / "logo.svg").write_text(symbol_svg(dark=True), encoding="utf-8")

    # Windows & Desktop PNG + multi-size ICO
    icon_512 = draw_orbital_png(512)
    icon_256 = draw_orbital_png(256)
    icon_128 = draw_orbital_png(128)
    icon_32 = draw_orbital_png(32)
    icon_16 = draw_orbital_png(16)
    icon_180 = draw_orbital_png(180)

    icon_512.save(BRANDING / "icons" / "orbynotes-512.png")
    icon_256.save(BRANDING / "windows" / "orbynotes-256.png")
    icon_128.save(TAURI_ICONS / "128x128.png")
    icon_32.save(TAURI_ICONS / "32x32.png")
    icon_256.save(TAURI_ICONS / "icon.png")
    icon_256.save(
        TAURI_ICONS / "icon.ico",
        format="ICO",
        sizes=[(16, 16), (24, 24), (32, 32), (48, 48), (64, 64), (128, 128), (256, 256)],
    )
    icon_256.save(
        BRANDING / "windows" / "orbynotes.ico",
        format="ICO",
        sizes=[(16, 16), (24, 24), (32, 32), (48, 48), (64, 64), (128, 128), (256, 256)],
    )

    # Web icons + Social OG Image
    icon_16.save(PUBLIC_DIR / "favicon-16x16.png")
    icon_32.save(PUBLIC_DIR / "favicon-32x32.png")
    icon_180.save(PUBLIC_DIR / "apple-touch-icon.png")
    icon_32.save(BRANDING / "web" / "favicon-32x32.png")
    icon_16.save(BRANDING / "web" / "favicon-16x16.png")
    icon_180.save(BRANDING / "web" / "apple-touch-icon.png")

    og = Image.new("RGBA", (1200, 630), (7, 13, 27, 255))
    og.alpha_composite(draw_orbital_png(220), (110, 205))
    og_draw = ImageDraw.Draw(og)
    try:
        og_t = ImageFont.truetype("arialbd.ttf", 64)
        og_s = ImageFont.truetype("arial.ttf", 30)
    except Exception:
        og_t = ImageFont.load_default()
        og_s = ImageFont.load_default()
    og_draw.text((380, 255), "OrbyNotes", fill=(244, 247, 255, 255), font=og_t)
    og_draw.text((380, 340), "Capture • Organize • Learn • Achieve", fill=(0, 212, 255, 255), font=og_s)
    og.convert("RGB").save(BRANDING / "social" / "og-image-1200x630.png")

    # Android Launcher densities + Adaptive foreground + Monochrome notification icon + Play Store 512
    android_sizes = {
        "mipmap-mdpi": 48,
        "mipmap-hdpi": 72,
        "mipmap-xhdpi": 96,
        "mipmap-xxhdpi": 144,
        "mipmap-xxxhdpi": 192,
    }
    for folder, px in android_sizes.items():
        draw_orbital_png(px).save(ANDROID_RES / folder / "ic_launcher.png")

    draw_orbital_png(432, transparent_bg=True).save(ANDROID_RES / "drawable" / "ic_launcher_foreground.png")
    draw_orbital_png(96, transparent_bg=True, monochrome=True).save(ANDROID_RES / "drawable" / "ic_stat_orbynotes.png")
    icon_512.save(BRANDING / "android" / "playstore-icon-512x512.png")

    # Adaptive Icon XML + Notification & Splash drawables
    (ANDROID_RES / "mipmap-anydpi-v26" / "ic_launcher.xml").write_text(
        """<?xml version="1.0" encoding="utf-8"?>
<adaptive-icon xmlns:android="http://schemas.android.com/apk/res/android">
    <background android:drawable="@color/orby_ic_background"/>
    <foreground android:drawable="@drawable/ic_launcher_foreground"/>
</adaptive-icon>
""",
        encoding="utf-8",
    )
    (ANDROID_RES / "values" / "colors.xml").write_text(
        """<?xml version="1.0" encoding="utf-8"?>
<resources>
    <color name="orby_ic_background">#070D1B</color>
</resources>
""",
        encoding="utf-8",
    )

    # Splash screen PNGs
    generate_splash_png(BRANDING / "splash" / "splash-dark-1080x1920.png", dark=True)
    generate_splash_png(BRANDING / "splash" / "splash-light-1080x1920.png", dark=False)
    icon_256.save(ANDROID_RES / "drawable" / "splash_logo.png")

    (BRANDING / "guidelines" / "BRAND_GUIDELINES.md").write_text(
        """# OrbyNotes Official Brand Identity V1.0

- **Name:** OrbyNotes
- **Tagline:** Capture • Organize • Learn • Achieve
- **Primary Colors:** Deep Navy `#070D1B`, Surface Navy `#0D172B`, Card `#111E36`, Border `#243758`, Electric Blue `#1685FF`, Cyan `#00D4FF`, Purple `#9B72FF`, White `#F4F7FF`.
- **Master Assets:** `branding/source/*.svg` (true geometric vectors), `branding/logo/*.svg`, `branding/windows/orbynotes.ico`, `branding/android/playstore-icon-512x512.png`, `branding/web/*`, `branding/splash/*`.
- **Usage:** Maintain clear padding (`>= 10%`), never distort ellipse orbital rings, and use monochrome white/navy marks in notification bars.
""",
        encoding="utf-8",
    )
    print("Generated all OrbyNotes Official Brand Identity V1.0 assets cleanly.")


if __name__ == "__main__":
    main()

"""Generates the PoolAuPot app icon source (poule-au-pot + tirage au sort motif).

Requires Pillow: pip install Pillow
Run: python draw_icon.py
Produces icon_1024.png in the same directory. Regenerate the full
cross-platform icon set from it with:
  npx tauri icon src-tauri/icons/source/icon_1024.png
"""

from PIL import Image, ImageDraw

SIZE = 1024
CANVAS = (SIZE, SIZE)

TEAL = (15, 118, 110, 255)
TEAL_DARK = (10, 90, 84, 255)
CREAM = (250, 242, 227, 255)
CREAM_SHADOW = (222, 205, 173, 255)
AMBER = (183, 121, 31, 255)
AMBER_DARK = (122, 79, 20, 255)
RED = (180, 35, 24, 255)
CHARCOAL = (29, 36, 48, 255)
WHITE = (255, 255, 255, 255)


def rounded_square_backdrop(draw: ImageDraw.ImageDraw) -> None:
    margin = 56
    draw.rounded_rectangle(
        (margin, margin, SIZE - margin, SIZE - margin),
        radius=210,
        fill=TEAL,
    )
    # subtle inner rim for depth
    draw.rounded_rectangle(
        (margin, margin, SIZE - margin, SIZE - margin),
        radius=210,
        outline=TEAL_DARK,
        width=6,
    )


def steam(draw: ImageDraw.ImageDraw) -> None:
    for cx, w in ((335, 130), (700, 130)):
        draw.arc((cx - w // 2, 140, cx + w // 2, 140 + w), start=200, end=340, fill=(255, 255, 255, 150), width=16)
        draw.arc((cx - w // 2 + 16, 190, cx + w // 2 - 16, 190 + w - 32), start=200, end=340, fill=(255, 255, 255, 110), width=14)


def pot(draw: ImageDraw.ImageDraw) -> None:
    # three feet
    for cx in (365, 512, 659):
        draw.rounded_rectangle((cx - 34, 792, cx + 34, 852), radius=18, fill=AMBER_DARK)

    # body
    body_box = (232, 430, 792, 800)
    draw.ellipse(body_box, fill=CREAM, outline=AMBER_DARK, width=12)

    # body shading (lower crescent)
    draw.pieslice((260, 470, 764, 800), start=20, end=160, fill=CREAM_SHADOW)

    # handles (two rings)
    for cx in (222, 802):
        draw.ellipse((cx - 46, 540, cx + 46, 632), outline=AMBER_DARK, width=22)
        draw.ellipse((cx - 46, 540, cx + 46, 632), outline=TEAL, width=8)

    # rim
    draw.ellipse((246, 392, 778, 470), fill=AMBER, outline=AMBER_DARK, width=10)
    draw.ellipse((276, 404, 748, 452), fill=CREAM_SHADOW)


def hen(draw: ImageDraw.ImageDraw) -> None:
    # body peeking above the rim
    draw.ellipse((388, 176, 672, 440), fill=WHITE, outline=AMBER_DARK, width=10)

    # comb (three bumps)
    for cx, r in ((486, 32), (530, 44), (574, 32)):
        draw.ellipse((cx - r, 128 - r, cx + r, 128 + r), fill=RED, outline=AMBER_DARK, width=4)

    # beak
    draw.polygon([(636, 300), (700, 284), (636, 260)], fill=AMBER, outline=AMBER_DARK)

    # wattle, hanging just below the beak
    draw.ellipse((610, 316, 646, 366), fill=RED, outline=AMBER_DARK, width=4)

    # eye
    draw.ellipse((560, 246, 588, 274), fill=CHARCOAL)
    draw.ellipse((568, 252, 580, 264), fill=WHITE)


def die(base: Image.Image) -> None:
    d = Image.new("RGBA", (260, 260), (0, 0, 0, 0))
    dd = ImageDraw.Draw(d)
    dd.rounded_rectangle((10, 10, 250, 250), radius=44, fill=WHITE, outline=CHARCOAL, width=12)
    pip_r = 20
    positions = [(70, 70), (190, 70), (70, 190), (190, 190), (130, 130)]
    for px, py in positions:
        dd.ellipse((px - pip_r, py - pip_r, px + pip_r, py + pip_r), fill=RED)

    d = d.rotate(-16, resample=Image.BICUBIC, expand=True)
    base.alpha_composite(d, (700, 610))


def main() -> None:
    image = Image.new("RGBA", CANVAS, (0, 0, 0, 0))
    draw = ImageDraw.Draw(image)

    rounded_square_backdrop(draw)
    steam(draw)
    pot(draw)
    hen(draw)
    die(image)

    image.save("icon_1024.png")
    print("wrote icon_1024.png", image.size)


if __name__ == "__main__":
    main()

from pathlib import Path
from PIL import Image, ImageDraw, ImageFont, ImageFilter

ROOT = Path(__file__).resolve().parent.parent
ASSETS = ROOT / "assets"
DOCS = ROOT / "docs" / "assets"
DOCS.mkdir(parents=True, exist_ok=True)

BG = "#101218"
INK = "#f5f2ea"
MUTED = "#9aa0ae"
CORAL = "#ef6f5e"
AMBER = "#e2a03f"
FERN = "#57a773"
SKY = "#4f91d6"
LINE = "#2b303b"

FONT_BOLD = "C:/Windows/Fonts/segoeuib.ttf"
FONT_SEMI = "C:/Windows/Fonts/seguisb.ttf"
FONT_REG = "C:/Windows/Fonts/segoeui.ttf"


def font(path, size):
    return ImageFont.truetype(path, size)


def rounded_image(image, size, radius):
    image = image.convert("RGBA")
    image.thumbnail(size, Image.LANCZOS)
    canvas = Image.new("RGBA", size, (0, 0, 0, 0))
    x = (size[0] - image.width) // 2
    y = (size[1] - image.height) // 2
    canvas.paste(image, (x, y), image)
    mask = Image.new("L", size, 0)
    ImageDraw.Draw(mask).rounded_rectangle([0, 0, size[0] - 1, size[1] - 1], radius=radius, fill=255)
    canvas.putalpha(mask)
    return canvas


W, H = 1200, 630
card = Image.new("RGB", (W, H), BG)
draw = ImageDraw.Draw(card, "RGBA")

# Ambient color fields.
glow = Image.new("RGBA", (W, H), (0, 0, 0, 0))
gd = ImageDraw.Draw(glow)
gd.ellipse([-220, -260, 560, 300], fill=(239, 111, 94, 56))
gd.ellipse([700, -280, 1380, 260], fill=(79, 145, 214, 44))
gd.ellipse([520, 420, 1240, 900], fill=(87, 167, 115, 32))
glow = glow.filter(ImageFilter.GaussianBlur(95))
card = Image.alpha_composite(card.convert("RGBA"), glow).convert("RGB")
draw = ImageDraw.Draw(card, "RGBA")

# Dot grid.
for y in range(28, H, 28):
    for x in range(28, W, 28):
        draw.ellipse([x - 1, y - 1, x + 1, y + 1], fill=(255, 255, 255, 18))

# Icon.
icon = Image.open(ASSETS / "mindle_icon.png").convert("RGBA")
icon = icon.resize((92, 92), Image.LANCZOS)
card.paste(icon, (74, 70), icon)

# Wordmark.
draw.text((186, 70), "Mindle", font=font(FONT_BOLD, 62), fill=INK)
word_w = draw.textlength("Mindle", font=font(FONT_BOLD, 62))
draw.ellipse([186 + word_w + 8, 118, 186 + word_w + 22, 132], fill=CORAL)

# Copy.
draw.text((78, 208), "A calmer way to get things done.", font=font(FONT_SEMI, 35), fill=INK)
draw.multiline_text(
    (80, 270),
    "A native to-do mindmap for Windows.\nBuilt in Rust. Local-first. No account.",
    font=font(FONT_REG, 21),
    fill=MUTED,
    spacing=8,
)

# Chips.
def chip(x, y, label, color):
    f = font(FONT_SEMI, 15)
    w = int(draw.textlength(label, font=f)) + 28
    draw.rounded_rectangle([x, y, x + w, y + 34], radius=17, fill=(255, 255, 255, 12), outline=(255, 255, 255, 34), width=1)
    draw.ellipse([x + 11, y + 14, x + 17, y + 20], fill=color)
    draw.text((x + 24, y + 8), label, font=f, fill=INK)
    return w

chip(80, 360, "v1.0.0", CORAL)
chip(190, 360, "Windows 10 / 11", SKY)
chip(354, 360, "Free", FERN)

# Screenshot panel.
shot = Image.open(ASSETS / "screenshot.png").convert("RGB")
panel_size = (540, 366)
shot = rounded_image(shot, panel_size, 18)
# Shadow and frame behind it.
shadow = Image.new("RGBA", (W, H), (0, 0, 0, 0))
sd = ImageDraw.Draw(shadow)
sd.rounded_rectangle([608, 118, 608 + 540, 118 + 390], radius=22, fill=(0, 0, 0, 130))
shadow = shadow.filter(ImageFilter.GaussianBlur(24))
card = Image.alpha_composite(card.convert("RGBA"), shadow).convert("RGB")
draw = ImageDraw.Draw(card, "RGBA")
draw.rounded_rectangle([608, 104, 608 + 540, 104 + 382], radius=21, fill=(26, 29, 36, 255), outline=LINE, width=1)
card.paste(shot, (608, 112), shot)
draw = ImageDraw.Draw(card, "RGBA")
draw.text((850, 500), "Right-click a card for actions.", font=font(FONT_REG, 15), fill=MUTED)

# Footer.
draw.line([74, 552, 1126, 552], fill=(255, 255, 255, 24), width=1)
draw.text((78, 570), "github.com/hpa25/mindle", font=font(FONT_SEMI, 18), fill=MUTED)
footer = "Built with Rust + egui"
fw = draw.textlength(footer, font=font(FONT_SEMI, 15))
draw.text((1126 - fw, 573), footer, font=font(FONT_SEMI, 15), fill=MUTED)

card.save(ASSETS / "social-card.png")
card.save(DOCS / "social-card.png")

# Docs images.
icon256 = Image.open(ASSETS / "mindle_icon.png").convert("RGBA").resize((256, 256), Image.LANCZOS)
icon256.save(DOCS / "icon.png")
shot_wide = Image.open(ASSETS / "screenshot.png").convert("RGB")
shot_wide.save(DOCS / "screenshot.png")

print("wrote", ASSETS / "social-card.png")
print("wrote docs assets to", DOCS)

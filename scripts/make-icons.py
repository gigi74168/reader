"""Génère les icônes de Reader (à relancer seulement si le dessin change).

Dessin sobre : un carré arrondi terracotta, une bulle de parole couleur papier
et trois ondes sonores. Produit :
  assets/icon.png       256×256 (AppImage, .deb)
  assets/icon.ico       16 → 256 (installeur et exe Windows)
  assets/icon-32.rgba   données brutes pour l'icône de notification
  assets/icon-64.rgba
Usage : python3 scripts/make-icons.py   (nécessite Pillow)
"""
from pathlib import Path
from PIL import Image, ImageDraw

OUT = Path(__file__).resolve().parent.parent / "assets"
BG = (192, 82, 42, 255)      # terracotta (accent de la charte « Style Paul »)
FG = (253, 250, 246, 255)    # surface papier


def draw(size: int) -> Image.Image:
    s = 4  # suréchantillonnage pour des bords lisses
    n = size * s
    img = Image.new("RGBA", (n, n), (0, 0, 0, 0))
    d = ImageDraw.Draw(img)
    d.rounded_rectangle([0, 0, n - 1, n - 1], radius=int(n * 0.22), fill=BG)
    # Bulle de parole (à gauche) avec sa petite pointe.
    bx0, by0, bx1, by1 = n * 0.16, n * 0.26, n * 0.52, n * 0.62
    d.rounded_rectangle([bx0, by0, bx1, by1], radius=int(n * 0.08), fill=FG)
    d.polygon([(n * 0.22, by1 - 1), (n * 0.34, by1 - 1), (n * 0.20, n * 0.76)], fill=FG)
    # Trois ondes sonores (arcs) à droite.
    cx, cy = n * 0.50, n * 0.44
    w = max(int(n * 0.045), 1)
    for r in (0.12, 0.21, 0.30):
        rr = n * r
        d.arc([cx - rr + n * 0.06, cy - rr, cx + rr + n * 0.06, cy + rr], start=-50, end=50, fill=FG, width=w)
    return img.resize((size, size), Image.LANCZOS)


def main() -> None:
    OUT.mkdir(exist_ok=True)
    big = draw(256)
    big.save(OUT / "icon.png")
    big.save(OUT / "icon.ico", sizes=[(16, 16), (24, 24), (32, 32), (48, 48), (64, 64), (128, 128), (256, 256)])
    for size in (32, 64):
        (OUT / f"icon-{size}.rgba").write_bytes(draw(size).tobytes())


if __name__ == "__main__":
    main()

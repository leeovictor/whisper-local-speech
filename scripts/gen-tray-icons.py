"""Gera ícones placeholder do tray (idle/recording/transcribing/error).

Placeholders de cor sólida 32x32 usados até US-3 trocar por branding real.
Uso: python scripts/gen-tray-icons.py
"""

from pathlib import Path
from PIL import Image

ICONS_DIR = Path(__file__).resolve().parent.parent / "src-tauri" / "icons"

STATES = {
    "icon-idle.ico": (0x88, 0x88, 0x88),           # cinza
    "icon-recording.ico": (0xD0, 0x20, 0x20),       # vermelho
    "icon-transcribing.ico": (0x20, 0x60, 0xD0),     # azul
    "icon-error.ico": (0xE0, 0xC0, 0x20),            # amarelo
}


def main() -> None:
    ICONS_DIR.mkdir(parents=True, exist_ok=True)
    for name, rgb in STATES.items():
        img = Image.new("RGBA", (32, 32), (*rgb, 255))
        img.save(ICONS_DIR / name, sizes=[(16, 16), (32, 32)])
        print(f"gerado: {ICONS_DIR / name}")


if __name__ == "__main__":
    main()

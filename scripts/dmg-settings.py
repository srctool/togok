# dmgbuild writes Finder's layout directly, including on runners without a GUI.
from pathlib import Path

stage = Path(filename).parent
format = "UDZO"
filesystem = "HFS+"
files = [str(stage / "Togok.app")]
symlinks = {"Applications": "/Applications"}
icon = str(stage / "disk.icns")
background = str(stage / "background.png")  # also picks up background@2x.png

# Finder can reserve space for both its title and the user's path bar.
window_rect = ((160, 160), (600, 396))
icon_size = 120
text_size = 14
grid_spacing = 80
icon_locations = {"Togok.app": (148, 188), "Applications": (452, 188)}

"""Validate actual BUILDINGPHYSICS frames captured on Grat with grim.

The isolated desktop uses the app's standard sRGB palette. Compression, PNG
metadata and the system clock have no bearing on whether an app was painted.
"""

from PIL import Image, ImageChops


def desktop_pixels(path):
    try:
        with Image.open(path, formats=("PNG",)) as png:
            if not (660 <= png.width <= 8192 and 540 <= png.height <= 4320):
                raise ValueError(f"Unexpected desktop dimensions: {png.size}")
            png.verify()
        with Image.open(path, formats=("PNG",)) as png:
            if "A" in png.getbands() and png.getchannel("A").getextrema()[0] != 255:
                raise ValueError(f"Transparent desktop: {path.name}")
            rgb = png.convert("RGB")
    except (OSError, SyntaxError) as error:
        raise ValueError(f"Damaged desktop: {path.name}") from error

    # Ignore the system bar. Check the nav rail, page, panels, and ink from
    # src/ui/style.rs. Even a narrow 660 x 540 app shows all four regions.
    w, h = rgb.size
    area = rgb.crop((0, h // 10, w, h - h // 20))
    # The disposable desktop has no photo wallpaper or content from the host.
    palette = area.getcolors(262144)
    if palette is None:
        raise ValueError(f"Unexpected desktop palette: {path.name}")
    counts = {color: n for n, color in palette}
    for color, minimum in (
        ((16, 27, 44), 5000),
        ((247, 248, 250), 5000),
        ((255, 255, 255), 5000),
        ((17, 32, 51), 200),
    ):
        if counts.get(color, 0) < minimum:
            raise ValueError(f"Incomplete BUILDINGPHYSICS view: {path.name} ({color})")
    return area


def compare_desktops(german, italian):
    de, it = desktop_pixels(german), desktop_pixels(italian)
    if de.size != it.size:
        raise ValueError("Grat desktop sizes differ")
    changed = ImageChops.difference(de, it).convert("L")
    bounds = changed.getbbox()
    # Ignore a blink or a pointer moving in one corner.
    if not bounds or bounds[3] - bounds[1] < 48 or sum(changed.histogram()[12:]) < 256:
        raise ValueError("No substantial locale change inside the application")

# Caliper: logo kit

**Mark: "Measured check".** A check mark whose two strokes are the jaws of a caliper, cut from solid pieces with a lit and a shaded side. A caliper measures exactly, and a check mark is a task that is done.

See `preview/kit-board.png` for everything on one sheet.

![The logo kit: horizontal and stacked logos on dark and light, and the app icon in all sizes](preview/kit-board.png)

## Files

| Folder | Contents |
|---|---|
| `svg/` | Masters (all shapes, no live text): `mark`, `mark-black`, `mark-white`, `horizontal`, `stacked`, `app-icon` and `app-icon-small`. |
| `png/` | The same at fixed sizes with clear backgrounds. The app icon from 16 to 1024 px. |
| `ico/` | `caliper.ico` for the Windows programs. |
| `github/` | `social-preview.png` (1280 x 640), the picture shown when the repository is linked. |
| `source/` | The pages behind the pictures, and `render.mjs`, which draws them and those of the setup program with Microsoft Edge: `node brand/source/render.mjs`. |

`on-dark` is the version for dark backgrounds and `on-light` the one for light ones. `mark-black` and `mark-white` have one flat colour, for print, stamps and engraving.

## Colour

| Name | HEX | Use |
|---|---|---|
| Light jaw | `#E3EDFF` | The long stroke, where the light falls |
| Sky | `#77A7FC` | The long stroke, in the shade |
| Deep jaw | `#5B95FF` | The short stroke, where the light falls |
| Cobalt | `#0048C1` | The short stroke, in the shade |
| Night | `#0A1426` | Dark backgrounds, and the setup program's side panel |

CMYK and Pantone values have not been chosen.

## Usage

- **Clear space:** keep empty space around the logo at least as wide as the short stroke of the check mark.
- **Small sizes:** up to 32 px use `app-icon-small`, which has a simpler drawing. Minimum 16 px.
- **Which one:** the app icon for square places, the horizontal logo for headers, the stacked logo for square spaces with room for the name.
- **Don't:** turn, stretch or outline the mark, change its colours, or put it on a busy picture.

A trademark search has not been done. Run one (WIPO, EUIPO, USPTO, app stores and a reverse image search) before relying on the name or mark commercially.

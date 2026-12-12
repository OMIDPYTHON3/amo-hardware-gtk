# Themes and appearance

Themes are native Rust structures (`Theme`) that describe colors, typography
and geometry. They are applied to GTK by generating CSS from strictly validated
values.

## Built-in themes

Dark, Light, AMOLED, Midnight, Catppuccin, Nord, Dracula, Tokyo Night, Gruvbox,
Solarized Light, Monokai, Cyberpunk, Neon, Glass, Minimal, Material,
GNOME-inspired and High Contrast (18 in total).

`theme_by_name("nord")` performs a case-insensitive lookup.

## Theme fields

| Field | Meaning |
|---|---|
| `background`, `widget_background` | Window / card colors |
| `text`, `accent` | Text and highlight colors |
| `chart` | Series palette |
| `border_color`, `border_width` | Card borders |
| `corner_radius`, `padding`, `spacing` | Geometry |
| `shadow` | Card drop shadow |
| `opacity` | Window opacity |
| `font_family`, `font_size`, `font_weight` | Typography |
| `grid`, `grid_color` | Chart grid |
| `dark` | Palette hint |

Colors accept `#RGB`, `#RGBA`, `#RRGGBB` and `#RRGGBBAA`.

## CSS generation and safety

`Theme::to_css()` emits GTK CSS for the classes used by the application
(`.amo-window`, `.amo-widget`, `.amo-widget-title`, `.amo-widget-value`,
`.amo-accent`, `.amo-grid`, `.amo-toolbar`, ...).

Theme files are user input, so every interpolated value is validated first:

- colors must be hex colors (anything else falls back to a safe default);
- numeric values are clamped (radius 0–48, opacity 0.1–1.0, font size 6–48, ...);
- font families are restricted to letters, digits, spaces, commas, `-` and `_`
  and are always quoted;
- the theme name is stripped of quotes and control characters.

A theme like `font_family = "x\"; } * { color: red"` cannot inject CSS; this is
covered by a unit test.

## Custom themes

Create a theme in the application (Settings → Appearance → *Save as custom
theme*) or import a TOML file:

```toml
name = "My Theme"
dark = true
background = "#101418"
widget_background = "#1a2028"
text = "#e6edf3"
accent = "#58a6ff"
chart = ["#58a6ff", "#3fb950", "#d29922", "#f85149"]
border_color = "#ffffff1a"
border_width = 1.0
corner_radius = 12.0
padding = 10.0
spacing = 8.0
shadow = true
opacity = 1.0
font_family = "Cantarell, Sans"
font_size = 10.0
font_weight = 400
grid = true
grid_color = "#ffffff14"
```

Custom themes are stored as TOML in
`$XDG_CONFIG_HOME/amo-hardware-gui/themes/<slug>.toml` and can be exported and
imported from the settings page.

## Per-widget appearance

Each widget can override its palette, background and text color independently
of the theme. Widget colors are used for the chart series in order and wrap
around when there are more series than colors.

## Runtime behavior

Switching a theme reapplies the single CSS provider (no stacked stylesheets) and
rebuilds the dashboard so drawing code picks up the new palette.

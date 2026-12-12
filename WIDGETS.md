# Widgets and visualizations

A widget is a small, independent card on a dashboard. Each widget binds one
hardware metric (plus optional extra series), chooses a visualization, colors
and scale, and remembers its own position and size.

## Widget model

`amo_hardware_gui_core::widget::WidgetConfig`:

| Field | Meaning |
|---|---|
| `id` | Unique `WidgetId` inside the dashboard |
| `title` | User-visible title |
| `metric` | Primary `MetricId` |
| `extra_metrics` | Additional series for multi-series charts |
| `visualization` | One `VisualizationKind` |
| `colors` | Hex palette; falls back to the theme |
| `background`, `text_color` | Per-widget overrides |
| `label`, `unit_override` | Display customization |
| `min`, `max` | Fixed scale bounds (optional) |
| `animation`, `show_stats` | Per-widget behaviour |
| `history_len`, `refresh_divisor` | Sampling behaviour |
| `visible` | Show/hide |
| `layout` | `WidgetLayout { x, y, width, height }` |

`WidgetLayout` enforces a 140×90 minimum, clamps into the canvas, snaps to the
dashboard grid and offers overlap/intersection tests.

## Dashboard operations

`Dashboard` supports: add, remove, duplicate, move, resize, set geometry,
show/hide, change visualization, reset appearance, raise to front, clear, find a
free spot, auto-arrange in columns and clamp-all after a window resize.

Profiles contain one or more dashboards; each dashboard keeps its own widget
list and grid configuration.

## Visualizations

| Kind | Rendering |
|---|---|
| Line, Smooth line, Multi-series, Sparkline, Mini graph | Polyline / smoothed polyline per series |
| Area, Stacked area | Filled polygons (stacked = cumulative) |
| Bar, Horizontal bar, Grouped bar, Stacked bar | Rectangles |
| Circular progress | Track ring + value ring + center value |
| Donut, Pie | Wedge segments (donut has an inner radius) |
| Radial gauge, Semi gauge, Speedometer | Arc track + value arc + tick marks |
| Heatmap | Grid of intensity-bucketed cells |
| Histogram | 12-bin distribution |
| Progress bar | Track + proportional fill |
| Numeric, Stat card, Percentage, Min/max/avg | Large value / statistics labels |
| Table | Metric + extra metric rows |
| Per-core graphs | One row per CPU core (usage) |
| Per-interface graphs | One row per network interface (download) |
| Per-drive indicators | One row per drive (busy %) |

Every chart type supports configurable colors, labels (from the metric), units,
fixed or automatic scales, and per-widget history length. Animation is a
per-widget flag; charts redraw only when new data arrives.

## Metric binding

`MetricId` is a stable key such as `cpu.usage`, `gpu.0.temp`,
`net/eth0/down` or `sensor/hwmon0/temp1/value`. The catalog is generated from the
live snapshot (`metric::catalog`), so the picker only offers metrics the engine
actually exposes.

Wildcards let a widget follow whichever device exists first: `net/*/down`,
`storage/*/util`, `gpu.*.temp`. They are resolved against the current snapshot;
when nothing matches the widget reports `hardware_not_detected` instead of
showing a fake value.

Samples preserve the engine's availability (`supported`, `permission_denied`,
`unsupported`, ...), so a widget never displays an unavailable sensor as `0`.

## Defaults

`default_visualization` picks a sensible style per metric: CPU usage → line,
temperature → radial gauge, GPU utilization → bar, memory → circular progress,
network → area, storage → progress bar, sensors → numeric.

## Editing

1. Enable **Edit mode** (Ctrl+E or the editor switch).
2. Click a widget to select it.
3. Drag the widget header to move it; drag the bottom-right handle to resize.
4. Right-click for a context menu (edit, duplicate, reset, hide, remove).
5. Use the side panel to change metric, visualization, colors, title, scale and
   exact geometry, or to add/remove/duplicate/reset widgets.
6. **Pin layout** locks dragging/resizing.

All changes are stored immediately in the active profile (TOML).

## Extending

To add a visualization:

1. Add a variant to `VisualizationKind` (and `ALL`).
2. Return a label and decide `is_chart()`.
3. Implement its geometry in `charts::compute` (pure math, unit test it).
4. If the renderer needs a new primitive, add it to `Shape` and handle it in
   `chart_render::draw` and `dashboard_view`/`widget_view`.
5. Document it here and in `API.md`.

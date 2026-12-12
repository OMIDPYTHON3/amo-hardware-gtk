# GUI architecture

The GNOME monitor is an integrated component of the project, but the hardware
engine stays independent of the GUI. Data flows in one direction and never
passes through a serialization layer.

## Crates

```text
┌──────────────────────────────────────────────────────────────┐
│ amo-hardware-gui (GTK4 / Libadwaita binary)                  │
│ window · dashboard_view · widget_view · chart_render ·       │
│ editor_panel · settings_page · profiles_page · hardware_page │
│ telemetry worker · IPC server · notifications                │
└───────────────▲──────────────────────────▲───────────────────┘
                │ native structs           │ native structs
┌───────────────┴──────────────────────────┴───────────────────┐
│ amo-hardware-gui-core (no GTK)                               │
│ widget · dashboard · metric catalog · charts · history ·     │
│ theme · settings · profile · alerts · ipc · store (TOML)     │
└───────────────▲──────────────────────────────────────────────┘
                │ Inventory / Snapshot / Metric<T>
┌───────────────┴──────────────────────────────────────────────┐
│ amo-hardware (read-only hardware engine)                     │
│ collectors · GPU backends · procfs/sysfs · capability model  │
└──────────────────────────────────────────────────────────────┘
```

- **amo-hardware** collects hardware data. It has no GUI dependency and was
  not rewritten for the GUI.
- **amo-hardware-gui-core** contains every decision that does not need a
  display: what a widget is, which metric it shows, how chart geometry is
  computed, what a theme means, how profiles persist, when alerts fire, and the
  panel IPC protocol. It is fully unit tested (76 tests).
- **amo-hardware-gui** maps those structures onto GTK widgets and Cairo. It owns
  no hardware logic.

## Threading model

One GTK main thread plus exactly two background threads:

| Thread | Responsibility |
|---|---|
| GTK main | Rendering, widget editing, theme/profile changes, alert dispatch |
| `amo-hardware-telemetry` | Runs `HardwareEngine::discover` once and `collect` every interval; sends `TelemetryUpdate` over `mpsc` |
| `amo-hardware-ipc` (+ one per Shell client) | Unix socket server; forwards `ClientCommand`s to the UI and broadcasts the latest `TelemetryLine` |

The GTK thread never performs hardware I/O. A 100 ms `glib::timeout_add_local`
pump drains the telemetry channel, updates the bounded history and redraws only
the widgets whose data changed. The worker sleeps in 50 ms slices so shutdown is
immediate.

## State

`AppState` is owned by the GTK thread (`Rc<RefCell<AppState>>`):

- settings, profiles and the theme manager (persisted as TOML);
- bounded `MetricHistory` (ring buffers, capacity from settings);
- latest `Sample` per referenced metric;
- the last `Inventory` and `Snapshot`;
- the alert engine with per-rule cooldowns;
- editor selection and mode.

History only tracks metrics referenced by the active profile's dashboards and
is pruned every tick, so memory stays bounded on long runs.

## Data flow

```text
HardwareEngine.collect() ── Snapshot ──▶ telemetry thread
                                           │ mpsc
                                           ▼
                             GTK pump (100 ms)
                               ├─ push referenced metrics into history
                               ├─ evaluate alert rules (cooldowns)
                               ├─ update IPC TelemetryLine
                               └─ dashboard.refresh(): redraw chart areas
```

No JSON, no intermediate text format: the same Rust structs travel from the
engine to the drawing code.

## Widget and dashboard model

- `WidgetConfig` binds one metric (plus optional extra metrics) to one
  `VisualizationKind`, colors, scale overrides and a `WidgetLayout`.
- `Dashboard` owns widgets in z-order and implements add/remove/duplicate/move/
  resize/clamp/auto-arrange.
- `Profile` owns one or more dashboards; `ProfileManager` owns profiles.
- The dashboard canvas is a `GtkFixed`: widgets are free-positioned, dragged by
  their header and resized from the corner handle. The model clamps everything
  into the canvas and snaps to a configurable grid.

## Charts

`amo-hardware-gui-core::charts` converts series to renderer-agnostic shapes
(polyline, smooth polyline, polygon, rectangle, arc, wedge, line) plus bounds,
ticks and labels. `chart_render` maps them to Cairo. Adding a visualization
means adding a `VisualizationKind` variant, a geometry branch and (if needed) a
renderer case.

## Window modes

| Mode | Behaviour |
|---|---|
| Normal | Decorated window, dashboard + editor, all pages |
| Floating widget | Frameless, translucent-capable, editor hidden, `hide-on-close` |
| Compact panel | Minimal window, page switcher and editor hidden |

The dashboard layout is stored in the model, so switching modes never loses it.
Wayland does not let applications resize or position their own toplevels, so
mode switches only update chrome/content and the *default* size for the next
launch; the compositor remains in control. This is documented rather than
faked.

## Performance choices

- Static inventory is cached by the engine and refreshed only on request.
- One telemetry timer for the whole window instead of per-widget timers.
- Widgets are rebuilt only on structural changes, not on every sample; a sample
  only updates labels and calls `queue_draw` on drawing areas.
- Ring buffers reuse fixed capacity storage.
- Text-only visualizations reuse pre-created row labels (no widget churn).
- The IPC server sends at most two aggregate lines per second.

## Testing

| Layer | How it is verified |
|---|---|
| Hardware engine | Existing unit/integration tests |
| GUI core | 76 unit tests: widgets, layouts, dashboards, charts, themes, CSS safety, profiles, alerts, history, IPC, TOML store |
| GTK binary | Type-checked against the real gtk4-rs/libadwaita-rs bindings; built by CI on a GNOME-capable runner |
| Shell extension | Reviewed against the GNOME 45+ ESM API; manual test on GNOME required |

The GTK application could not be executed in the headless development sandbox
(no GTK libraries or display server). This limitation is stated in the final
report and in `BUILD.md`.

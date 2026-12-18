# `gpui-openui`

**Native GPU-accelerated Rust GPUI (`0.3.0`) streaming renderer for OpenUI Lang 1.0.**

`gpui-openui` incrementally parses OpenUI Lang 1.0 as LLM tokens arrive over Server-Sent Events (SSE) and renders native, interactive, 120fps GPU-accelerated desktop UI using Zed's [GPUI](https://github.com/zed-industries/gpui) framework — with **zero webview**, **zero JavaScript runtime**, **100% official OpenUI Lang 1.0 conformance (71/71)**, **82/82 standard OpenUI components**, **hot-swappable real design-system importers** (`shadcn/ui` CSS & Zed Theme JSON), a **two-way `AgentHandle`**, and **4 GPU-native derived extra components**.

![gpui-openui Revenue & Telemetry Dashboard in Tokyo Night](assets/hero-dashboard.png)

### Visual Gallery — 5 Hot-Swappable Design Systems & Dual-Target GPU Rendering

| Swiss Paper (`--preset extras --design-system paper`) | Bloomberg Terminal (`--preset incident --design-system terminal`) |
| :---: | :---: |
| ![Swiss Paper with GPU-native Gauge, Heatmap, DiffBlock, and Timeline](assets/design-systems-paper.png) | ![Bloomberg Terminal sharp-corner Incident Triage with AgentHandle HUD](assets/design-systems-terminal.png) |
| **Catppuccin Mocha — Dual-Target GTM Brain (`gtm_brain --design-system catppuccin`)** | **Tokyo Night — Revenue & Telemetry (`demo --design-system tokyo`)** |
| ![GTM Brain Native GPUI Cockpit in Catppuccin Mocha](assets/gtm-brain-native.png) | ![Revenue & Telemetry Dashboard in Tokyo Night](assets/hero-dashboard.png) |

---

## Highlights

- **100% Official OpenUI Lang 1.0 Conformance (71/71):** Passes all **59/59 upstream Level-1 fixtures** (chunked streaming == batch equality, editing merge & orphan GC, roundtrip serialization, validation) and **12/12 Level-2 interaction suites** verbatim from [`thesysdev/openui/spec/fixtures/1.0`](https://github.com/thesysdev/openui/tree/main/spec/fixtures/1.0).
- **82 / 82 Standard OpenUI Components Natively in GPUI:** Zero placeholders, zero stubs. Includes GPU canvas vector charts (`LineChart`, `AreaChart`, `RadarChart`, `PieChart`, `RadialChart`, `ScatterChart`), GPU quad charts (`BarChart`, `HorizontalBarChart`, `SingleStackedBarChart`, `ProgressBar`, `Sparkline`), all 19 Form controls, all 17 Card/CardBlock components, Tables, Tabs, Steps, Carousels, and Accordions.
- **Real Design-System Importers & 5 Hot-Swappable Themes (`0ms` Switch):**
  - `Theme::from_shadcn_css(css, dark)` parses real `shadcn/ui` CSS (`:root` / `.dark`, hex, bare HSL `240 5.9% 10%`, `hsl(...)`, `rgb(...)`, pure-Rust CSS Color 4 `oklch(L C H)`, `--radius`, and `--chart-1..5`).
  - `Theme::from_zed_theme_json(json, theme_name)` imports official Zed `theme_family` JSON files directly into GPUI tokens.
  - Ships 5 built-in hot-swappable Design Systems (`ShadcnZincDark`/`Light`, `ShadcnPaper`, `TokyoNight`, `CatppuccinMocha`, `BloombergTerminal`) with per-theme geometry (`radius_sm`/`md`/`lg`) and a 1-click switcher bar in both `demo` and `gtm_brain`.
- **Two-Way `AgentHandle` (`agent_snapshot()` + `invoke_control()`):** Exposes every visible interactive control in the live OpenUI tree (`Button`, `Switch`, `Checkbox`, `RadioGroup`, `Select`, `Chips`, `OptionCards`, `Tabs`, `Accordion`, `Slider`, `Input`, `TextArea`, `DatePicker`) as structured `AgentSnapshot` JSON and drives them programmatically with `ControlAction` (`Click`, `Toggle`, `SetValue(Value)`, `Select(String)`) — both headless on `OpenUIRuntime` for automated testing/AI agents and live inside `OpenUIRenderer` via the **"Agent Auto-Step"** button in the Perf HUD.
- **4 GPU-Native Derived Extra Components (`#[derive(OpenUIComponent)]`):** Opt-in extras (`Heatmap`, `Gauge`, `DiffBlock`, `Timeline`) registered via `ComponentRegistry::register_extras(&mut self)` — keeping `ComponentRegistry::with_standard_components()` cleanly at `82/82` while proving the public derive macro ergonomics end to end.
- **Security & Robustness Hardening (Thermos Pass):** Parser nesting and iterative chain depth caps, DAG node/string/action-step budget protection against exponential expansion, UTF-8 safe hex/CSS color parsing, strict total-order `@Sort` on mixed/NaN values, `@OpenUrl` scheme allowlist (`https://`/`http://` only), strict RFC 3986 SSE endpoint validation with HTTPS-by-default, body timeouts, and redacted `Debug` API keys, strict numeric derive decoders, and modular `<1,000`-LOC source files across the entire workspace.

---

## Quick Start

### 1. Run the Interactive Showcase App (Zero API Keys Required)

```bash
cargo run --example demo
```

Try different presets and design systems from the CLI (or hot-swap live in the top bar):

```bash
cargo run --example demo -- --preset dashboard --design-system tokyo --inspector --speed fast
cargo run --example demo -- --preset extras --design-system paper --inspector --instant
cargo run --example demo -- --preset incident --design-system terminal --inspector --instant
cargo run --example demo -- --preset filter --design-system zinc --theme light --inspector
```

### 2. Run the Dual-Target GTM Brain Showcase

```bash
cargo run --example gtm_brain -- --view cockpit --design-system catppuccin --inspector
cargo run --example gtm_brain -- --view account --design-system paper
```

### 3. Verify 82 / 82 Standard Component Coverage

```bash
cargo run --example coverage
# RESULT: 82 / 82 components render
```

### 4. Connect a Live LLM Provider (Optional)

| Environment Variable | Provider | Default Base URL | Default Model |
| --- | --- | --- | --- |
| `THESYS_API_KEY` | **OpenUI Gateway** (`OPENUI_GATEWAY_URL`) | `https://api.thesys.dev/v1` | `openai/gpt-5` |
| `NEBIUS_API_KEY` | **Nebius Token Factory** (`NEBIUS_API_URL`) | `https://api.tokenfactory.nebius.com/v1` | `deepseek-ai/DeepSeek-V4.1-Flash-1017` |
| `OPENAI_API_KEY` | **OpenAI** (`OPENAI_API_URL`) | `https://api.openai.com/v1` | `gpt-4.1` |

---

## Theme Importers & Hot-Swappable Design Systems

Import your existing `shadcn/ui` stylesheet or Zed editor theme directly into native GPUI tokens, or pick one of the 5 built-in design systems:

```rust
use gpui_openui::{DesignSystemId, Theme};

// 1. Parse real shadcn/ui CSS (hex, HSL, RGB, OKLCH, --radius, --chart-1..5)
let paper = Theme::from_shadcn_css(shadcn_css_str, false)?;

// 2. Parse official Zed theme_family JSON
let tokyo = Theme::from_zed_theme_json(zed_json_str, Some("Tokyo Night"))?;

// 3. Or hot-swap any built-in preset at 0ms cost
let terminal = Theme::preset(DesignSystemId::BloombergTerminal);
```

| Design System | CLI Slug (`--design-system`) | Source Format | Radius (`md`) | Look & Feel |
| --- | --- | --- | --- | --- |
| **Shadcn Zinc** | `zinc` | `shadcn/ui` CSS (`oklch` / HSL) | `8px` | Crisp neutral dark/light slate |
| **Swiss Paper** | `paper` | `shadcn/ui` CSS (`oklch`) | `4px` | Editorial warm cream (`#FAF9F6`) & crimson |
| **Tokyo Night** | `tokyo` | Zed Theme JSON | `8px` | Deep indigo night with vibrant blue/emerald |
| **Catppuccin Mocha** | `catppuccin` | Zed Theme JSON | `8px` | Soft charcoal surfaces with lavender accent |
| **Bloomberg Terminal** | `terminal` | `shadcn/ui` CSS (`hex`) | `2px` | Pitch obsidian with sharp amber telemetry |

---

## Two-Way `AgentHandle` (Runtime & Test Automation)

Inspect every interactive control in a live OpenUI Lang tree and drive state transitions programmatically without clicking pixels:

```rust
use gpui_openui::{ControlAction, OpenUIRuntime, Value};

let mut rt = OpenUIRuntime::with_builtins();
rt.set_source(openui_program);

let snapshot = rt.agent_snapshot();
for ctrl in &snapshot.controls {
    println!("[{}] {:?}: {} = {:?}", ctrl.id, ctrl.role, ctrl.label, ctrl.value);
}

// Drive a switch, button, tab, select, slider, or text input by ID, $state key, or label:
let outcome = rt.invoke_control("At-Risk Deals Only", ControlAction::Toggle)?;
assert_eq!(outcome.updated_state.get("focusRisk"), Some(&Value::Bool(true)));
```

`OpenUIRenderer` exposes the exact same `agent_snapshot()` and `invoke_control(...)` methods on the live GPUI entity, wired to the **"Agent Auto-Step"** button inside the Perf HUD.

---

## Custom & Extra Components with `#[derive(OpenUIComponent)]`

Define strongly typed OpenUI components in Rust without touching raw JSON or schema builders. `gpui-openui` re-exports both `gpui` and the derive macros from a single crate:

```rust
use gpui_openui::gpui::{div, prelude::*, px};
use gpui_openui::{ComponentRegistry, OpenUIChoice, OpenUIComponent};

#[derive(Debug, Clone, PartialEq, Eq, OpenUIChoice)]
enum AlertLevel {
    Info,
    Warn,
    Critical,
}

#[derive(Debug, Clone, OpenUIComponent)]
#[openui(name = "DeployBanner", group = "Ops", description = "Live release status banner")]
struct DeployBanner {
    service: String,
    #[openui(default = AlertLevel::Info)]
    level: AlertLevel,
    replicas: Option<i64>,
}

fn register_custom(registry: &mut ComponentRegistry) {
    // Optionally enable the 4 GPU-native derived extras: Heatmap, Gauge, DiffBlock, Timeline
    registry.register_extras();

    registry.register_typed::<DeployBanner, _>(|props, _window, ctx| {
        div()
            .p(px(10.0))
            .bg(ctx.theme.bg_surface)
            .text_color(ctx.theme.text_primary)
            .child(format!("{} ({:?})", props.service, props.level))
            .into_any_element()
    });
}
```

### 4 Built-in GPU-Native Derived Extras (`ComponentRegistry::register_extras`)

| Component | GPU Rendering | OpenUI Signature |
| --- | --- | --- |
| **`Heatmap`** | Continuous perceptual color ramp (`Thermal` / `Emerald` / `Accent`) + value labels & legend | `Heatmap(title, rows, columns, values, palette?, unit?)` |
| **`Gauge`** | Semicircular GPUI vector arc + outer threshold bands + tip indicator | `Gauge(label, value, min?, max?, unit?, subtitle?, tone?)` |
| **`DiffBlock`** | Unified monospace syntax-colored patch viewer (`+` / `-` / `@@` hunks & counts) | `DiffBlock(filename, patch, language?)` |
| **`Timeline`** | Vertical event rail with connecting line, status nodes (`Done`/`Active`/`Warning`/`Error`), badges & timestamps | `Timeline(items, density?)` |

---

## Architecture

```text
  SSE Stream (OpenUI Gateway / Nebius / OpenAI)  ──or──  Zero-Key Demo Streamer
                          │
                          ▼  token chunks (`StreamEvent::Chunk`)
               ┌──────────────────────┐
               │   StreamingParser    │  unwraps `]]>openui:` & ```openui fences,
               │  (lexer + Pratt AST) │  auto-closes partial strings/calls/ternaries
               └──────────┬───────────┘
                          │  incremental `Program` (<0.5 ms)
                          ▼
               ┌──────────────────────┐       ┌─────────────────────┐
               │  Reactive Evaluator  │◄─────►│  StateStore ($vars) │
               │  @Functions · @Each  │       │  Queries · Mutations│
               │  Pluck · Validation  │       └──────────▲──────────┘
               └──────────┬───────────┘                  │
                          │  `ElementNode` tree          │  @Set / @Reset /
                          ▼                              │  two-way $bindings
               ┌──────────────────────┐                  │  & AgentHandle
               │  OpenUIRenderer View │──────────────────┘
               │  ComponentRegistry   │  82/82 Standard + 4 GPU-Native Extras
               │  Perf HUD · Themes   │  shadcn CSS / Zed JSON · Vulkan/Metal/DX11
               └──────────────────────┘
```

### Workspace Crates

- `crates/gpui-openui` — Core streaming parser, reactive evaluator, strict JSON Schema validator, serializer, 82/82 native GPUI component registry, 4 GPU-native derived extras, `AgentHandle`, `shadcn/ui` CSS & Zed Theme JSON importers, hardened SSE client, and showcase examples.
- `crates/gpui-openui-macros` — Proc-macro crate implementing `#[derive(OpenUIComponent)]` and `#[derive(OpenUIChoice)]` (re-exported by `gpui-openui`).

---

## Official Conformance & Verification Matrix

| Suite | Coverage | Result |
| --- | --- | --- |
| **Level-1 Syntax, Streaming, Eval & Diagnostics** (`tests/fixtures/1.0/`) | 59 / 59 official upstream fixtures (chunked streaming == batch, editing merge & GC, roundtrip, validation) | **100% Pass** |
| **Level-2 Interactive Semantics** (`tests/official_conformance.rs`) | 12 / 12 interaction suites (`$state`, `@Set`, `@Reset`, two-way form bindings, `@Filter`, `@Sort`, `@Each`, `Query`/`Mutation`, composite `Action([...])`) | **100% Pass** |
| **Standard Component Coverage** (`tests/standard_coverage.rs` & `examples/coverage.rs`) | 82 / 82 official standard components across all 10 upstream groups | **82 / 82 Pass** |
| **Security & Robustness Hardening** (`tests/security_hardening.rs`) | 10 tests (nesting cap, billion-laughs DAG cap, NaN total-order sort, `@OpenUrl` allowlist, HTTPS & key redaction, lazy composite actions, numeric decoders) | **10 / 10 Pass** |
| **Theme Importers & Design Systems** (`tests/theme_importers.rs`) | `shadcn/ui` CSS (hex/HSL/RGB/OKLCH/`--radius`) & Zed Theme JSON + all 5 built-in presets | **4 / 4 Pass** |
| **Two-Way `AgentHandle`** (`tests/agent_handle.rs`) | Live control discovery, state-mutating `invoke_control`, composite actions, structured error handling | **2 / 2 Pass** |
| **GPU-Native Derived Extras** (`tests/extras.rs`) | `Heatmap`, `Gauge`, `DiffBlock`, `Timeline` typed decoding & opt-in registry separation | **2 / 2 Pass** |
| **Derive Macro Tests** (`crates/gpui-openui-macros/tests/derive.rs`) | `#[derive(OpenUIComponent)]`, `#[derive(OpenUIChoice)]`, schema/prompt generation & positional decoding | **2 / 2 Pass** |

---

## 82 / 82 Standard OpenUI Components

| Group | Count | Native GPUI Components |
| --- | --- | --- |
| **Layout** | 10 | `Stack`, `Tabs`, `TabItem`, `Accordion`, `AccordionItem`, `Steps`, `StepsItem`, `Carousel`, `Separator`, `Modal` |
| **Content** | 11 | `Card`, `CardHeader`, `TextContent`, `MarkDownRenderer`, `Callout`, `TextCallout`, `Image`, `ImageBlock`, `ImageGallery`, `CodeBlock`, `InlineHeader` |
| **Tables** | 3 | `Table`, `Col`, `EditableTable` |
| **Charts (2D)** | 6 | `BarChart`, `LineChart`, `AreaChart`, `RadarChart`, `HorizontalBarChart`, `Series` |
| **Charts (1D)** | 4 | `PieChart`, `RadialChart`, `SingleStackedBarChart`, `Slice` |
| **Charts (Scatter)** | 3 | `ScatterChart`, `ScatterSeries`, `Point` |
| **Forms** | 19 | `Form`, `FormControl`, `Label`, `Input`, `TextArea`, `Select`, `SelectItem`, `DatePicker`, `Slider`, `CheckBoxGroup`, `CheckBoxItem`, `RadioGroup`, `RadioItem`, `SwitchGroup`, `SwitchItem`, `Chips`, `ChipItem`, `OptionCards`, `OptionCard` |
| **Buttons** | 3 | `Button`, `Buttons`, `IconButton` |
| **Data Display** | 6 | `TagBlock`, `Tag`, `Icon`, `EntityList`, `ListBlock`, `ListItem` |
| **Cards** | 17 | `SnippetCardBlock`, `SnippetCardItem`, `OverviewCardBlock`, `OverviewCardItem`, `ContextCardBlock`, `ContextCardItem`, `CompositeCardBlock`, `CompositeCardItem`, `VisualCardBlock`, `VisualCardItem`, `Text`, `BoldText`, `IconText`, `ImageText`, `ImageTextLarge`, `MetricIndicatorInline`, `MetricIndicatorWithStrikethrough` |

*(Plus ergonomic aliases like `Row`, `Col`, `Checkbox`, `Switch`, `List`, `Alert`, `Divider`, `Metric`, `Title`, `Text` — 94 standard registered component names total, plus 4 opt-in GPU-native derived extras.)*

---

## Linux Prerequisites, CI & Headless Verification

On Ubuntu / Debian, install GPUI's native Vulkan, X11/Wayland, and fontconfig packages:

```bash
sudo apt-get install -y build-essential pkg-config libfontconfig-dev \
  libwayland-dev libx11-xcb-dev libxcb-randr0-dev libxcb-xfixes0-dev \
  libxkbcommon-dev libxkbcommon-x11-dev mesa-vulkan-drivers
```

Run full workspace verification:

```bash
cargo fmt --all -- --check
cargo clippy --workspace --all-targets -- -D warnings
cargo test --workspace --all-targets
cargo run --example coverage
```

Run headless on Linux CI with Mesa Lavapipe software Vulkan:

```bash
LIBGL_ALWAYS_SOFTWARE=1 VK_ICD_FILENAMES=/usr/share/vulkan/icd.d/lvp_icd.json \
  xvfb-run -a -s '-screen 0 1360x900x24' cargo run --example demo -- --preset extras --design-system paper --inspector --instant
```

Multi-OS CI is configured in `.github/workflows/ci.yml` covering `ubuntu-latest`, `macos-latest`, and `windows-latest`.

---

## License

MIT — see [`LICENSE`](LICENSE). Official OpenUI Lang 1.0 conformance fixtures in `crates/gpui-openui/tests/fixtures/1.0/` are MIT-licensed by Thesys (see [`LICENSE-openui`](LICENSE-openui)).

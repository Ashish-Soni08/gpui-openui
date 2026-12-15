# `gpui-openui`

**Native GPU-accelerated Rust GPUI (`0.3.0`) streaming renderer for OpenUI Lang 1.0.**

`gpui-openui` incrementally parses OpenUI Lang 1.0 as LLM tokens arrive over Server-Sent Events (SSE) and renders native, interactive, 120fps GPU-accelerated desktop UI using Zed's [GPUI](https://github.com/zed-industries/gpui) framework — with **zero webview**, **zero JavaScript runtime**, **100% official OpenUI Lang 1.0 conformance**, and **82/82 standard OpenUI components** rendered natively in GPUI.

---

## Highlights

- **100% Official OpenUI Lang 1.0 Conformance:** Passes all **59/59 upstream Level-1 fixtures** (streaming chunked == batch equality, editing merge & orphan GC, roundtrip serialization, validation) and **12/12 Level-2 interaction suites** verbatim from [`thesysdev/openui/spec/fixtures/1.0`](https://github.com/thesysdev/openui/tree/main/spec/fixtures/1.0).
- **82 / 82 Standard OpenUI Components Natively in GPUI:** Zero placeholders, zero stubs. Includes GPU canvas vector charts (`LineChart`, `AreaChart`, `RadarChart`, `PieChart`, `RadialChart`, `ScatterChart`), GPU quad charts (`BarChart`, `HorizontalBarChart`, `SingleStackedBarChart`, `ProgressBar`, `Sparkline`), all 19 Form controls, all 17 Card/CardBlock components, Tables, Tabs, Steps, Carousels, and Accordions.
- **Type-Safe `#[derive(OpenUIComponent)]` Macros:** Single-crate re-export (`use gpui_openui::{OpenUIComponent, OpenUIChoice, gpui};`) auto-generates JSON Schema prop metadata, positional argument deserialization, and LLM system prompt signatures.
- **Dual-Target GTM Brain Showcase:** `examples/gtm_brain.rs` renders the exact same OpenUI Lang 1.0 stream natively in GPUI alongside a live **Perf HUD · Streaming Inspector** (parse µs, eval µs, component count, chunk throughput, reactive `$state`, and `@Action` log).
- **Zero-Key Demo & Live SSE Providers:** Works immediately out of the box with a realistic token-by-token Demo Streamer, or connects live to OpenUI Gateway (`THESYS_API_KEY`), Nebius Token Factory (`NEBIUS_API_KEY`), or OpenAI (`OPENAI_API_KEY`).

---

## Quick Start

### 1. Run the Interactive Showcase App (Zero API Keys Required)

```bash
cargo run --example demo
```

Useful CLI flags:

```bash
cargo run --example demo -- --preset dashboard --theme dark --speed fast
cargo run --example demo -- --preset incident --inspector --theme dark
cargo run --example demo -- --preset filter --theme light --inspector --speed fast
```

### 2. Run the Dual-Target GTM Brain Showcase

```bash
cargo run --example gtm_brain -- --view cockpit --theme dark --inspector
cargo run --example gtm_brain -- --view account --theme dark
```

### 3. Verify 82 / 82 Standard Component Coverage

```bash
cargo run --example coverage
# RESULT: 82 / 82 components render
```

### 4. Connect a Live LLM Provider (Optional)

| Environment Variable | Provider | Default Model |
| --- | --- | --- |
| `THESYS_API_KEY` | **OpenUI Gateway** (`OPENUI_GATEWAY_URL`) | `c1/anthropic/claude-sonnet-4/v-20250617` |
| `NEBIUS_API_KEY` | **Nebius Token Factory** (`NEBIUS_API_URL`) | `Qwen/Qwen3-235B-A22B-Instruct-2507` |
| `OPENAI_API_KEY` | **OpenAI** (`OPENAI_API_URL`) | `gpt-4.1-mini` |

---

## Custom Components with `#[derive(OpenUIComponent)]`

Define strongly typed custom OpenUI components in Rust without touching raw JSON or schema builders. `gpui-openui` re-exports both `gpui` and the derive macros from a single crate:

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
               ┌──────────────────────┐                  │
               │  OpenUIRenderer View │──────────────────┘
               │  ComponentRegistry   │  82/82 Standard OpenUI Components
               │  Perf HUD · Themes   │  Native GPUI Canvas & Quads (Vulkan/Metal/DX11)
               └──────────────────────┘
```

### Workspace Crates

- `crates/gpui-openui` — Core streaming parser, reactive evaluator, strict JSON Schema validator, serializer, 82/82 native GPUI component registry, SSE client, theme system, and showcase examples.
- `crates/gpui-openui-macros` — Proc-macro crate implementing `#[derive(OpenUIComponent)]` and `#[derive(OpenUIChoice)]` (re-exported by `gpui-openui`).

---

## Official Conformance Matrix (OpenUI Lang 1.0)

| Conformance Suite | Coverage | Result |
| --- | --- | --- |
| **Level-1 Syntax, Streaming, Eval & Diagnostics** (`tests/fixtures/1.0/`) | 59 / 59 official upstream fixtures (including chunked streaming == batch equality, editing merge & orphan GC, roundtrip serialization, validation) | **100% Pass** |
| **Level-2 Interactive Semantics** (`tests/official_conformance.rs`) | 12 / 12 interaction suites (`$state`, `@Set`, `@Reset`, two-way form bindings, `@Filter`, `@Sort`, `@Each`, `Query`/`Mutation`, composite `Action([...])`) | **100% Pass** |
| **Standard Component Coverage** (`tests/standard_coverage.rs` & `examples/coverage.rs`) | 82 / 82 official standard components across all 10 upstream groups | **82 / 82 Pass** |
| **Derive Macro Tests** (`crates/gpui-openui-macros/tests/derive.rs`) | `#[derive(OpenUIComponent)]`, `#[derive(OpenUIChoice)]`, schema & prompt generation, positional deserialization | **100% Pass** |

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

*(Plus ergonomic aliases like `Row`, `Col`, `Checkbox`, `Switch`, `List`, `Alert`, `Divider`, `Metric`, `Title`, `Text` — 94 registered component names total.)*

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
  xvfb-run -a -s '-screen 0 1360x900x24' cargo run --example demo -- --inspector --speed fast
```

Multi-OS CI is configured in `.github/workflows/ci.yml` covering `ubuntu-latest`, `macos-latest`, and `windows-latest`.

---

## License

Apache-2.0. Official OpenUI Lang 1.0 conformance fixtures in `crates/gpui-openui/tests/fixtures/1.0/` are MIT-licensed by Thesys (see `LICENSE-openui`).

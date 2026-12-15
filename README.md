# `gpui-openui`

**Native GPU-accelerated Rust GPUI (`zed-industries/gpui`) streaming renderer for OpenUI Lang 1.0.**

`gpui-openui` parses OpenUI Lang 1.0 incrementally as LLM tokens arrive over Server-Sent Events (SSE) and renders native, interactive, GPU-accelerated desktop UI at 120fps using Zed's [GPUI](https://github.com/zed-industries/gpui) framework — with zero webview, zero JavaScript runtime, and sub-millisecond parse/evaluation latency.

---

## Quick Start

### 1. Run the Interactive Showcase App (Zero API Keys Required)

```bash
git clone https://github.com/Ashish-Soni08/gpui-openui.git
cd gpui-openui
cargo run --example demo
```

The showcase window launches immediately with a built-in token-by-token **Demo Streamer** across four OpenUI Lang 1.0 presets (*Revenue & Telemetry*, *Incident Triage*, *Reactive Explorer*, and *Quota Configurator*), an interactive **Streaming Inspector** side drawer, Light/Dark theme switching, and a live bottom prompt bar.

Useful CLI flags for testing or scripting:

```bash
cargo run --example demo -- --preset incident --inspector --theme dark
cargo run --example demo -- --preset filter --theme light --speed fast
```

### 2. Connect a Live LLM Provider (Optional)

Set any of the following environment variables before running `cargo run --example demo` to stream real OpenUI Lang 1.0 from an LLM over SSE:

| Environment Variable | Provider | Default Model |
| --- | --- | --- |
| `THESYS_API_KEY` | **OpenUI Gateway** (`OPENUI_GATEWAY_URL`) | `c1/anthropic/claude-sonnet-4/v-20250617` |
| `NEBIUS_API_KEY` | **Nebius Token Factory** (`NEBIUS_API_URL`) | `Qwen/Qwen3-235B-A22B-Instruct-2507` |
| `OPENAI_API_KEY` | **OpenAI** (`OPENAI_API_URL`) | `gpt-4.1-mini` |

### 3. Add `gpui-openui` to Your Rust / GPUI App

```toml
[dependencies]
gpui = "0.3.0"
gpui-openui = { git = "https://github.com/Ashish-Soni08/gpui-openui" }
```

```rust
use gpui::{Context, Entity, Render, Window, div, prelude::*};
use gpui_openui::{ComponentRegistry, OpenUIRenderer, PromptOptions, Theme};

struct MyView {
    renderer: Entity<OpenUIRenderer>,
}

impl MyView {
    fn new(cx: &mut Context<Self>) -> Self {
        let mut registry = ComponentRegistry::with_builtins();

        // Optional: generate the OpenUI Lang 1.0 system prompt for your LLM call
        let _system_prompt = registry.generate_system_prompt(&PromptOptions::default());

        let renderer = cx.new(|cx| {
            let mut r = OpenUIRenderer::new(registry, Theme::dark(), cx);
            r.set_on_action(|event| {
                println!("Action {:?}: {}", event.kind, event.message);
            });
            r.push_chunk("root = Stack([Title(\"Hello GPUI\", \"h1\")])\n", cx);
            r.finish_stream(cx);
            r
        });

        Self { renderer }
    }
}

impl Render for MyView {
    fn render(&mut self, _window: &mut Window, _cx: &mut Context<Self>) -> impl IntoElement {
        div().size_full().child(self.renderer.clone())
    }
}
```

---

## Streaming Architecture

```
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
               │  Pluck · Forward Ref │       └──────────▲──────────┘
               └──────────┬───────────┘                  │
                          │  `ElementNode` tree          │  @Set / @Reset /
                          ▼                              │  two-way $bindings
               ┌──────────────────────┐                  │
               │  OpenUIRenderer View │──────────────────┘
               │  ComponentRegistry   │  28+ native GPUI components
               │  Light / Dark Theme  │  120fps GPU Vulkan / Metal / DX11
               └──────────────────────┘
```

---

## OpenUI Lang 1.0 Coverage

| Spec Area | Supported Features |
| --- | --- |
| **Syntax & Grammar** | Line-oriented `id = Expr`, forward references, last-definition-wins, comments (`//`), full string escapes (`\n`, `\"`, `\uXXXX`), arrays, objects (quoted/unquoted keys), binary/unary ops, ternary `? :`, member access & array column pluck (`data.rows.title`) |
| **Streaming Resilience** | Incremental `StreamingParser::push(chunk)`, auto-closed open strings/escapes/brackets/calls/multiline ternaries, late-arriving fenced ` ```openui ` blocks, multiple joined fences |
| **Entry & Diagnostics** | `root` entry resolution, fallback to first root component with `no-root` warning, cycle detection (`cycle-detected`), graceful degradation on unknown components/functions |
| **Reactive `$state`** | `$var = default` declarations, two-way `$binding` on `Input`/`Checkbox`/`Switch`/`Select`/`Tabs`, `@Set($var, val)`, `@Reset($a, $b)`, ternary conditional rendering |
| **Built-in `@Functions`** | `@Count`, `@Sum`, `@Avg`, `@Min`, `@Max`, `@First`, `@Last`, `@Filter` (`==`, `!=`, `>`, `<`, `>=`, `<=`, `contains`), `@Sort` (`asc`/`desc`), `@Round`, `@Abs`, `@Floor`, `@Ceil`, `@Each`, `@Format`, `@If`, `@Upper`, `@Lower`, `@Join`, `@Slice`, `@Concat`, `@Coalesce`, plus custom host `@Functions` |
| **Actions & Data** | Lone `@Action(...)` without wrapper, composite `Action([...])` with sequential execution & flattening, `@ToAssistant(msg, context?)`, `@OpenUrl`, `@Set`, `@Reset`, `@Run`, custom host `@Actions`, `Query` & `Mutation` with `ToolProvider` |
| **Stored Messages & Patching** | `]]>openui:content`, `]]>openui:context`, `]]>openui:end` markers; `merge_programs()` incremental patching with orphan GC |

---

## Built-In Native GPUI Components (30+)

- **Layout:** `Stack`, `Row`, `Col`, `Card`, `CardHeader`, `Divider`, `Tabs`, `TabItem`
- **Typography & Feedback:** `Title`, `Text`, `TextContent`, `Callout`, `Alert`
- **Data Display:** `Badge`, `Tag`, `Stat`, `Metric`, `List`, `ListItem`, `Table`, `CodeBlock`
- **Data Visualization:** `BarChart` (with `Series` multi-series grouped bars & legend), `ProgressBar`, `Sparkline`
- **Interactive Controls:** `Button`, `Buttons`, `Checkbox`, `Switch`, `Input`, `Select`, `SelectItem`, `Form`, `FormControl`

---

## Linux Prerequisites & Headless Verification

On Ubuntu / Debian, install GPUI's native Vulkan, X11/Wayland, and fontconfig packages:

```bash
sudo apt-get install -y build-essential pkg-config libfontconfig-dev \
  libwayland-dev libx11-xcb-dev libxcb-randr0-dev libxcb-xfixes0-dev \
  libxkbcommon-dev libxkbcommon-x11-dev mesa-vulkan-drivers
```

Run tests and lints:

```bash
cargo test --all-targets
cargo clippy --all-targets -- -D warnings
```

Run headless on Linux CI with Mesa Lavapipe software Vulkan:

```bash
LIBGL_ALWAYS_SOFTWARE=1 VK_ICD_FILENAMES=/usr/share/vulkan/icd.d/lvp_icd.json \
  xvfb-run -a -s '-screen 0 1360x900x24' cargo run --example demo -- --inspector --instant
```

## License

Apache-2.0

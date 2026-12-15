use std::env;
use std::sync::atomic::{AtomicU64, Ordering};

use gpui::{
    App, Bounds, Context, Entity, FontWeight, Render, SharedString, Window, WindowBounds,
    WindowOptions, div, prelude::*, px, size,
};
use gpui_openui::{
    OpenUIRenderer, StreamEvent, StreamSpeed, Theme, ThemeMode, stream_demo_program,
};
use gpui_platform::application;

static GTM_STREAM_GEN: AtomicU64 = AtomicU64::new(0);

struct GtmViewPreset {
    id: &'static str,
    title: &'static str,
    source: &'static str,
}

const GTM_PRESETS: &[GtmViewPreset] = &[
    GtmViewPreset {
        id: "cockpit",
        title: "Deal Health Cockpit",
        source: GTM_COCKPIT,
    },
    GtmViewPreset {
        id: "waiting",
        title: "Waiting on Me",
        source: GTM_WAITING,
    },
    GtmViewPreset {
        id: "account",
        title: "Account Brief",
        source: GTM_ACCOUNT,
    },
    GtmViewPreset {
        id: "network",
        title: "Warm Network",
        source: GTM_NETWORK,
    },
];

const GTM_COCKPIT: &str = r#"root = Stack([hero, kpiRow, chartsRow, pipelineCard], "column", "m")
$quarter = "Q4"
$focusRisk = false
q4Rev = [310, 385, 440, 520, 610, 695]
q3Rev = [240, 275, 310, 345, 390, 430]
activeArr = $quarter == "Q3" ? q3Rev : q4Rev
hero = Card([CardHeader("Northstar Telemetry · GTM Brain (Dual-Target OpenUI 1.0)", "Same OpenUI Lang stream running in Next.js web & native 120fps Rust GPUI", Badge("Dual-Target · " + $quarter, "accent")), Row([Buttons([Button("Q4 Pipeline", @Set($quarter, "Q4"), $quarter == "Q4" ? "primary" : "secondary", null, "sm"), Button("Q3 Baseline", @Set($quarter, "Q3"), $quarter == "Q3" ? "primary" : "secondary", null, "sm"), Button("Sync CRM", @ToAssistant("Refresh Northstar Telemetry CRM snapshot for " + $quarter, {quarter: $quarter}), "ghost", null, "sm")], "row"), Switch("At-Risk Deals Only", $focusRisk, "Filters table reactively via @Filter")], "m", "center", "between", true)], "card", "column", "s")
kpiRow = Row([Stat("Weighted Pipeline", @Format(@Sum(activeArr) * 1000, "currency"), "+22.8% QoQ", "up"), Stat("Commit Coverage", "3.4x", "Target 3.0x", "up"), Stat("Median Cycle", "38 days", "-6d vs Q3", "up"), Stat("MEDDPICC Avg", "84 / 100", "4 exec sponsors", "up")], "m")
chartsRow = Row([trendCard, mixCard], "m")
trendCard = Card([CardHeader("Net New ARR Velocity ($K)", "Native GPUI canvas vector AreaChart"), AreaChart(["M1", "M2", "M3", "M4", "M5", "M6"], [Series("Closed + Commit ($K)", activeArr)], "linear", "Fiscal Month (" + $quarter + ")", "$K", 145)], "card", "column", "s")
mixCard = Card([CardHeader("MEDDPICC Deal Readiness", "Native GPUI canvas RadarChart"), RadarChart(["Metrics", "Econ Buyer", "Criteria", "Process", "Pain", "Champion"], [Series("Northstar", [92, 88, 84, 76, 95, 90]), Series("Target", [80, 80, 80, 80, 80, 80])])], "card", "column", "s")
deals = [{account: "Northstar Telemetry", stage: "Negotiation", acv: "$420k", score: 89, status: "Strong"}, {account: "Helios BioLabs", stage: "Security Review", acv: "$280k", score: 74, status: "Watch"}, {account: "Vanguard Freight", stage: "Legal Redline", acv: "$510k", score: 61, status: "At Risk"}, {account: "Cinder Robotics", stage: "Exec Sponsor", acv: "$195k", score: 91, status: "Ready"}]
shownDeals = $focusRisk ? @Filter(deals, "status", "==", "At Risk") : deals
pipelineCard = Card([CardHeader("Active Enterprise Pipeline", "Reactive table driven by $focusRisk + @Filter"), Table([Col("Account", shownDeals.account), Col("Stage", shownDeals.stage), Col("ACV", shownDeals.acv, "number"), Col("Score", shownDeals.score, "number"), Col("Health", shownDeals.status, "badge")])], "card", "column", "s")
"#;

const GTM_WAITING: &str = r#"root = Stack([banner, queueCard, stepsCard, actionCard], "column", "m")
$approved = false
banner = Callout($approved ? "success" : "info", $approved ? "Approvals Dispatched to RevOps" : "3 High-Leverage Decisions Waiting on You", $approved ? "Northstar Telemetry pricing & Vanguard Freight redline responses queued." : "Prioritized by close-date urgency and executive sponsor momentum.")
queueCard = Card([CardHeader("Waiting on Me Queue", "Interactive approvals with instant $state & @ToAssistant callbacks", Badge("3 items", "warning")), ListBlock([ListItem("Northstar Telemetry · Multi-year 12% ramp discount", "VP Eng signed off on SOC2; CFO review closes Friday", "$420k ACV", "success", @ToAssistant("Approve 12% ramp discount for Northstar Telemetry")), ListItem("Vanguard Freight · Data residency addendum", "EU-only inference cluster requested in eu-central-1", "$510k ACV", "warning", @ToAssistant("Review EU data residency clause for Vanguard Freight")), ListItem("Helios BioLabs · Pilot-to-annual conversion brief", "Usage hit 142% of sandbox GPU quota in 11 days", "$280k ACV", "info", @ToAssistant("Draft annual conversion offer for Helios BioLabs"))])], "card", "column", "s")
stepsCard = Card([CardHeader("Recommended Execution Sequence", "Optimal order for today's 45-minute executive block"), Steps([StepsItem("Approve Northstar Telemetry Ramp Schedule", "Unlocks counter-signature before Thursday board call."), StepsItem("Confirm eu-central-1 Capacity for Vanguard", "Send Terraform regional pinning proof from SRE."), StepsItem("Send Helios Annual Expansion Proposal", "Anchor on observed 142% sandbox utilization.")])], "card", "column", "s")
actionCard = Card([Buttons([Button("Approve Top Deal", Action([@Set($approved, true), @ToAssistant("Approved Northstar Telemetry ramp schedule", {deal: "Northstar Telemetry", acv: 420000})]), "primary"), Button("Reset Queue", @Reset($approved), "secondary")], "row")], "subtle", "column", "s")
"#;

const GTM_ACCOUNT: &str = r#"root = Stack([headerCard, metricsRow, splitRow], "column", "m")
headerCard = Card([CardHeader("Account Brief · Northstar Telemetry", "Series C Observability Platform · 480 Engineers · Champion: Maya Lin (VP Eng)", Badge("Commit · $420k", "success")), TagBlock(["Enterprise", "SOC2 Passed", "GPU Inference", "Multi-Year"])], "card", "column", "s")
metricsRow = Row([Card([MetricIndicatorInline("$420k", "+35% expansion", "Proposed Year-1 ACV", "up")], "card"), Card([MetricIndicatorWithStrikethrough("44 ms", "186 ms", "Observed Pilot P95 TTFT")], "card"), Card([MetricIndicatorInline("94%", "+18% WoW", "Weekly Active Seats", "up")], "card")], "m")
splitRow = Row([seatCard, stakeholderCard], "m")
seatCard = Card([CardHeader("Pilot Seat Allocation", "Native GPUI canvas Donut PieChart"), PieChart(["Platform Eng", "ML Infra", "SRE / Oncall", "Exec Sponsors"], [165, 118, 72, 18], "donut", "circular")], "card", "column", "s")
stakeholderCard = Card([CardHeader("Buying Committee", "Key stakeholders & verification status"), EntityList([{label: "Economic Buyer", value: "David Park · CFO (Aligned)"}, {label: "Technical Champion", value: "Maya Lin · VP Engineering"}, {label: "Security Sign-off", value: "Priya Nair · CISO (Approved)"}, {label: "Target Signature", value: "Dec 19, 2026"}])], "card", "column", "s")
"#;

const GTM_NETWORK: &str = r#"root = Stack([headerCard, pathsCard], "column", "m")
$strength = "all"
intros = [{contact: "Elena Rostova", role: "Board Advisor @ Northstar", connector: "Ashish Soni", strength: "strong", mutual: "Co-authored Rust infra RFC"}, {contact: "Marcus Vance", role: "SVP Ops @ Vanguard Freight", connector: "Rohan Mehta", strength: "strong", mutual: "Former Stripe leadership"}, {contact: "Dr. Linnea Holm", role: "CTO @ Helios BioLabs", connector: "Sarah Chen", strength: "warm", mutual: "YC W21 batchmates"}]
shown = $strength == "all" ? intros : @Filter(intros, "strength", "==", $strength)
headerCard = Card([CardHeader("Warm Network Intro Queue", "Filter verified executive paths using reactive Chips + @Filter", Badge(@Count(shown) + " paths", "accent")), Chips("strength", [ChipItem("all", "All Paths", "users"), ChipItem("strong", "Strong (1st-Degree)", "star"), ChipItem("warm", "Warm (2nd-Degree)", "sparkles")], "single", $strength)], "card", "column", "s")
pathsCard = Card([ListBlock(@Each(shown, "p", ListItem(p.contact + " · " + p.role, "Via " + p.connector + " — " + p.mutual, p.strength, p.strength == "strong" ? "success" : "info", @ToAssistant("Draft warm intro request via " + p.connector + " to " + p.contact))))], "card", "column", "s")
"#;

#[derive(Debug, Clone)]
struct Cli {
    view_idx: usize,
    theme_mode: ThemeMode,
    inspector: bool,
    speed: StreamSpeed,
    width: f32,
    height: f32,
}

impl Cli {
    fn parse() -> Self {
        let mut cfg = Self {
            view_idx: 0,
            theme_mode: ThemeMode::Dark,
            inspector: true,
            speed: StreamSpeed::Fast,
            width: 1360.0,
            height: 900.0,
        };
        let args: Vec<String> = env::args().collect();
        let mut i = 1;
        while i < args.len() {
            match args[i].as_str() {
                "--view" if i + 1 < args.len() => {
                    i += 1;
                    let k = args[i].to_lowercase();
                    if let Some(pos) = GTM_PRESETS.iter().position(|p| p.id == k) {
                        cfg.view_idx = pos;
                    }
                }
                "--theme" if i + 1 < args.len() => {
                    i += 1;
                    cfg.theme_mode = if args[i].eq_ignore_ascii_case("light") {
                        ThemeMode::Light
                    } else {
                        ThemeMode::Dark
                    };
                }
                "--no-inspector" => cfg.inspector = false,
                "--inspector" => cfg.inspector = true,
                "--instant" => cfg.speed = StreamSpeed::Instant,
                "--speed" if i + 1 < args.len() => {
                    i += 1;
                    cfg.speed = match args[i].to_lowercase().as_str() {
                        "slow" => StreamSpeed::Slow,
                        "normal" => StreamSpeed::Normal,
                        "instant" => StreamSpeed::Instant,
                        _ => StreamSpeed::Fast,
                    };
                }
                "--width" if i + 1 < args.len() => {
                    i += 1;
                    if let Ok(w) = args[i].parse::<f32>() {
                        cfg.width = w.clamp(640.0, 2560.0);
                    }
                }
                "--height" if i + 1 < args.len() => {
                    i += 1;
                    if let Ok(h) = args[i].parse::<f32>() {
                        cfg.height = h.clamp(480.0, 1600.0);
                    }
                }
                _ => {}
            }
            i += 1;
        }
        cfg
    }
}

struct GtmBrainApp {
    renderer: Entity<OpenUIRenderer>,
    theme_mode: ThemeMode,
    view_idx: usize,
    inspector: bool,
    speed: StreamSpeed,
}

impl GtmBrainApp {
    fn new(cli: Cli, cx: &mut Context<Self>) -> Self {
        let theme = Theme::from_mode(cli.theme_mode);
        let renderer = cx.new(|cx| OpenUIRenderer::with_builtins(theme, cx));
        let mut app = Self {
            renderer,
            theme_mode: cli.theme_mode,
            view_idx: cli.view_idx,
            inspector: cli.inspector,
            speed: cli.speed,
        };
        app.load_view(cli.view_idx, cx);
        app
    }

    fn theme(&self) -> Theme {
        Theme::from_mode(self.theme_mode)
    }

    fn load_view(&mut self, idx: usize, cx: &mut Context<Self>) {
        self.view_idx = idx % GTM_PRESETS.len();
        let preset = &GTM_PRESETS[self.view_idx];
        let generation = GTM_STREAM_GEN.fetch_add(1, Ordering::SeqCst) + 1;
        self.renderer.update(cx, |r, cx| r.reset(cx));
        let renderer = self.renderer.clone();
        let rx = stream_demo_program(preset.source, self.speed);

        cx.spawn(async move |this, cx| {
            while let Ok(ev) = rx.recv().await {
                if GTM_STREAM_GEN.load(Ordering::SeqCst) != generation {
                    break;
                }
                match ev {
                    StreamEvent::Chunk(chunk) => {
                        renderer.update(cx, |r, cx| r.push_chunk(&chunk, cx));
                        let _ = this.update(cx, |_, cx| cx.notify());
                    }
                    StreamEvent::Done | StreamEvent::Error(_) => {
                        renderer.update(cx, |r, cx| r.finish_stream(cx));
                        let _ = this.update(cx, |_, cx| cx.notify());
                        break;
                    }
                }
            }
        })
        .detach();
    }

    fn render_perf_hud(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let t = self.theme();
        let r = self.renderer.read(cx);
        let parse_us = r.parse_time_us();
        let eval_us = r.eval_time_us();
        let comps = r.eval_result().component_count;
        let chunks = r.token_count();
        let tps = r.throughput_chunks_per_sec();
        let source = r.source();
        let state = r.state();
        let is_streaming = r.is_streaming();

        let cell = |lbl: &'static str, val: String| {
            div()
                .flex()
                .flex_col()
                .flex_1()
                .min_w_0()
                .p(px(8.0))
                .gap(px(2.0))
                .rounded(px(7.0))
                .bg(t.bg_canvas)
                .border_1()
                .border_color(t.border)
                .child(
                    div()
                        .text_size(px(10.0))
                        .text_color(t.text_muted)
                        .child(lbl),
                )
                .child(
                    div()
                        .font_family("JetBrains Mono")
                        .text_size(px(12.5))
                        .font_weight(FontWeight::SEMIBOLD)
                        .text_color(t.text_primary)
                        .child(val),
                )
        };

        let all_lines: Vec<(usize, &str)> = source.lines().enumerate().collect();
        let start = all_lines.len().saturating_sub(10);
        let mut code = div()
            .flex()
            .flex_col()
            .w_full()
            .p(px(9.0))
            .gap(px(2.0))
            .rounded(px(8.0))
            .bg(t.bg_code)
            .border_1()
            .border_color(t.border)
            .font_family("JetBrains Mono")
            .text_size(px(10.5));
        for (idx, line) in &all_lines[start..] {
            let s = if line.chars().count() > 40 {
                format!("{}…", line.chars().take(39).collect::<String>())
            } else {
                (*line).to_string()
            };
            code = code.child(
                div()
                    .flex()
                    .flex_row()
                    .gap(px(6.0))
                    .child(
                        div()
                            .w(px(20.0))
                            .text_color(t.text_muted)
                            .child(format!("{:>2}", idx + 1)),
                    )
                    .child(div().flex_1().min_w_0().text_color(t.text_primary).child(s)),
            );
        }

        let mut st_box = div()
            .flex()
            .flex_col()
            .w_full()
            .rounded(px(8.0))
            .bg(t.bg_canvas)
            .border_1()
            .border_color(t.border)
            .overflow_hidden();
        if state.is_empty() {
            st_box = st_box.child(
                div()
                    .px(px(10.0))
                    .py(px(7.0))
                    .text_size(px(11.0))
                    .text_color(t.text_muted)
                    .child("No $state vars"),
            );
        } else {
            for (i, (k, v)) in state.iter().enumerate() {
                st_box = st_box.child(
                    div()
                        .flex()
                        .flex_row()
                        .justify_between()
                        .px(px(10.0))
                        .py(px(6.0))
                        .when(i > 0, |s| s.border_t_1().border_color(t.border))
                        .font_family("JetBrains Mono")
                        .text_size(px(11.0))
                        .child(div().text_color(t.accent).child(format!("${k}")))
                        .child(
                            div()
                                .text_color(t.text_primary)
                                .child(v.to_display_string()),
                        ),
                );
            }
        }

        div()
            .w(px(370.0))
            .h_full()
            .flex()
            .flex_col()
            .gap(px(12.0))
            .p(px(14.0))
            .bg(t.bg_surface)
            .border_l_1()
            .border_color(t.border)
            .child(
                div()
                    .flex()
                    .flex_row()
                    .items_center()
                    .justify_between()
                    .child(
                        div()
                            .text_size(px(13.0))
                            .font_weight(FontWeight::SEMIBOLD)
                            .text_color(t.text_primary)
                            .child("Perf HUD · Streaming Inspector"),
                    )
                    .child(
                        div()
                            .px(px(7.0))
                            .py(px(2.0))
                            .rounded(px(999.0))
                            .bg(if is_streaming { t.accent_soft } else { t.success_soft })
                            .text_size(px(10.5))
                            .font_weight(FontWeight::MEDIUM)
                            .text_color(if is_streaming { t.accent } else { t.success })
                            .child(if is_streaming { "Streaming" } else { "Synced" }),
                    ),
            )
            .child(
                div()
                    .flex()
                    .flex_row()
                    .gap(px(6.0))
                    .child(cell("Parse", format!("{parse_us} µs")))
                    .child(cell("Eval", format!("{eval_us} µs"))),
            )
            .child(
                div()
                    .flex()
                    .flex_row()
                    .gap(px(6.0))
                    .child(cell("Components", comps.to_string()))
                    .child(cell("Throughput", format!("{tps:.0} ch/s ({chunks})"))),
            )
            .child(
                div()
                    .flex()
                    .flex_col()
                    .gap(px(5.0))
                    .child(
                        div()
                            .text_size(px(11.0))
                            .font_weight(FontWeight::SEMIBOLD)
                            .text_color(t.text_secondary)
                            .child("Shared OpenUI Lang 1.0 Stream (Web + GPUI)"),
                    )
                    .child(code),
            )
            .child(
                div()
                    .flex()
                    .flex_col()
                    .gap(px(5.0))
                    .child(
                        div()
                            .text_size(px(11.0))
                            .font_weight(FontWeight::SEMIBOLD)
                            .text_color(t.text_secondary)
                            .child("Live Reactive $state"),
                    )
                    .child(st_box),
            )
            .child(
                div()
                    .p(px(10.0))
                    .rounded(px(8.0))
                    .bg(t.accent_soft)
                    .border_1()
                    .border_color(t.accent)
                    .text_size(px(11.5))
                    .text_color(t.text_primary)
                    .child("Dual-Target Proof: This exact OpenUI Lang 1.0 stream renders natively here in Rust GPUI (0ms JS) and in Next.js (`Ashish-Soni08/gtm-brain`)."),
            )
    }
}

impl Render for GtmBrainApp {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let t = self.theme();

        let mut nav = div()
            .flex()
            .flex_row()
            .items_center()
            .gap(px(4.0))
            .p(px(3.0))
            .rounded(px(8.0))
            .bg(t.bg_canvas)
            .border_1()
            .border_color(t.border);

        for (idx, preset) in GTM_PRESETS.iter().enumerate() {
            let active = idx == self.view_idx;
            nav = nav.child(
                div()
                    .id(SharedString::from(format!("gtm-nav-{}", preset.id)))
                    .cursor_pointer()
                    .px(px(10.0))
                    .py(px(5.0))
                    .rounded(px(6.0))
                    .text_size(px(12.0))
                    .font_weight(FontWeight::MEDIUM)
                    .when(active, |s| {
                        s.bg(t.bg_surface)
                            .text_color(t.text_primary)
                            .border_1()
                            .border_color(t.border_strong)
                    })
                    .when(!active, |s| {
                        s.text_color(t.text_secondary)
                            .hover(|h| h.bg(t.bg_hover).text_color(t.text_primary))
                    })
                    .on_click(cx.listener(move |app, _, _, cx| app.load_view(idx, cx)))
                    .child(preset.title),
            );
        }

        let top_bar = div()
            .flex()
            .flex_row()
            .w_full()
            .h(px(54.0))
            .px(px(16.0))
            .items_center()
            .justify_between()
            .bg(t.bg_surface)
            .border_b_1()
            .border_color(t.border)
            .child(
                div()
                    .flex()
                    .flex_row()
                    .items_center()
                    .gap(px(9.0))
                    .child(
                        div()
                            .w(px(24.0))
                            .h(px(24.0))
                            .rounded(px(6.0))
                            .bg(t.accent)
                            .flex()
                            .items_center()
                            .justify_center()
                            .text_size(px(12.0))
                            .font_weight(FontWeight::BOLD)
                            .text_color(t.text_on_accent)
                            .child("N"),
                    )
                    .child(
                        div()
                            .text_size(px(14.0))
                            .font_weight(FontWeight::SEMIBOLD)
                            .text_color(t.text_primary)
                            .child("GTM Brain · Native GPUI"),
                    )
                    .child(
                        div()
                            .px(px(7.0))
                            .py(px(2.0))
                            .rounded(px(999.0))
                            .bg(t.success_soft)
                            .font_family("JetBrains Mono")
                            .text_size(px(10.5))
                            .text_color(t.success)
                            .child("82/82 OpenUI 1.0"),
                    ),
            )
            .child(nav)
            .child(
                div()
                    .flex()
                    .flex_row()
                    .items_center()
                    .gap(px(6.0))
                    .child(
                        div()
                            .id("gtm-replay")
                            .cursor_pointer()
                            .px(px(10.0))
                            .py(px(5.0))
                            .rounded(px(6.0))
                            .bg(t.bg_elevated)
                            .border_1()
                            .border_color(t.border_strong)
                            .text_size(px(12.0))
                            .text_color(t.text_primary)
                            .on_click(cx.listener(|app, _, _, cx| {
                                let i = app.view_idx;
                                app.load_view(i, cx);
                            }))
                            .child("Replay"),
                    )
                    .child(
                        div()
                            .id("gtm-theme")
                            .cursor_pointer()
                            .px(px(10.0))
                            .py(px(5.0))
                            .rounded(px(6.0))
                            .bg(t.bg_elevated)
                            .border_1()
                            .border_color(t.border_strong)
                            .text_size(px(12.0))
                            .text_color(t.text_primary)
                            .on_click(cx.listener(|app, _, _, cx| {
                                app.theme_mode = match app.theme_mode {
                                    ThemeMode::Dark => ThemeMode::Light,
                                    ThemeMode::Light => ThemeMode::Dark,
                                };
                                let next = app.theme();
                                app.renderer.update(cx, |r, cx| r.set_theme(next, cx));
                                cx.notify();
                            }))
                            .child(match self.theme_mode {
                                ThemeMode::Dark => "Light",
                                ThemeMode::Light => "Dark",
                            }),
                    ),
            );

        let mut split = div().flex().flex_row().flex_1().min_h_0().w_full().child(
            div()
                .id("gtm-canvas")
                .flex_1()
                .min_w_0()
                .h_full()
                .overflow_y_scroll()
                .p(px(16.0))
                .child(
                    div()
                        .flex()
                        .flex_col()
                        .w_full()
                        .max_w(px(960.0))
                        .mx_auto()
                        .child(self.renderer.clone()),
                ),
        );

        if self.inspector {
            split = split.child(self.render_perf_hud(cx));
        }

        div()
            .flex()
            .flex_col()
            .size_full()
            .bg(t.bg_canvas)
            .text_color(t.text_primary)
            .child(top_bar)
            .child(split)
    }
}

fn main() {
    let cli = Cli::parse();
    application().run(move |cx: &mut App| {
        cx.on_window_closed(|cx, _| {
            if cx.windows().is_empty() {
                cx.quit();
            }
        })
        .detach();

        let bounds = Bounds::centered(None, size(px(cli.width), px(cli.height)), cx);
        let cli_clone = cli.clone();
        let opening = cx.open_window(
            WindowOptions {
                window_bounds: Some(WindowBounds::Windowed(bounds)),
                ..Default::default()
            },
            move |_window, cx| cx.new(|cx| GtmBrainApp::new(cli_clone, cx)),
        );
        cx.spawn(async move |cx| {
            if let Err(err) = opening.await {
                eprintln!("gtm_brain: failed to open GPUI window: {err:#}");
                cx.update(|cx| cx.quit());
            }
        })
        .detach();
        cx.activate(true);
    });
}

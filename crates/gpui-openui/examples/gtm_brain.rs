mod common;

use gpui::{Context, Entity, FontWeight, Render, SharedString, Window, div, prelude::*, px};
use gpui_openui::{
    DesignSystemId, OpenUIRenderer, StreamSpeed, Theme, ThemeMode, stream_demo_program,
};

use common::{
    ExampleCliArgs, InspectorConfig, StreamController, launch_example_window,
    render_design_system_bar, render_streaming_inspector, run_agent_auto_step,
};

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

struct GtmBrainApp {
    renderer: Entity<OpenUIRenderer>,
    streams: StreamController,
    design_system: DesignSystemId,
    view_idx: usize,
    inspector: bool,
    speed: StreamSpeed,
    agent_step_idx: usize,
    agent_note: Option<String>,
}

impl GtmBrainApp {
    fn new(cli: ExampleCliArgs, cx: &mut Context<Self>) -> Self {
        let theme = Theme::preset(cli.design_system);
        let renderer = cx.new(|cx| OpenUIRenderer::with_builtins(theme, cx));
        let mut app = Self {
            renderer,
            streams: StreamController::new(),
            design_system: cli.design_system,
            view_idx: cli.preset_idx,
            inspector: cli.inspector_open,
            speed: cli.speed,
            agent_step_idx: 0,
            agent_note: None,
        };
        app.load_view(cli.preset_idx, cx);
        app
    }

    fn theme(&self) -> Theme {
        Theme::preset(self.design_system)
    }

    fn set_design_system(&mut self, ds: DesignSystemId, cx: &mut Context<Self>) {
        self.design_system = ds;
        let next = self.theme();
        self.renderer.update(cx, |r, cx| r.set_theme(next, cx));
        cx.notify();
    }

    fn load_view(&mut self, idx: usize, cx: &mut Context<Self>) {
        self.view_idx = idx % GTM_PRESETS.len();
        self.agent_step_idx = 0;
        self.agent_note = None;
        let rx = stream_demo_program(GTM_PRESETS[self.view_idx].source, self.speed);
        self.streams
            .consume(self.renderer.clone(), rx, |_app, _err| {}, cx);
    }

    fn agent_step(&mut self, cx: &mut Context<Self>) {
        let note = run_agent_auto_step(&self.renderer, &mut self.agent_step_idx, cx);
        self.agent_note = Some(note);
        cx.notify();
    }
}

impl Render for GtmBrainApp {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let t = self.renderer.read(cx).theme().clone();

        let mut nav = div()
            .flex()
            .flex_row()
            .items_center()
            .gap(px(4.0))
            .p(px(3.0))
            .rounded(px(t.radius_md))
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
                    .rounded(px(t.radius_sm))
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
            .h(px(50.0))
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
                            .rounded(px(t.radius_sm))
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
                            .font_family(t.font_mono)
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
                            .rounded(px(t.radius_sm))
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
                            .rounded(px(t.radius_sm))
                            .bg(t.bg_elevated)
                            .border_1()
                            .border_color(t.border_strong)
                            .text_size(px(12.0))
                            .text_color(t.text_primary)
                            .on_click(cx.listener(|app, _, _, cx| {
                                let next = match app.theme().mode {
                                    ThemeMode::Dark => DesignSystemId::ShadcnPaper,
                                    ThemeMode::Light => DesignSystemId::CatppuccinMocha,
                                };
                                app.set_design_system(next, cx);
                            }))
                            .child(match t.mode {
                                ThemeMode::Dark => "Light",
                                ThemeMode::Light => "Dark",
                            }),
                    ),
            );

        let ds_bar = render_design_system_bar(
            self.design_system,
            &t,
            |app: &mut Self, ds, cx| app.set_design_system(ds, cx),
            cx,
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
            let on_step = cx.listener(|app, _ev, _window, cx| app.agent_step(cx));
            let r = self.renderer.read(cx);
            split = split.child(render_streaming_inspector(
                r,
                &t,
                InspectorConfig {
                    title: "Perf HUD · Native GPUI",
                    complete_label: "Synced",
                    stream_heading: "Shared OpenUI Lang 1.0 Stream (Web + GPUI)".into(),
                    state_heading: "Live Reactive $state",
                    show_action_log: false,
                    footer_note: Some("Dual-Target Proof: This exact OpenUI Lang 1.0 stream renders natively here in Rust GPUI (0ms JS) and in Next.js (`Ashish-Soni08/gtm-brain`)."),
                    agent_note: self.agent_note.as_deref(),
                    width_px: 368.0,
                    max_lines: 7,
                    max_line_chars: 36,
                },
                Some(Box::new(on_step)),
            ));
        }

        div()
            .flex()
            .flex_col()
            .size_full()
            .bg(t.bg_canvas)
            .text_color(t.text_primary)
            .child(top_bar)
            .child(ds_bar)
            .child(split)
    }
}

fn main() {
    let ids: Vec<&str> = GTM_PRESETS.iter().map(|p| p.id).collect();
    let cli = ExampleCliArgs::parse("--view", &ids, true, StreamSpeed::Fast, 1360.0, 900.0);
    launch_example_window("gtm_brain", cli.width, cli.height, move |_window, cx| {
        GtmBrainApp::new(cli, cx)
    });
}

use std::io::{BufRead, BufReader};
use std::thread;
use std::time::Duration;

use async_channel::{Receiver, unbounded};
use serde_json::{Value as JsonValue, json};

/// Streaming event emitted by either a live SSE provider or the built-in Demo Streamer.
#[derive(Debug, Clone)]
pub enum StreamEvent {
    Chunk(String),
    Done,
    Error(String),
}

/// Supported live LLM streaming providers (all OpenAI-compatible SSE endpoints).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum LlmProvider {
    OpenUIGateway,
    NebiusTokenFactory,
    OpenAI,
    Custom(String),
}

impl LlmProvider {
    pub fn display_name(&self) -> &str {
        match self {
            LlmProvider::OpenUIGateway => "OpenUI Gateway",
            LlmProvider::NebiusTokenFactory => "Nebius Token Factory",
            LlmProvider::OpenAI => "OpenAI",
            LlmProvider::Custom(name) => name.as_str(),
        }
    }
}

/// Configuration for streaming OpenUI Lang 1.0 over Server-Sent Events (SSE).
#[derive(Debug, Clone)]
pub struct SseClientConfig {
    pub provider: LlmProvider,
    pub endpoint: String,
    pub api_key: String,
    pub model: String,
}

impl SseClientConfig {
    /// Detect the first configured provider from standard environment variables:
    /// 1. `THESYS_API_KEY` (OpenUI Gateway)
    /// 2. `NEBIUS_API_KEY` (Nebius Token Factory)
    /// 3. `OPENAI_API_KEY` (OpenAI)
    pub fn from_env() -> Option<Self> {
        if let Ok(key) = std::env::var("THESYS_API_KEY")
            && !key.trim().is_empty()
        {
            return Some(Self {
                provider: LlmProvider::OpenUIGateway,
                endpoint: std::env::var("OPENUI_GATEWAY_URL")
                    .unwrap_or_else(|_| "https://api.thesys.dev/v1/embed/chat/completions".into()),
                api_key: key,
                model: std::env::var("OPENUI_MODEL")
                    .unwrap_or_else(|_| "c1/anthropic/claude-sonnet-4/v-20250617".into()),
            });
        }
        if let Ok(key) = std::env::var("NEBIUS_API_KEY")
            && !key.trim().is_empty()
        {
            return Some(Self {
                provider: LlmProvider::NebiusTokenFactory,
                endpoint: std::env::var("NEBIUS_API_URL").unwrap_or_else(|_| {
                    "https://api.tokenfactory.nebius.com/v1/chat/completions".into()
                }),
                api_key: key,
                model: std::env::var("NEBIUS_MODEL")
                    .unwrap_or_else(|_| "Qwen/Qwen3-235B-A22B-Instruct-2507".into()),
            });
        }
        if let Ok(key) = std::env::var("OPENAI_API_KEY")
            && !key.trim().is_empty()
        {
            return Some(Self {
                provider: LlmProvider::OpenAI,
                endpoint: std::env::var("OPENAI_API_URL")
                    .unwrap_or_else(|_| "https://api.openai.com/v1/chat/completions".into()),
                api_key: key,
                model: std::env::var("OPENAI_MODEL").unwrap_or_else(|_| "gpt-4.1-mini".into()),
            });
        }
        None
    }
}

/// Start an asynchronous SSE chat-completion stream on a background thread and return a
/// `Receiver<StreamEvent>` suitable for consumption directly inside GPUI `cx.spawn(...)`.
pub fn stream_chat_completion(
    config: SseClientConfig,
    system_prompt: String,
    user_prompt: String,
) -> Receiver<StreamEvent> {
    let (tx, rx) = unbounded();

    thread::spawn(move || {
        let body = json!({
            "model": config.model,
            "stream": true,
            "temperature": 0.2,
            "messages": [
                { "role": "system", "content": system_prompt },
                { "role": "user", "content": user_prompt }
            ]
        });

        let response = ureq::post(&config.endpoint)
            .header("Authorization", &format!("Bearer {}", config.api_key))
            .header("Content-Type", "application/json")
            .header("Accept", "text/event-stream")
            .send_json(body);

        let resp = match response {
            Ok(r) => r,
            Err(err) => {
                let _ = tx.send_blocking(StreamEvent::Error(format!(
                    "{} request failed: {err}",
                    config.provider.display_name()
                )));
                return;
            }
        };

        let reader = BufReader::new(resp.into_body().into_reader());
        for line_res in reader.lines() {
            let Ok(line) = line_res else {
                break;
            };
            let trimmed = line.trim();
            if trimmed.is_empty() || trimmed.starts_with(':') {
                continue;
            }
            if let Some(payload) = trimmed.strip_prefix("data:") {
                let data = payload.trim();
                if data == "[DONE]" {
                    break;
                }
                if let Some(delta) = parse_sse_delta(data)
                    && !delta.is_empty()
                    && tx.send_blocking(StreamEvent::Chunk(delta)).is_err()
                {
                    return;
                }
            }
        }

        let _ = tx.send_blocking(StreamEvent::Done);
    });

    rx
}

/// Parse an OpenAI-compatible SSE `data:` JSON chunk and extract `choices[0].delta.content`.
pub fn parse_sse_delta(json_payload: &str) -> Option<String> {
    let parsed: JsonValue = serde_json::from_str(json_payload).ok()?;
    parsed
        .get("choices")?
        .get(0)?
        .get("delta")?
        .get("content")?
        .as_str()
        .map(str::to_string)
}

/// Playback speed for the zero-key token-by-token Demo Streamer.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum StreamSpeed {
    Slow,
    Normal,
    Fast,
    Instant,
}

impl StreamSpeed {
    pub fn delay(&self) -> Duration {
        match self {
            StreamSpeed::Slow => Duration::from_millis(28),
            StreamSpeed::Normal => Duration::from_millis(12),
            StreamSpeed::Fast => Duration::from_millis(4),
            StreamSpeed::Instant => Duration::ZERO,
        }
    }

    pub fn label(&self) -> &'static str {
        match self {
            StreamSpeed::Slow => "0.5x",
            StreamSpeed::Normal => "1x",
            StreamSpeed::Fast => "2.5x",
            StreamSpeed::Instant => "Instant",
        }
    }
}

/// Stream a local OpenUI Lang 1.0 program token-by-token into a `Receiver<StreamEvent>`,
/// allowing zero-key interactive streaming demos and automated tests.
pub fn stream_demo_program(source: &str, speed: StreamSpeed) -> Receiver<StreamEvent> {
    let (tx, rx) = unbounded();
    let owned = source.to_string();

    if speed == StreamSpeed::Instant {
        let _ = tx.try_send(StreamEvent::Chunk(owned));
        let _ = tx.try_send(StreamEvent::Done);
        return rx;
    }

    thread::spawn(move || {
        let chunks = split_into_llm_tokens(&owned);
        let delay = speed.delay();
        for chunk in chunks {
            if tx.send_blocking(StreamEvent::Chunk(chunk)).is_err() {
                return;
            }
            thread::sleep(delay);
        }
        let _ = tx.send_blocking(StreamEvent::Done);
    });

    rx
}

/// Split an OpenUI Lang program into realistic ~4–10 character LLM token slices.
pub fn split_into_llm_tokens(source: &str) -> Vec<String> {
    let mut chunks = Vec::new();
    let mut current = String::new();

    for ch in source.chars() {
        current.push(ch);
        let should_flush = ch == '\n'
            || ch == ','
            || ch == '('
            || ch == ')'
            || ch == '['
            || ch == ']'
            || current.len() >= 10;
        if should_flush {
            chunks.push(std::mem::take(&mut current));
        }
    }
    if !current.is_empty() {
        chunks.push(current);
    }
    chunks
}

/// Built-in showcase preset descriptor.
#[derive(Debug, Clone, Copy)]
pub struct DemoPreset {
    pub id: &'static str,
    pub title: &'static str,
    pub subtitle: &'static str,
    pub source: &'static str,
}

/// Four curated OpenUI Lang 1.0 presets exercising every major language and component feature.
pub const DEMO_PRESETS: &[DemoPreset] = &[
    DemoPreset {
        id: "dashboard",
        title: "Revenue & Telemetry",
        subtitle: "Reactive timeframe switching, @Sum/@Avg KPIs, BarChart & Table",
        source: PRESET_DASHBOARD,
    },
    DemoPreset {
        id: "incident",
        title: "Incident Triage",
        subtitle: "Interactive pre-flight Checklist, Callouts, CodeBlock & @Actions",
        source: PRESET_INCIDENT,
    },
    DemoPreset {
        id: "filter",
        title: "Reactive Explorer",
        subtitle: "@Filter, @Sort, @Each, Tabs, Switches & conditional rendering",
        source: PRESET_FILTER,
    },
    DemoPreset {
        id: "form",
        title: "Quota Configurator",
        subtitle: "Form, Input, Select, Switch, live pricing math & composite Action",
        source: PRESET_FORM,
    },
];

pub const PRESET_DASHBOARD: &str = r#"root = Stack([headerCard, kpiRow, chartsRow, tableCard], "col", "m")
$range = "30d"
rev7 = [42, 48, 51, 46, 59, 64, 68]
rev30 = [184, 212, 246, 238, 291, 318, 354]
rev90 = [540, 610, 695, 728, 812, 884, 962]
cost7 = [18, 19, 20, 19, 21, 22, 23]
cost30 = [68, 72, 76, 75, 81, 84, 88]
cost90 = [195, 210, 224, 232, 248, 255, 268]
activeRev = $range == "7d" ? rev7 : ($range == "90d" ? rev90 : rev30)
activeCost = $range == "7d" ? cost7 : ($range == "90d" ? cost90 : cost30)
labels = $range == "7d" ? ["Mon", "Tue", "Wed", "Thu", "Fri", "Sat", "Sun"] : ($range == "90d" ? ["M1", "M2", "M3", "M4", "M5", "M6", "M7"] : ["W1", "W2", "W3", "W4", "W5", "W6", "W7"])
headerCard = Card([headerTop, rangeControls], "default", "col", "s")
headerTop = CardHeader("Cloud Inference & Revenue Telemetry", "Live OpenUI Lang 1.0 stream · Showing window: " + $range, Badge("Live · " + $range, "success"))
rangeControls = Row([rangeButtons, exportBtn], "s", "center", "between", true)
rangeButtons = Buttons([btn7d, btn30d, btn90d], "row")
btn7d = Button("7 Days", @Set($range, "7d"), $range == "7d" ? "primary" : "secondary", null, "sm")
btn30d = Button("30 Days", @Set($range, "30d"), $range == "30d" ? "primary" : "secondary", null, "sm")
btn90d = Button("90 Days", @Set($range, "90d"), $range == "90d" ? "primary" : "secondary", null, "sm")
exportBtn = Button("Explain Anomaly", @ToAssistant("Explain the revenue jump in the " + $range + " window", {window: $range, totalRevenueK: @Sum(activeRev)}), "ghost", null, "sm")
kpiRow = Row([kpiRev, kpiAvg, kpiPeak, kpiMargin], "m")
kpiRev = Stat("Gross Revenue", @Format(@Sum(activeRev) * 1000, "currency"), "+18.4% vs prior", "up")
kpiAvg = Stat("Avg / Period", @Format(@Round(@Avg(activeRev), 1) * 1000, "currency"), "p50 steady", "up")
kpiPeak = Stat("Peak Throughput", @Format(@Max(activeRev), "number") + "k req", "Peak slot", "up")
kpiMargin = Stat("Gross Margin", @Format(@Round((@Sum(activeRev) - @Sum(activeCost)) / @Sum(activeRev) * 100, 1), "percent"), "GPU utilization 89%", "up")
chartsRow = Row([chartCard, mixCard], "m")
chartCard = Card([chartHeader, revChart, sloBar], "default", "col", "s")
chartHeader = CardHeader("Revenue vs Compute Cost ($K)", "Native GPUI grouped BarChart driven by @Sum and $range", Badge("120fps GPUI", "accent"))
revChart = BarChart(labels, [Series("Revenue ($K)", activeRev), Series("Compute ($K)", activeCost)], "grouped", "Reporting Period (" + $range + ")", "USD Thousands", 110)
sloBar = ProgressBar(94, 100, "Quarterly ARR Target Attainment ($1.88M / $2.00M)", "success")
mixCard = Card([mixHeader, fleetDonut], "default", "col", "s")
mixHeader = CardHeader("GPU Fleet Revenue Mix", "Native GPUI canvas vector Donut PieChart", Badge("82/82 Std", "info"))
fleetDonut = PieChart(["us-west-2", "eu-central-1", "us-east-1", "ap-northeast-1"], [256, 192, 160, 96], "donut", "circular")
tableCard = Card([tableHeader, regionTable], "default", "col", "s")
tableHeader = CardHeader("Cluster Fleet Breakdown", "Sorted by active GPU revenue contribution")
regionTable = Table([Col("Region", ["us-west-2", "eu-central-1", "us-east-1", "ap-northeast-1"]), Col("GPUs", [256, 192, 160, 96], "number"), Col("P95 TTFT", ["42 ms", "51 ms", "48 ms", "63 ms"], "number"), Col("Status", ["Healthy", "Healthy", "Degraded", "Healthy"], "badge")])
"#;

pub const PRESET_INCIDENT: &str = r#"root = Stack([alertBanner, summaryRow, checklistCard, mitigationCard, actionBar], "col", "m")
$chkCanary = true
$chkMetrics = true
$chkRollback = false
$chkStakeholders = false
$mitigated = false
doneCount = ($chkCanary ? 1 : 0) + ($chkMetrics ? 1 : 0) + ($chkRollback ? 1 : 0) + ($chkStakeholders ? 1 : 0)
alertBanner = Callout($mitigated ? "success" : "warning", $mitigated ? "INC-4821 Mitigated — Traffic Stable" : "INC-4821 · Elevated P99 Latency in us-east-1", $mitigated ? "Canary rollback completed and P99 latency returned to 44 ms across all edge nodes." : "Streaming SSE edge workers observed 3.4x tail latency spike after deploy v2.18.4.")
summaryRow = Row([statSev, statP99, statErr], "m")
statSev = Stat("Severity", $mitigated ? "Resolved" : "SEV-2", "us-east-1 edge", $mitigated ? "up" : "down")
statP99 = Stat("P99 Latency", $mitigated ? "44 ms" : "612 ms", $mitigated ? "-92% recovered" : "+340% spike", $mitigated ? "up" : "down")
statErr = Stat("Error Budget", "99.91%", "0.09% burn today", "neutral")
checklistCard = Card([chkHeader, chkProgress, chk1, chk2, chk3, chk4], "default", "col", "s")
chkHeader = CardHeader("Rollout Verification Checklist", "Toggle items live — progress updates reactively without LLM roundtrips", Badge(doneCount + "/4 verified", doneCount == 4 ? "success" : "warning"))
chkProgress = ProgressBar(doneCount, 4, "Pre-flight Readiness", doneCount == 4 ? "success" : "accent")
chk1 = Checkbox("Freeze automated canary promotion in us-east-1", $chkCanary, "Stops v2.18.4 from expanding beyond 15% of edge traffic")
chk2 = Checkbox("Confirm Vulkan & SSE buffer pool metrics", $chkMetrics, "Verify zero backpressure drops across active streaming sockets")
chk3 = Checkbox("Execute instant rollback to release v2.18.3", $chkRollback, "Reverts connection pool timeout regression in gateway-proxy")
chk4 = Checkbox("Post incident update to #ops-incident channel", $chkStakeholders, "Notifies enterprise support and updates public status page")
mitigationCard = Card([codeHeader, rollbackCmd], "default", "col", "s")
codeHeader = CardHeader("Mitigation Runbook Command", "Verified idempotent rollback command")
rollbackCmd = CodeBlock("kubectl -n edge-gateway rollout undo deploy/sse-router --to-revision=41\nkubectl -n edge-gateway rollout status deploy/sse-router --timeout=60s", "bash", "rollback-us-east-1.sh")
actionBar = Card([actionHeader, actionBtns], "subtle", "col", "s")
actionHeader = CardHeader("Incident Actions", "Composite Action([...]) dispatches reactive state updates & host callbacks")
actionBtns = Buttons([btnMitigate, btnReset, btnPostmortem, btnDocs], "row")
btnMitigate = Button("Mark Mitigated", Action([@Set($mitigated, true), @Set($chkRollback, true), @Set($chkStakeholders, true), @ToAssistant("Incident INC-4821 marked mitigated", {incident: "INC-4821", checklistComplete: true})]), "primary")
btnReset = Button("Reset Checklist", @Reset($chkCanary, $chkMetrics, $chkRollback, $chkStakeholders, $mitigated), "secondary")
btnPostmortem = Button("Draft Postmortem", @ToAssistant("Draft a concise blameless postmortem for INC-4821"), "secondary")
btnDocs = Button("Open Runbook", @OpenUrl("https://www.openui.com/docs/openui-lang/actions"), "ghost")
"#;

pub const PRESET_FILTER: &str = r#"root = Stack([heroCard, mainTabs], "col", "m")
$category = "all"
$sortDesc = true
$showOnlyHigh = false
$activeTab = "services"
services = [{name: "openui-parser-rs", category: "core", latency: 0.14, health: "Healthy", priority: "high"}, {name: "gpui-scene-renderer", category: "render", latency: 1.8, health: "Healthy", priority: "high"}, {name: "sse-token-bridge", category: "stream", latency: 4.2, health: "Healthy", priority: "medium"}, {name: "lavapipe-ci-runner", category: "render", latency: 18.5, health: "Degraded", priority: "high"}, {name: "prompt-schema-gen", category: "core", latency: 0.08, health: "Healthy", priority: "low"}]
byCat = $category == "all" ? services : @Filter(services, "category", "==", $category)
filtered = $showOnlyHigh ? @Filter(byCat, "priority", "==", "high") : byCat
ordered = @Sort(filtered, "latency", $sortDesc ? "desc" : "asc")
heroCard = Card([heroHeader, filterRow, toggleRow], "default", "col", "s")
heroHeader = CardHeader("Reactive @Filter + @Sort + @Each Explorer", "Zero server roundtrips — click filters or switches to recompute GPUI views live", Badge(@Count(ordered) + " of " + @Count(services) + " services", "accent"))
filterRow = Buttons([fAll, fCore, fRender, fStream, fReset], "row")
fAll = Button("All", @Set($category, "all"), $category == "all" ? "primary" : "secondary", null, "sm")
fCore = Button("Core", @Set($category, "core"), $category == "core" ? "primary" : "secondary", null, "sm")
fRender = Button("Render", @Set($category, "render"), $category == "render" ? "primary" : "secondary", null, "sm")
fStream = Button("Stream", @Set($category, "stream"), $category == "stream" ? "primary" : "secondary", null, "sm")
fReset = Button("Reset", @Reset($category, $sortDesc, $showOnlyHigh), "ghost", null, "sm")
toggleRow = Row([swSort, swHigh], "l")
swSort = Switch("Sort slowest first", $sortDesc, "Uses @Sort(filtered, \"latency\", \"desc\"|\"asc\")")
swHigh = Switch("High priority only", $showOnlyHigh, "Chains @Filter on priority == \"high\"")
mainTabs = Tabs([tabServices, tabStats], $activeTab)
tabServices = TabItem("services", "Service List (@Each)", servicesList)
servicesList = List(@Each(ordered, "s", ListItem(s.name, "Category: " + s.category + " · Priority: " + s.priority, s.latency + " ms", s.health == "Healthy" ? "success" : "warning")))
tabStats = TabItem("stats", "Computed Metrics", statsStack)
statsStack = Stack([statsRow, sparkCard], "col", "m")
statsRow = Row([stCount, stAvg, stMax], "m")
stCount = Stat("Visible Services", @Count(ordered), "Filtered live", "neutral")
stAvg = Stat("Mean Latency", @Round(@Avg(ordered.latency), 2) + " ms", "Column pluck: ordered.latency", "up")
stMax = Stat("Max Latency", @Max(ordered.latency) + " ms", "Worst case", "neutral")
sparkCard = Card([CardHeader("Latency Distribution", "Column-plucked directly via `ordered.latency`"), Sparkline(ordered.latency, "ms per service", "accent")], "default", "col", "s")
"#;

pub const PRESET_FORM: &str = r#"root = Stack([introCard, configForm, summaryCard], "col", "m")
$org = "Acme Robotics"
$email = "platform@acmerobotics.ai"
$plan = "scale"
$ha = true
$submitted = false
basePrice = $plan == "starter" ? 49 : ($plan == "enterprise" ? 690 : 199)
haFee = $ha ? 80 : 0
monthlyTotal = basePrice + haFee
introCard = Card([CardHeader("Dedicated Inference Quota Configurator", "Reactive Form + Select + Switch + live pricing expression", Badge($submitted ? "Submitted" : "Draft", $submitted ? "success" : "info"))], "default", "col", "s")
configForm = Card([formBody], "default", "col", "m")
formBody = Form("quota_request", formActions, [orgField, emailField, planField, haSwitch])
orgField = FormControl("Organization Name", Input("org", "Enter organization", "text", null, $org), "Appears on invoices and cluster RBAC namespace")
emailField = FormControl("Technical Contact Email", Input("email", "ops@company.com", "email", null, $email))
planField = FormControl("Compute Tier", Select("plan", [SelectItem("starter", "Starter ($49/mo)"), SelectItem("scale", "Scale ($199/mo)"), SelectItem("enterprise", "Enterprise ($690/mo)")], null, null, $plan), "Instant GPU burst capacity with zero cold-start SLA")
haSwitch = Switch("Multi-Region High Availability (+$80/mo)", $ha, "Active-active failover across us-west-2 and eu-central-1")
formActions = Buttons([submitBtn, resetBtn], "row")
submitBtn = Button("Provision Quota", Action([@Set($submitted, true), @ToAssistant("Provision " + $plan + " quota for " + $org, {org: $org, email: $email, plan: $plan, ha: $ha, monthlyUsd: monthlyTotal})]), "primary")
resetBtn = Button("Reset Defaults", @Reset($org, $email, $plan, $ha, $submitted), "secondary")
summaryCard = Card([CardHeader("Live Monthly Estimate", "Computed directly from $plan + $ha"), Row([Stat("Selected Plan", @Upper($plan), "Billed monthly", "neutral"), Stat("HA Failover", $ha ? "Enabled" : "Single-Region", $ha ? "+$80/mo" : "$0/mo", $ha ? "up" : "neutral"), Stat("Estimated Total", @Format(monthlyTotal, "currency") + "/mo", "No hidden egress fees", "up")], "m"), $submitted ? Callout("success", "Provisioning Request Queued", "Sent @ToAssistant event for " + $org + " (" + $plan + " · $" + monthlyTotal + "/mo).") : null], "subtle", "col", "m")
"#;

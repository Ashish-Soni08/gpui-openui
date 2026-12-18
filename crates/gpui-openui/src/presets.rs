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
        subtitle: "Reactive timeframe switching, @Sum/@Avg KPIs, BarChart, Donut PieChart & Table",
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
    DemoPreset {
        id: "extras",
        title: "Native Extras",
        subtitle: "GPU-native #[derive(OpenUIComponent)] Heatmap, vector Gauge, DiffBlock & Timeline",
        source: PRESET_EXTRAS,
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

pub const PRESET_EXTRAS: &str = r#"root = Stack([heroCard, gaugeRow, heatmapCard, bottomRow], "col", "m")
$palette = "thermal"
$peakLoad = false
$approved = false

heroCard = Card([CardHeader("GPU-Native Derived Extras · Edge Fleet Telemetry", "All 4 widgets below are #[derive(OpenUIComponent)] + #[derive(OpenUIChoice)] rendered natively on the GPU", Badge($approved ? "Release Approved" : "Live Telemetry", $approved ? "success" : "accent")), Row([Buttons([Button("Thermal", @Set($palette, "thermal"), $palette == "thermal" ? "primary" : "secondary", null, "sm"), Button("Accent", @Set($palette, "accent"), $palette == "accent" ? "primary" : "secondary", null, "sm"), Button("Emerald", @Set($palette, "emerald"), $palette == "emerald" ? "primary" : "secondary", null, "sm"), Button("Approve Rollout", Action([@Set($approved, true), @ToAssistant("Approved edge rollout with palette=" + $palette + ", peakLoad=" + $peakLoad)]), "primary", null, "sm")], "row"), Switch("Simulate Peak Load", $peakLoad, "Drives vector Gauges & Heatmap live")], "m", "center", "between", true)], "card", "col", "s")

gaugeRow = Row([gGpu, gTtft, gCache], "m")
gGpu = Gauge("H100 Fleet Saturation", $peakLoad ? 91 : 64, 0, 100, "%", $peakLoad ? "Peak burst active" : "Nominal headroom", "auto")
gTtft = Gauge("P95 Time-to-First-Token", $peakLoad ? 78 : 34, 0, 120, "ms", "SLO budget 100ms", "auto")
gCache = Gauge("KV Prefix Cache Hit Rate", $peakLoad ? 82 : 94, 0, 100, "%", "Shared prompt radix", "success")

baseLat = [[18, 22, 31, 46, 38, 24], [21, 25, 36, 52, 41, 27], [16, 19, 28, 39, 33, 21], [29, 34, 48, 68, 57, 36]]
peakLat = [[36, 44, 62, 89, 76, 48], [41, 49, 71, 96, 82, 54], [32, 38, 55, 78, 66, 42], [54, 66, 88, 114, 98, 68]]
heatmapCard = Card([Heatmap("Regional P99 Inference Latency Matrix", ["us-west-2", "us-east-1", "eu-central-1", "ap-northeast"], ["00:00", "04:00", "08:00", "12:00", "16:00", "20:00"], $peakLoad ? peakLat : baseLat, $palette, "ms")], "card", "col", "s")

bottomRow = Row([diffCard, timelineCard], "m")
diffCard = Card([CardHeader("Live Config Patch Review", "Syntax-colored GPU DiffBlock"), DiffBlock("crates/gpui-openui/src/theme/shadcn.rs", "@@ -142,6 +142,9 @@ pub fn parse_shadcn_css(css: &str, dark: bool)\n-    let accent = parse_hex(raw)?;\n+    let accent = parse_css_color(raw)?;\n+    let radius = parse_radius_px(tokens.get(\"--radius\"));\n     Ok(Theme::from_tokens(accent, radius))", "rust")], "card", "col", "s")

timelineCard = Card([CardHeader("Release Pipeline Rail", "Vertical status Timeline with connecting rail"), Timeline([{title: "Parse & Conformance Gate", time: "14:02 UTC", description: "71/71 official OpenUI 1.0 fixtures + 10 security tests green", status: "done", badge: "PASS"}, {title: "Lavapipe GPU Render Sweep", time: "14:05 UTC", description: "82/82 standard components + 4 derived extras verified", status: "done", badge: "82/82"}, {title: "Canary Edge Promotion", time: "14:08 UTC", description: $approved ? "Promoted to 100% traffic via AgentHandle approval" : "Awaiting operator or AgentHandle rollout approval", status: $approved ? "done" : "active", badge: $approved ? "LIVE" : "HOLD"}, {title: "Post-Deploy Telemetry Check", time: "14:15 UTC", description: "Verify P95 TTFT < 50ms across all 4 GPU regions", status: "pending"}], "compact")], "card", "col", "s")
"#;

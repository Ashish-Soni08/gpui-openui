use std::sync::atomic::{AtomicU64, Ordering};

use gpui::{
    AnyElement, Div, ElementId, FontWeight, Rgba, SharedString, Window, div, prelude::*, px,
};

use crate::registry::{ComponentRegistry, ComponentSchema, PropSchema, RenderContext};
use crate::value::{ActionPlan, ActionStep, ElementNode, Value, format_number};

static INTERACTION_ID_SEQ: AtomicU64 = AtomicU64::new(1);

fn next_id(prefix: &str) -> ElementId {
    let n = INTERACTION_ID_SEQ.fetch_add(1, Ordering::Relaxed);
    ElementId::Name(SharedString::from(format!("oui-{prefix}-{n}")))
}

/// Register all 28 built-in native GPUI components into `registry`.
pub fn register_builtin_components(reg: &mut ComponentRegistry) {
    // ── Layout ──────────────────────────────────────────────────────────────
    reg.register_component(
        ComponentSchema::new(
            "Stack",
            "Layout",
            "Flex container stacking children vertically or horizontally",
        )
        .prop(PropSchema::required("children", "Element[]"))
        .prop(
            PropSchema::optional("direction", "\"col\" | \"row\"")
                .with_default(Value::String("col".into())),
        )
        .prop(
            PropSchema::optional("gap", "\"xs\" | \"s\" | \"m\" | \"l\" | \"xl\" | number")
                .with_default(Value::String("m".into())),
        )
        .prop(PropSchema::optional(
            "align",
            "\"start\" | \"center\" | \"end\" | \"stretch\"",
        ))
        .prop(PropSchema::optional(
            "justify",
            "\"start\" | \"center\" | \"end\" | \"between\"",
        ))
        .prop(PropSchema::optional("wrap", "boolean")),
        render_stack,
    );

    reg.register_component(
        ComponentSchema::new("Row", "Layout", "Horizontal flex row container")
            .prop(PropSchema::required("children", "Element[]"))
            .prop(
                PropSchema::optional("gap", "\"xs\" | \"s\" | \"m\" | \"l\" | number")
                    .with_default(Value::String("m".into())),
            )
            .prop(PropSchema::optional(
                "align",
                "\"start\" | \"center\" | \"end\" | \"stretch\"",
            ))
            .prop(PropSchema::optional(
                "justify",
                "\"start\" | \"center\" | \"end\" | \"between\"",
            ))
            .prop(PropSchema::optional("wrap", "boolean")),
        render_row,
    );

    // `Col` serves both as a Table column `Col(label, data, type?)` and as a vertical layout column `Col([children], gap?)`.
    reg.register_component(
        ComponentSchema::new(
            "Col",
            "Layout",
            "Vertical column container or Table column definition `Col(label, data, type?)`",
        )
        .prop(PropSchema::required("first", "Element[] | string"))
        .prop(PropSchema::optional("second", "string | any[]"))
        .prop(PropSchema::optional("third", "string")),
        render_col,
    );

    reg.register_component(
        ComponentSchema::new(
            "Card",
            "Layout",
            "Elevated surface card with subtle border and padding",
        )
        .prop(PropSchema::required("children", "Element[]"))
        .prop(
            PropSchema::optional(
                "variant",
                "\"default\" | \"subtle\" | \"outlined\" | \"elevated\"",
            )
            .with_default(Value::String("default".into())),
        )
        .prop(
            PropSchema::optional("direction", "\"col\" | \"row\"")
                .with_default(Value::String("col".into())),
        )
        .prop(
            PropSchema::optional("gap", "\"xs\" | \"s\" | \"m\" | \"l\" | number")
                .with_default(Value::String("m".into())),
        ),
        render_card,
    );

    reg.register_component(
        ComponentSchema::new(
            "CardHeader",
            "Layout",
            "Header row for a card with title, optional subtitle, and trailing badge",
        )
        .prop(PropSchema::required("title", "string"))
        .prop(PropSchema::optional("subtitle", "string"))
        .prop(PropSchema::optional("badge", "string | Element")),
        render_card_header,
    );

    reg.register_component(
        ComponentSchema::new(
            "Divider",
            "Layout",
            "Subtle horizontal separator line with optional centered label",
        )
        .prop(PropSchema::optional("label", "string")),
        render_divider,
    );

    reg.register_component(
        ComponentSchema::new(
            "Tabs",
            "Layout",
            "Tabbed container switching between TabItem panels",
        )
        .prop(PropSchema::required("items", "TabItem[]"))
        .prop(PropSchema::optional("active", "string").reactive()),
        render_tabs,
    );

    reg.register_component(
        ComponentSchema::new("TabItem", "Layout", "Single tab entry inside Tabs")
            .prop(PropSchema::required("value", "string"))
            .prop(PropSchema::required("trigger", "string"))
            .prop(PropSchema::required("content", "Element | Element[]")),
        render_tab_item_standalone,
    );

    // ── Typography & Data ───────────────────────────────────────────────────
    reg.register_component(
        ComponentSchema::new(
            "Title",
            "Typography",
            "Heading text element (`h1`, `h2`, `h3`)",
        )
        .prop(PropSchema::required("text", "string"))
        .prop(
            PropSchema::optional("level", "\"h1\" | \"h2\" | \"h3\" | number")
                .with_default(Value::String("h2".into())),
        )
        .prop(PropSchema::optional("subtitle", "string")),
        render_title,
    );

    reg.register_component(
        ComponentSchema::new("Text", "Typography", "Body or muted text paragraph")
            .prop(PropSchema::required("text", "string"))
            .prop(
                PropSchema::optional(
                    "variant",
                    "\"body\" | \"muted\" | \"small\" | \"mono\" | \"large-heavy\" | \"heavy\"",
                )
                .with_default(Value::String("body".into())),
            ),
        render_text,
    );

    reg.register_component(
        ComponentSchema::new(
            "TextContent",
            "Typography",
            "OpenUI standard text component with size token",
        )
        .prop(PropSchema::required("text", "string"))
        .prop(
            PropSchema::optional(
                "size",
                "\"small\" | \"default\" | \"large\" | \"large-heavy\" | \"heavy\" | \"muted\"",
            )
            .with_default(Value::String("default".into())),
        ),
        render_text,
    );

    reg.register_component(
        ComponentSchema::new("Badge", "Data", "Compact semantic pill label")
            .prop(PropSchema::required("label", "string"))
            .prop(
                PropSchema::optional(
                    "variant",
                    "\"neutral\" | \"info\" | \"success\" | \"warning\" | \"danger\" | \"accent\"",
                )
                .with_default(Value::String("neutral".into())),
            ),
        render_badge,
    );

    reg.register_component(
        ComponentSchema::new("Tag", "Data", "Compact tag chip (alias for Badge)")
            .prop(PropSchema::required("label", "string"))
            .prop(
                PropSchema::optional(
                    "variant",
                    "\"neutral\" | \"info\" | \"success\" | \"warning\" | \"danger\" | \"accent\"",
                )
                .with_default(Value::String("neutral".into())),
            )
            .prop(PropSchema::optional("size", "\"sm\" | \"md\"")),
        render_badge,
    );

    reg.register_component(
        ComponentSchema::new(
            "Stat",
            "Data",
            "KPI metric tile with label, value, optional delta, and trend",
        )
        .prop(PropSchema::required("label", "string"))
        .prop(PropSchema::required("value", "string | number"))
        .prop(PropSchema::optional("delta", "string"))
        .prop(PropSchema::optional(
            "trend",
            "\"up\" | \"down\" | \"neutral\"",
        )),
        render_stat,
    );

    reg.register_component(
        ComponentSchema::new("Metric", "Data", "KPI metric tile (alias for Stat)")
            .prop(PropSchema::required("label", "string"))
            .prop(PropSchema::required("value", "string | number"))
            .prop(PropSchema::optional("delta", "string"))
            .prop(PropSchema::optional(
                "trend",
                "\"up\" | \"down\" | \"neutral\"",
            )),
        render_stat,
    );

    reg.register_component(
        ComponentSchema::new(
            "List",
            "Data",
            "Structured vertical list of ListItem entries or elements",
        )
        .prop(PropSchema::required(
            "items",
            "ListItem[] | Element[] | string[]",
        ))
        .prop(PropSchema::optional("divided", "boolean").with_default(Value::Bool(true))),
        render_list,
    );

    reg.register_component(
        ComponentSchema::new(
            "ListItem",
            "Data",
            "Row inside a List with title, optional subtitle, trailing metadata, and status",
        )
        .prop(PropSchema::required("title", "string"))
        .prop(PropSchema::optional("subtitle", "string"))
        .prop(PropSchema::optional("trailing", "string | Element"))
        .prop(PropSchema::optional(
            "variant",
            "\"neutral\" | \"success\" | \"warning\" | \"danger\" | \"info\"",
        )),
        render_list_item,
    );

    reg.register_component(
        ComponentSchema::new(
            "Table",
            "Data",
            "Data table accepting `Col(label, data, type?)[]` or `(headers, rows)`",
        )
        .prop(PropSchema::required("columns", "Col[] | string[]"))
        .prop(PropSchema::optional("rows", "any[][]")),
        render_table,
    );

    reg.register_component(
        ComponentSchema::new(
            "CodeBlock",
            "Data",
            "Monospace code snippet block with language header",
        )
        .prop(PropSchema::required("code", "string"))
        .prop(PropSchema::optional("language", "string").with_default(Value::String("text".into())))
        .prop(PropSchema::optional("title", "string")),
        render_code_block,
    );

    reg.register_component(
        ComponentSchema::new("Callout", "Feedback", "Semantic status callout banner")
            .prop(PropSchema::required(
                "variant",
                "\"info\" | \"success\" | \"warning\" | \"danger\"",
            ))
            .prop(PropSchema::required("title", "string"))
            .prop(PropSchema::optional("description", "string")),
        render_callout,
    );

    reg.register_component(
        ComponentSchema::new(
            "Alert",
            "Feedback",
            "Semantic alert banner (alias for Callout)",
        )
        .prop(PropSchema::required(
            "variant",
            "\"info\" | \"success\" | \"warning\" | \"danger\"",
        ))
        .prop(PropSchema::required("title", "string"))
        .prop(PropSchema::optional("description", "string")),
        render_callout,
    );

    // ── Data Visualization ──────────────────────────────────────────────────
    reg.register_component(
        ComponentSchema::new(
            "BarChart",
            "Charts",
            "Native GPU-rendered vertical or grouped bar chart with tabular labels and legend",
        )
        .prop(PropSchema::required("labels", "string[]"))
        .prop(PropSchema::required("series", "Series[] | number[]"))
        .prop(
            PropSchema::optional("variant", "\"grouped\" | \"stacked\" | \"horizontal\"")
                .with_default(Value::String("grouped".into())),
        )
        .prop(PropSchema::optional("xLabel", "string"))
        .prop(PropSchema::optional("yLabel", "string"))
        .prop(PropSchema::optional("height", "number").with_default(Value::Number(180.0))),
        render_bar_chart,
    );

    reg.register_component(
        ComponentSchema::new("Series", "Charts", "Named numeric data series for BarChart")
            .prop(PropSchema::required("category", "string"))
            .prop(PropSchema::required("values", "number[]")),
        render_series_standalone,
    );

    reg.register_component(
        ComponentSchema::new(
            "ProgressBar",
            "Charts",
            "Determinate progress indicator with label and percentage",
        )
        .prop(PropSchema::required("value", "number"))
        .prop(PropSchema::optional("max", "number").with_default(Value::Number(100.0)))
        .prop(PropSchema::optional("label", "string"))
        .prop(
            PropSchema::optional(
                "variant",
                "\"accent\" | \"success\" | \"warning\" | \"danger\"",
            )
            .with_default(Value::String("accent".into())),
        ),
        render_progress_bar,
    );

    reg.register_component(
        ComponentSchema::new(
            "Sparkline",
            "Charts",
            "Compact inline trend bar visualization",
        )
        .prop(PropSchema::required("values", "number[]"))
        .prop(PropSchema::optional("label", "string"))
        .prop(PropSchema::optional(
            "variant",
            "\"accent\" | \"success\" | \"warning\" | \"danger\"",
        )),
        render_sparkline,
    );

    // ── Interactive Controls ────────────────────────────────────────────────
    reg.register_component(
        ComponentSchema::new(
            "Button",
            "Interactive",
            "Clickable button triggering an `@Action` or `Action([...])`",
        )
        .prop(PropSchema::required("label", "string"))
        .prop(PropSchema::optional("action", "Action"))
        .prop(
            PropSchema::optional(
                "variant",
                "\"primary\" | \"secondary\" | \"ghost\" | \"danger\"",
            )
            .with_default(Value::String("secondary".into())),
        )
        .prop(PropSchema::optional("type", "\"button\" | \"submit\""))
        .prop(PropSchema::optional("size", "\"sm\" | \"md\" | \"lg\"")),
        render_button,
    );

    reg.register_component(
        ComponentSchema::new(
            "Buttons",
            "Interactive",
            "Group of buttons laid out in a row or column",
        )
        .prop(PropSchema::required("buttons", "Button[]"))
        .prop(
            PropSchema::optional("direction", "\"row\" | \"col\"")
                .with_default(Value::String("row".into())),
        ),
        render_buttons,
    );

    reg.register_component(
        ComponentSchema::new(
            "Checkbox",
            "Interactive",
            "Reactive boolean checkbox bound to a `$variable`",
        )
        .prop(PropSchema::required("label", "string"))
        .prop(PropSchema::optional("checked", "boolean").reactive())
        .prop(PropSchema::optional("description", "string")),
        render_checkbox,
    );

    reg.register_component(
        ComponentSchema::new(
            "Switch",
            "Interactive",
            "Reactive boolean toggle switch bound to a `$variable`",
        )
        .prop(PropSchema::required("label", "string"))
        .prop(PropSchema::optional("checked", "boolean").reactive())
        .prop(PropSchema::optional("description", "string")),
        render_switch,
    );

    reg.register_component(
        ComponentSchema::new(
            "Input",
            "Interactive",
            "Text input field bound to a `$variable` or form field",
        )
        .prop(PropSchema::required("name", "string"))
        .prop(PropSchema::optional("placeholder", "string"))
        .prop(PropSchema::optional(
            "type",
            "\"text\" | \"email\" | \"number\" | \"password\"",
        ))
        .prop(PropSchema::optional("rules", "object"))
        .prop(PropSchema::optional("value", "string").reactive()),
        render_input,
    );

    reg.register_component(
        ComponentSchema::new(
            "Select",
            "Interactive",
            "Interactive option selector bound to a `$variable`",
        )
        .prop(PropSchema::required("name", "string"))
        .prop(PropSchema::required("items", "SelectItem[] | string[]"))
        .prop(PropSchema::optional("placeholder", "string"))
        .prop(PropSchema::optional("rules", "object"))
        .prop(PropSchema::optional("value", "string").reactive()),
        render_select,
    );

    reg.register_component(
        ComponentSchema::new("SelectItem", "Interactive", "Option inside Select")
            .prop(PropSchema::required("value", "string"))
            .prop(PropSchema::required("label", "string")),
        render_select_item_standalone,
    );

    reg.register_component(
        ComponentSchema::new(
            "Form",
            "Interactive",
            "Scoped form container grouping fields and submit actions",
        )
        .prop(PropSchema::required("name", "string"))
        .prop(PropSchema::required("buttons", "Element"))
        .prop(PropSchema::optional("fields", "Element[]")),
        render_form,
    );

    reg.register_component(
        ComponentSchema::new(
            "FormControl",
            "Interactive",
            "Labeled form field wrapper with optional hint",
        )
        .prop(PropSchema::required("label", "string"))
        .prop(PropSchema::required("input", "Element"))
        .prop(PropSchema::optional("hint", "string")),
        render_form_control,
    );
}

// ── Helpers ─────────────────────────────────────────────────────────────────

fn gap_px(val: Option<&Value>, default_px: f32) -> f32 {
    match val {
        Some(Value::Number(n)) => *n as f32,
        Some(Value::String(s)) => match s.as_str() {
            "none" | "0" => 0.0,
            "xs" => 4.0,
            "s" | "sm" => 8.0,
            "m" | "md" => 12.0,
            "l" | "lg" => 18.0,
            "xl" => 24.0,
            _ => default_px,
        },
        _ => default_px,
    }
}

fn apply_align(mut d: Div, align: Option<&str>) -> Div {
    match align {
        Some("start") => d = d.items_start(),
        Some("center") => d = d.items_center(),
        Some("end") => d = d.items_end(),
        _ => {}
    }
    d
}

fn apply_justify(mut d: Div, justify: Option<&str>) -> Div {
    match justify {
        Some("start") => d = d.justify_start(),
        Some("center") => d = d.justify_center(),
        Some("end") => d = d.justify_end(),
        Some("between") => d = d.justify_between(),
        _ => {}
    }
    d
}

fn append_value_children(
    mut container: Div,
    value: Option<&Value>,
    window: &mut Window,
    ctx: &RenderContext<'_>,
    flex_children: bool,
) -> Div {
    let Some(val) = value else {
        return container;
    };
    match val {
        Value::Array(items) => {
            for item in items {
                container = append_single_child(container, item, window, ctx, flex_children);
            }
        }
        other => {
            container = append_single_child(container, other, window, ctx, flex_children);
        }
    }
    container
}

fn append_single_child(
    container: Div,
    item: &Value,
    window: &mut Window,
    ctx: &RenderContext<'_>,
    flex_children: bool,
) -> Div {
    match item {
        Value::Null => container,
        Value::Element(el) => {
            let rendered = ctx.render_child(el, window);
            if flex_children && matches!(el.component.as_str(), "Stat" | "Metric" | "Card" | "Col")
            {
                container.child(div().flex_1().min_w_0().child(rendered))
            } else {
                container.child(rendered)
            }
        }
        Value::Array(nested) => {
            let mut c = container;
            for n in nested {
                c = append_single_child(c, n, window, ctx, flex_children);
            }
            c
        }
        other => container.child(
            div()
                .text_size(px(13.5))
                .text_color(ctx.theme.text_primary)
                .child(other.to_display_string()),
        ),
    }
}

fn semantic_colors(variant: &str, ctx: &RenderContext<'_>) -> (Rgba, Rgba) {
    let t = ctx.theme;
    match variant {
        "success" | "ok" | "healthy" | "up" => (t.success, t.success_soft),
        "warning" | "warn" | "degraded" => (t.warning, t.warning_soft),
        "danger" | "error" | "critical" | "down" => (t.danger, t.danger_soft),
        "info" => (t.info, t.info_soft),
        "accent" | "primary" => (t.accent, t.accent_soft),
        _ => (t.text_secondary, t.bg_subtle),
    }
}

// ── Layout Renderers ────────────────────────────────────────────────────────

fn render_stack(node: &ElementNode, window: &mut Window, ctx: &RenderContext<'_>) -> AnyElement {
    let direction = node.prop_str("direction").unwrap_or_else(|| "col".into());
    let is_row = direction == "row";
    let gap = gap_px(node.prop("gap"), 12.0);
    let wrap = node.prop_bool("wrap").unwrap_or(false);

    let mut d = div().flex().w_full().min_w_0().gap(px(gap));
    d = if is_row { d.flex_row() } else { d.flex_col() };
    if wrap {
        d = d.flex_wrap();
    }
    d = apply_align(d, node.prop_str("align").as_deref());
    d = apply_justify(d, node.prop_str("justify").as_deref());
    d = append_value_children(d, node.prop("children"), window, ctx, is_row && !wrap);
    d.into_any_element()
}

fn render_row(node: &ElementNode, window: &mut Window, ctx: &RenderContext<'_>) -> AnyElement {
    let gap = gap_px(node.prop("gap"), 12.0);
    let wrap = node.prop_bool("wrap").unwrap_or(false);
    let mut d = div().flex().flex_row().w_full().min_w_0().gap(px(gap));
    if wrap {
        d = d.flex_wrap();
    }
    d = apply_align(d, node.prop_str("align").as_deref());
    d = apply_justify(d, node.prop_str("justify").as_deref());
    d = append_value_children(d, node.prop("children"), window, ctx, !wrap);
    d.into_any_element()
}

fn render_col(node: &ElementNode, window: &mut Window, ctx: &RenderContext<'_>) -> AnyElement {
    let gap = gap_px(node.prop("second"), 10.0);
    let mut d = div().flex().flex_col().w_full().min_w_0().gap(px(gap));
    d = append_value_children(d, node.prop("first"), window, ctx, false);
    d.into_any_element()
}

fn render_card(node: &ElementNode, window: &mut Window, ctx: &RenderContext<'_>) -> AnyElement {
    let t = ctx.theme;
    let variant = node.prop_str("variant").unwrap_or_else(|| "default".into());
    let direction = node.prop_str("direction").unwrap_or_else(|| "col".into());
    let is_row = direction == "row";
    let gap = gap_px(node.prop("gap"), 12.0);

    let bg = match variant.as_str() {
        "subtle" => t.bg_subtle,
        "elevated" => t.bg_elevated,
        _ => t.bg_surface,
    };

    let mut d = div()
        .flex()
        .w_full()
        .min_w_0()
        .p(px(14.0))
        .gap(px(gap))
        .bg(bg)
        .border_1()
        .border_color(t.border)
        .rounded(px(10.0));

    d = if is_row { d.flex_row() } else { d.flex_col() };
    d = append_value_children(d, node.prop("children"), window, ctx, is_row);
    d.into_any_element()
}

fn render_card_header(
    node: &ElementNode,
    window: &mut Window,
    ctx: &RenderContext<'_>,
) -> AnyElement {
    let t = ctx.theme;
    let title = node.prop_str("title").unwrap_or_default();
    let subtitle = node.prop_str("subtitle");

    let mut left = div()
        .flex()
        .flex_col()
        .gap(px(2.0))
        .min_w_0()
        .flex_1()
        .child(
            div()
                .text_size(px(15.0))
                .font_weight(FontWeight::SEMIBOLD)
                .text_color(t.text_primary)
                .child(title),
        );
    if let Some(sub) = subtitle
        && !sub.is_empty()
    {
        left = left.child(
            div()
                .text_size(px(12.5))
                .text_color(t.text_secondary)
                .child(sub),
        );
    }

    let mut row = div()
        .flex()
        .flex_row()
        .w_full()
        .items_center()
        .justify_between()
        .gap(px(12.0))
        .child(left);

    if let Some(badge) = node.prop("badge") {
        match badge {
            Value::Element(el) => {
                row = row.child(ctx.render_child(el, window));
            }
            Value::String(s) if !s.is_empty() => {
                row = row.child(render_pill(s, "neutral", ctx));
            }
            _ => {}
        }
    }

    row.into_any_element()
}

fn render_divider(node: &ElementNode, _window: &mut Window, ctx: &RenderContext<'_>) -> AnyElement {
    let t = ctx.theme;
    if let Some(label) = node.prop_str("label")
        && !label.is_empty()
    {
        return div()
            .flex()
            .flex_row()
            .w_full()
            .items_center()
            .gap(px(10.0))
            .my(px(4.0))
            .child(div().flex_1().h(px(1.0)).bg(t.border))
            .child(
                div()
                    .text_size(px(11.5))
                    .font_weight(FontWeight::MEDIUM)
                    .text_color(t.text_muted)
                    .child(label),
            )
            .child(div().flex_1().h(px(1.0)).bg(t.border))
            .into_any_element();
    }

    div()
        .w_full()
        .h(px(1.0))
        .my(px(4.0))
        .bg(t.border)
        .into_any_element()
}

fn render_tabs(node: &ElementNode, window: &mut Window, ctx: &RenderContext<'_>) -> AnyElement {
    let t = ctx.theme;
    let Some(items) = node.prop_array("items") else {
        return div().into_any_element();
    };

    let tab_nodes: Vec<&ElementNode> = items
        .iter()
        .filter_map(|v| match v {
            Value::Element(el) => Some(el),
            _ => None,
        })
        .collect();

    if tab_nodes.is_empty() {
        return div().into_any_element();
    }

    // Determine state binding or automatic internal state key for active tab.
    let binding_key = node
        .prop_binding("active")
        .map(str::to_string)
        .unwrap_or_else(|| format!("__tabs_{}", node.id.as_deref().unwrap_or("default")));

    let default_val = tab_nodes[0].prop_str("value").unwrap_or_else(|| "0".into());

    let active_val = ctx
        .state_value(&binding_key)
        .and_then(Value::as_opt_string)
        .or_else(|| node.prop_str("active"))
        .filter(|s| !s.is_empty())
        .unwrap_or(default_val);

    let mut header = div()
        .flex()
        .flex_row()
        .w_full()
        .gap(px(4.0))
        .p(px(4.0))
        .bg(t.bg_subtle)
        .rounded(px(8.0))
        .border_1()
        .border_color(t.border);

    let mut active_panel: Option<&ElementNode> = None;

    for tab in &tab_nodes {
        let val = tab.prop_str("value").unwrap_or_default();
        let trigger = tab.prop_str("trigger").unwrap_or_else(|| val.clone());
        let is_active = val == active_val;
        if is_active {
            active_panel = Some(tab);
        }

        let on_state = ctx.callbacks.on_state_change.clone();
        let state_key = binding_key.clone();
        let next_val = val.clone();

        let btn = div()
            .id(next_id("tab"))
            .cursor_pointer()
            .px(px(12.0))
            .py(px(6.0))
            .rounded(px(6.0))
            .text_size(px(12.5))
            .font_weight(FontWeight::MEDIUM)
            .when(is_active, |s| {
                s.bg(t.bg_surface)
                    .text_color(t.text_primary)
                    .border_1()
                    .border_color(t.border_strong)
            })
            .when(!is_active, |s| {
                s.text_color(t.text_secondary)
                    .hover(|h| h.bg(t.bg_hover).text_color(t.text_primary))
            })
            .on_click(move |_ev, _window, _cx| {
                (on_state)(state_key.clone(), Value::String(next_val.clone()));
            })
            .child(trigger);

        header = header.child(btn);
    }

    let selected = active_panel.unwrap_or(tab_nodes[0]);
    let mut body = div().flex().flex_col().w_full().min_w_0().gap(px(10.0));
    body = append_value_children(body, selected.prop("content"), window, ctx, false);

    div()
        .flex()
        .flex_col()
        .w_full()
        .min_w_0()
        .gap(px(12.0))
        .child(header)
        .child(body)
        .into_any_element()
}

fn render_tab_item_standalone(
    node: &ElementNode,
    window: &mut Window,
    ctx: &RenderContext<'_>,
) -> AnyElement {
    let mut d = div().flex().flex_col().w_full().gap(px(8.0));
    d = append_value_children(d, node.prop("content"), window, ctx, false);
    d.into_any_element()
}

// ── Typography & Data Renderers ─────────────────────────────────────────────

fn render_title(node: &ElementNode, _window: &mut Window, ctx: &RenderContext<'_>) -> AnyElement {
    let t = ctx.theme;
    let text = node.prop_str("text").unwrap_or_default();
    let level = node.prop_str("level").unwrap_or_else(|| "h2".into());
    let size = match level.as_str() {
        "h1" | "1" => 22.0,
        "h3" | "3" => 15.0,
        _ => 18.0,
    };

    let mut d = div().flex().flex_col().gap(px(3.0)).child(
        div()
            .text_size(px(size))
            .font_weight(FontWeight::SEMIBOLD)
            .text_color(t.text_primary)
            .child(text),
    );

    if let Some(sub) = node.prop_str("subtitle")
        && !sub.is_empty()
    {
        d = d.child(
            div()
                .text_size(px(13.0))
                .text_color(t.text_secondary)
                .child(sub),
        );
    }

    d.into_any_element()
}

fn render_text(node: &ElementNode, _window: &mut Window, ctx: &RenderContext<'_>) -> AnyElement {
    let t = ctx.theme;
    let text = node.prop_str("text").unwrap_or_default();
    let variant = node
        .prop_str("size")
        .or_else(|| node.prop_str("variant"))
        .unwrap_or_else(|| "default".into());

    let (size, weight, color) = match variant.as_str() {
        "large-heavy" => (18.0, FontWeight::SEMIBOLD, t.text_primary),
        "large" => (16.0, FontWeight::MEDIUM, t.text_primary),
        "heavy" => (14.0, FontWeight::SEMIBOLD, t.text_primary),
        "small" => (12.0, FontWeight::NORMAL, t.text_secondary),
        "muted" => (13.0, FontWeight::NORMAL, t.text_muted),
        "mono" => (12.5, FontWeight::NORMAL, t.text_primary),
        _ => (13.5, FontWeight::NORMAL, t.text_primary),
    };

    let mut d = div()
        .text_size(px(size))
        .font_weight(weight)
        .text_color(color)
        .line_height(px(size * 1.45));

    if variant == "mono" {
        d = d.font_family("JetBrains Mono");
    }

    d.child(text).into_any_element()
}

fn render_pill(label: &str, variant: &str, ctx: &RenderContext<'_>) -> Div {
    let (fg, bg) = semantic_colors(variant, ctx);
    div()
        .px(px(8.0))
        .py(px(3.0))
        .rounded(px(999.0))
        .bg(bg)
        .text_size(px(11.5))
        .font_weight(FontWeight::MEDIUM)
        .text_color(fg)
        .child(label.to_string())
}

fn render_badge(node: &ElementNode, _window: &mut Window, ctx: &RenderContext<'_>) -> AnyElement {
    let label = node.prop_str("label").unwrap_or_default();
    let variant = node.prop_str("variant").unwrap_or_else(|| "neutral".into());
    render_pill(&label, &variant, ctx).into_any_element()
}

fn render_stat(node: &ElementNode, _window: &mut Window, ctx: &RenderContext<'_>) -> AnyElement {
    let t = ctx.theme;
    let label = node.prop_str("label").unwrap_or_default();
    let value = node.prop_str("value").unwrap_or_else(|| "—".into());
    let delta = node.prop_str("delta");
    let trend = node.prop_str("trend").unwrap_or_else(|| {
        if delta.as_deref().is_some_and(|d| d.starts_with('+')) {
            "up".into()
        } else if delta.as_deref().is_some_and(|d| d.starts_with('-')) {
            "down".into()
        } else {
            "neutral".into()
        }
    });

    let mut d = div()
        .flex()
        .flex_col()
        .w_full()
        .min_w_0()
        .p(px(14.0))
        .gap(px(6.0))
        .bg(t.bg_surface)
        .border_1()
        .border_color(t.border)
        .rounded(px(10.0))
        .child(
            div()
                .text_size(px(12.0))
                .font_weight(FontWeight::MEDIUM)
                .text_color(t.text_secondary)
                .child(label),
        )
        .child(
            div()
                .text_size(px(22.0))
                .font_weight(FontWeight::SEMIBOLD)
                .text_color(t.text_primary)
                .child(value),
        );

    if let Some(delta_str) = delta
        && !delta_str.is_empty()
    {
        let pill_variant = match trend.as_str() {
            "up" => "success",
            "down" => "danger",
            _ => "neutral",
        };
        d = d.child(
            div()
                .flex()
                .flex_row()
                .child(render_pill(&delta_str, pill_variant, ctx)),
        );
    }

    d.into_any_element()
}

fn render_list(node: &ElementNode, window: &mut Window, ctx: &RenderContext<'_>) -> AnyElement {
    let t = ctx.theme;
    let divided = node.prop_bool("divided").unwrap_or(true);
    let Some(items) = node.prop_array("items") else {
        return div().into_any_element();
    };

    let mut list = div()
        .flex()
        .flex_col()
        .w_full()
        .min_w_0()
        .rounded(px(8.0))
        .border_1()
        .border_color(t.border)
        .bg(t.bg_surface)
        .overflow_hidden();

    let mut rendered_count = 0usize;
    for item in items {
        if item.is_null() {
            continue;
        }
        let mut row = div().w_full().min_w_0();
        if divided && rendered_count > 0 {
            row = row.border_t_1().border_color(t.border);
        }
        match item {
            Value::Element(el) => {
                row = row.child(ctx.render_child(el, window));
            }
            other => {
                row = row
                    .px(px(12.0))
                    .py(px(9.0))
                    .text_size(px(13.0))
                    .text_color(t.text_primary)
                    .child(other.to_display_string());
            }
        }
        list = list.child(row);
        rendered_count += 1;
    }

    if rendered_count == 0 {
        list = list.child(
            div()
                .px(px(14.0))
                .py(px(16.0))
                .text_size(px(12.5))
                .text_color(t.text_muted)
                .child("No matching items"),
        );
    }

    list.into_any_element()
}

fn render_list_item(
    node: &ElementNode,
    window: &mut Window,
    ctx: &RenderContext<'_>,
) -> AnyElement {
    let t = ctx.theme;
    let title = node.prop_str("title").unwrap_or_default();
    let subtitle = node.prop_str("subtitle");
    let variant = node.prop_str("variant");

    let mut left = div()
        .flex()
        .flex_col()
        .gap(px(2.0))
        .min_w_0()
        .flex_1()
        .child(
            div()
                .text_size(px(13.5))
                .font_weight(FontWeight::MEDIUM)
                .text_color(t.text_primary)
                .child(title),
        );

    if let Some(sub) = subtitle
        && !sub.is_empty()
    {
        left = left.child(
            div()
                .text_size(px(12.0))
                .text_color(t.text_secondary)
                .child(sub),
        );
    }

    let mut row = div()
        .flex()
        .flex_row()
        .w_full()
        .items_center()
        .justify_between()
        .gap(px(12.0))
        .px(px(14.0))
        .py(px(10.0))
        .hover(|s| s.bg(t.bg_subtle));

    if let Some(var) = &variant {
        let (dot_color, _) = semantic_colors(var, ctx);
        row = row.child(div().w(px(7.0)).h(px(7.0)).rounded(px(999.0)).bg(dot_color));
    }

    row = row.child(left);

    if let Some(trailing) = node.prop("trailing") {
        match trailing {
            Value::Element(el) => {
                row = row.child(ctx.render_child(el, window));
            }
            Value::String(s) if !s.is_empty() => {
                row = row.child(
                    div()
                        .text_size(px(12.0))
                        .font_weight(FontWeight::MEDIUM)
                        .text_color(t.text_secondary)
                        .child(s.clone()),
                );
            }
            Value::Number(n) => {
                row = row.child(
                    div()
                        .text_size(px(12.0))
                        .font_family("JetBrains Mono")
                        .text_color(t.text_secondary)
                        .child(format_number(*n)),
                );
            }
            _ => {}
        }
    }

    row.into_any_element()
}

fn render_table(node: &ElementNode, _window: &mut Window, ctx: &RenderContext<'_>) -> AnyElement {
    let t = ctx.theme;
    // Support both OpenUI standard `Table([Col("Header", [...]), ...])` and `Table(["H1", "H2"], [[...]])`.
    let mut headers: Vec<String> = Vec::new();
    let mut col_types: Vec<String> = Vec::new();
    let mut rows: Vec<Vec<String>> = Vec::new();

    if let Some(cols) = node.prop_array("columns") {
        let is_col_elements = cols
            .iter()
            .any(|c| matches!(c, Value::Element(el) if el.component == "Col"));

        if is_col_elements {
            let mut col_data: Vec<Vec<String>> = Vec::new();
            let mut max_rows = 0usize;
            for col in cols {
                if let Value::Element(el) = col {
                    let label = el.prop_str("first").unwrap_or_default();
                    let col_type = el.prop_str("third").unwrap_or_else(|| "string".into());
                    let data = match el.prop("second") {
                        Some(Value::Array(vals)) => {
                            vals.iter().map(Value::to_display_string).collect()
                        }
                        _ => Vec::new(),
                    };
                    max_rows = max_rows.max(data.len());
                    headers.push(label);
                    col_types.push(col_type);
                    col_data.push(data);
                }
            }
            for r in 0..max_rows {
                let row: Vec<String> = col_data
                    .iter()
                    .map(|c| c.get(r).cloned().unwrap_or_default())
                    .collect();
                rows.push(row);
            }
        } else {
            headers = cols.iter().map(Value::to_display_string).collect();
            col_types = vec!["string".into(); headers.len()];
            if let Some(raw_rows) = node.prop_array("rows") {
                for r in raw_rows {
                    if let Value::Array(cells) = r {
                        rows.push(cells.iter().map(Value::to_display_string).collect());
                    }
                }
            }
        }
    }

    if headers.is_empty() {
        return div().into_any_element();
    }

    let mut table = div()
        .flex()
        .flex_col()
        .w_full()
        .min_w_0()
        .rounded(px(8.0))
        .border_1()
        .border_color(t.border)
        .bg(t.bg_surface)
        .overflow_hidden();

    // Header row
    let mut header_row = div()
        .flex()
        .flex_row()
        .w_full()
        .bg(t.bg_subtle)
        .px(px(12.0))
        .py(px(9.0))
        .gap(px(10.0));

    for (idx, h) in headers.iter().enumerate() {
        let is_num = col_types
            .get(idx)
            .is_some_and(|ct| ct == "number" || ct == "currency");
        let mut cell = div()
            .flex_1()
            .min_w_0()
            .text_size(px(11.5))
            .font_weight(FontWeight::SEMIBOLD)
            .text_color(t.text_secondary);
        if is_num {
            cell = cell.flex().justify_end();
        }
        header_row = header_row.child(cell.child(h.clone()));
    }
    table = table.child(header_row);

    // Body rows
    for row in &rows {
        let mut body_row = div()
            .flex()
            .flex_row()
            .w_full()
            .border_t_1()
            .border_color(t.border)
            .px(px(12.0))
            .py(px(9.0))
            .gap(px(10.0))
            .hover(|s| s.bg(t.bg_subtle));

        for (idx, _h) in headers.iter().enumerate() {
            let cell_text = row.get(idx).cloned().unwrap_or_default();
            let col_type = col_types.get(idx).map(String::as_str).unwrap_or("string");
            let is_num = col_type == "number" || col_type == "currency";
            let is_badge = col_type == "badge" || col_type == "status";

            let mut cell = div().flex_1().min_w_0().flex().items_center();
            if is_num {
                cell = cell
                    .justify_end()
                    .font_family("JetBrains Mono")
                    .text_size(px(12.5))
                    .text_color(t.text_primary)
                    .child(cell_text);
            } else if is_badge {
                let lower = cell_text.to_lowercase();
                let variant = if lower.contains("healthy")
                    || lower.contains("ok")
                    || lower.contains("done")
                    || lower.contains("active")
                    || lower.contains("pass")
                {
                    "success"
                } else if lower.contains("warn")
                    || lower.contains("degraded")
                    || lower.contains("pending")
                    || lower.contains("p2")
                {
                    "warning"
                } else if lower.contains("fail")
                    || lower.contains("crit")
                    || lower.contains("p0")
                    || lower.contains("p1")
                    || lower.contains("error")
                {
                    "danger"
                } else {
                    "info"
                };
                cell = cell.child(render_pill(&cell_text, variant, ctx));
            } else {
                cell = cell
                    .text_size(px(13.0))
                    .text_color(if idx == 0 {
                        t.text_primary
                    } else {
                        t.text_secondary
                    })
                    .when(idx == 0, |s| s.font_weight(FontWeight::MEDIUM))
                    .child(cell_text);
            }
            body_row = body_row.child(cell);
        }
        table = table.child(body_row);
    }

    table.into_any_element()
}

fn render_code_block(
    node: &ElementNode,
    _window: &mut Window,
    ctx: &RenderContext<'_>,
) -> AnyElement {
    let t = ctx.theme;
    let code = node.prop_str("code").unwrap_or_default();
    let lang = node.prop_str("language").unwrap_or_else(|| "text".into());
    let title = node.prop_str("title");

    let header = div()
        .flex()
        .flex_row()
        .w_full()
        .items_center()
        .justify_between()
        .px(px(12.0))
        .py(px(7.0))
        .bg(t.bg_subtle)
        .border_b_1()
        .border_color(t.border)
        .child(
            div()
                .text_size(px(11.5))
                .font_weight(FontWeight::MEDIUM)
                .text_color(t.text_secondary)
                .child(title.unwrap_or_else(|| lang.clone())),
        )
        .child(
            div()
                .text_size(px(11.0))
                .font_family("JetBrains Mono")
                .text_color(t.text_muted)
                .child(lang),
        );

    let mut lines_box = div()
        .flex()
        .flex_col()
        .w_full()
        .p(px(12.0))
        .gap(px(3.0))
        .bg(t.bg_code)
        .font_family("JetBrains Mono")
        .text_size(px(12.0))
        .text_color(t.text_primary);

    for line in code.lines() {
        lines_box = lines_box.child(div().child(if line.is_empty() {
            " ".to_string()
        } else {
            line.to_string()
        }));
    }

    div()
        .flex()
        .flex_col()
        .w_full()
        .min_w_0()
        .rounded(px(8.0))
        .border_1()
        .border_color(t.border)
        .overflow_hidden()
        .child(header)
        .child(lines_box)
        .into_any_element()
}

fn render_callout(node: &ElementNode, _window: &mut Window, ctx: &RenderContext<'_>) -> AnyElement {
    let t = ctx.theme;
    let variant = node.prop_str("variant").unwrap_or_else(|| "info".into());
    let title = node.prop_str("title").unwrap_or_default();
    let desc = node.prop_str("description");
    let (accent, soft_bg) = semantic_colors(&variant, ctx);

    let mut body = div()
        .flex()
        .flex_col()
        .gap(px(3.0))
        .min_w_0()
        .flex_1()
        .child(
            div()
                .text_size(px(13.0))
                .font_weight(FontWeight::SEMIBOLD)
                .text_color(t.text_primary)
                .child(title),
        );

    if let Some(d) = desc
        && !d.is_empty()
    {
        body = body.child(
            div()
                .text_size(px(12.5))
                .text_color(t.text_secondary)
                .line_height(px(18.0))
                .child(d),
        );
    }

    div()
        .flex()
        .flex_row()
        .w_full()
        .min_w_0()
        .gap(px(10.0))
        .p(px(12.0))
        .rounded(px(8.0))
        .bg(soft_bg)
        .border_1()
        .border_color(accent)
        .child(div().w(px(3.0)).rounded(px(2.0)).bg(accent))
        .child(body)
        .into_any_element()
}

// ── Data Visualization Renderers ────────────────────────────────────────────

fn render_bar_chart(
    node: &ElementNode,
    _window: &mut Window,
    ctx: &RenderContext<'_>,
) -> AnyElement {
    let t = ctx.theme;
    let labels: Vec<String> = node
        .prop_array("labels")
        .map(|arr| arr.iter().map(Value::to_display_string).collect())
        .unwrap_or_default();

    let mut series_list: Vec<(String, Vec<f64>)> = Vec::new();
    if let Some(raw_series) = node.prop_array("series") {
        let has_series_nodes = raw_series
            .iter()
            .any(|v| matches!(v, Value::Element(el) if el.component == "Series"));

        if has_series_nodes {
            for item in raw_series {
                if let Value::Element(el) = item {
                    let name = el.prop_str("category").unwrap_or_else(|| "Series".into());
                    let vals = el
                        .prop_array("values")
                        .map(|a| a.iter().map(|v| v.as_f64().unwrap_or(0.0)).collect())
                        .unwrap_or_default();
                    series_list.push((name, vals));
                }
            }
        } else {
            // Flat numeric array shorthand: `BarChart(["Jan", "Feb"], [120, 150])`
            let vals: Vec<f64> = raw_series
                .iter()
                .map(|v| v.as_f64().unwrap_or(0.0))
                .collect();
            series_list.push(("Value".into(), vals));
        }
    }

    if labels.is_empty() || series_list.is_empty() {
        return div().into_any_element();
    }

    let chart_height = node
        .prop_f64("height")
        .map(|h| h.clamp(100.0, 320.0) as f32)
        .unwrap_or(170.0);

    let max_val = series_list
        .iter()
        .flat_map(|(_, vals)| vals.iter().copied())
        .fold(0.0_f64, f64::max)
        .max(1.0);

    let mut wrapper = div().flex().flex_col().w_full().min_w_0().gap(px(12.0));

    // Legend row when multiple series exist or yLabel is set
    let y_label = node.prop_str("yLabel");
    if series_list.len() > 1 || y_label.is_some() {
        let mut legend = div()
            .flex()
            .flex_row()
            .w_full()
            .items_center()
            .justify_between()
            .gap(px(12.0));

        let mut items = div().flex().flex_row().flex_wrap().gap(px(14.0));
        for (idx, (name, _)) in series_list.iter().enumerate() {
            items = items.child(
                div()
                    .flex()
                    .flex_row()
                    .items_center()
                    .gap(px(6.0))
                    .child(
                        div()
                            .w(px(9.0))
                            .h(px(9.0))
                            .rounded(px(2.0))
                            .bg(t.chart_color(idx)),
                    )
                    .child(
                        div()
                            .text_size(px(12.0))
                            .text_color(t.text_secondary)
                            .child(name.clone()),
                    ),
            );
        }
        legend = legend.child(items);
        if let Some(yl) = y_label {
            legend = legend.child(div().text_size(px(11.5)).text_color(t.text_muted).child(yl));
        }
        wrapper = wrapper.child(legend);
    }

    // Plot area with baseline and native GPU-rendered bars
    let mut plot = div()
        .flex()
        .flex_row()
        .w_full()
        .h(px(chart_height))
        .items_end()
        .gap(px(10.0))
        .pt(px(18.0))
        .px(px(6.0))
        .border_b_1()
        .border_color(t.border_strong);

    let bar_max_px = (chart_height - 34.0).max(40.0);

    for (cat_idx, _label) in labels.iter().enumerate() {
        let mut group = div()
            .flex()
            .flex_row()
            .flex_1()
            .min_w_0()
            .h_full()
            .items_end()
            .justify_center()
            .gap(px(4.0));

        for (s_idx, (_s_name, vals)) in series_list.iter().enumerate() {
            let v = vals.get(cat_idx).copied().unwrap_or(0.0).max(0.0);
            let ratio = (v / max_val) as f32;
            let bar_h = (ratio * bar_max_px).max(4.0);
            let color = t.chart_color(s_idx);

            let bar_col = div()
                .flex()
                .flex_col()
                .flex_1()
                .max_w(px(42.0))
                .items_center()
                .justify_end()
                .gap(px(4.0))
                .child(
                    div()
                        .text_size(px(10.5))
                        .font_family("JetBrains Mono")
                        .text_color(t.text_muted)
                        .child(format_number(v)),
                )
                .child(div().w_full().h(px(bar_h)).rounded_t(px(4.0)).bg(color));
            group = group.child(bar_col);
        }
        plot = plot.child(group);
    }

    wrapper = wrapper.child(plot);

    // X-axis category labels
    let mut x_axis = div().flex().flex_row().w_full().px(px(6.0)).gap(px(10.0));

    for label in &labels {
        x_axis = x_axis.child(
            div()
                .flex_1()
                .min_w_0()
                .flex()
                .justify_center()
                .text_size(px(11.5))
                .text_color(t.text_secondary)
                .child(label.clone()),
        );
    }
    wrapper = wrapper.child(x_axis);

    if let Some(xl) = node.prop_str("xLabel")
        && !xl.is_empty()
    {
        wrapper = wrapper.child(
            div()
                .w_full()
                .flex()
                .justify_center()
                .text_size(px(11.0))
                .text_color(t.text_muted)
                .child(xl),
        );
    }

    wrapper.into_any_element()
}

fn render_series_standalone(
    node: &ElementNode,
    _window: &mut Window,
    ctx: &RenderContext<'_>,
) -> AnyElement {
    let name = node.prop_str("category").unwrap_or_else(|| "Series".into());
    render_pill(&name, "accent", ctx).into_any_element()
}

fn render_progress_bar(
    node: &ElementNode,
    _window: &mut Window,
    ctx: &RenderContext<'_>,
) -> AnyElement {
    let t = ctx.theme;
    let value = node.prop_f64("value").unwrap_or(0.0);
    let max = node.prop_f64("max").unwrap_or(100.0).max(1e-6);
    let pct = ((value / max) * 100.0).clamp(0.0, 100.0);
    let label = node.prop_str("label");
    let variant = node.prop_str("variant").unwrap_or_else(|| "accent".into());
    let (fill_color, _) = semantic_colors(&variant, ctx);

    let mut d = div().flex().flex_col().w_full().gap(px(6.0));

    let mut header = div()
        .flex()
        .flex_row()
        .w_full()
        .items_center()
        .justify_between();
    header = header.child(
        div()
            .text_size(px(12.5))
            .font_weight(FontWeight::MEDIUM)
            .text_color(t.text_secondary)
            .child(label.unwrap_or_else(|| "Progress".into())),
    );
    header = header.child(
        div()
            .text_size(px(12.0))
            .font_family("JetBrains Mono")
            .font_weight(FontWeight::MEDIUM)
            .text_color(t.text_primary)
            .child(format!("{pct:.0}%")),
    );
    d = d.child(header);

    let track = div()
        .w_full()
        .h(px(8.0))
        .rounded(px(999.0))
        .bg(t.bg_subtle)
        .overflow_hidden()
        .child(
            div()
                .h_full()
                .w(gpui::relative((pct / 100.0) as f32))
                .rounded(px(999.0))
                .bg(fill_color),
        );

    d.child(track).into_any_element()
}

fn render_sparkline(
    node: &ElementNode,
    _window: &mut Window,
    ctx: &RenderContext<'_>,
) -> AnyElement {
    let t = ctx.theme;
    let vals: Vec<f64> = node
        .prop_array("values")
        .map(|a| a.iter().filter_map(Value::as_f64).collect())
        .unwrap_or_default();
    if vals.is_empty() {
        return div().into_any_element();
    }
    let variant = node.prop_str("variant").unwrap_or_else(|| "accent".into());
    let (bar_color, _) = semantic_colors(&variant, ctx);
    let max_val = vals.iter().copied().fold(0.0_f64, f64::max).max(1.0);

    let mut bars = div().flex().flex_row().items_end().h(px(28.0)).gap(px(3.0));
    for v in vals {
        let h = ((v.max(0.0) / max_val) as f32 * 26.0).max(3.0);
        bars = bars.child(div().w(px(6.0)).h(px(h)).rounded_t(px(2.0)).bg(bar_color));
    }

    let mut row = div().flex().flex_row().items_center().gap(px(10.0));
    if let Some(label) = node.prop_str("label") {
        row = row.child(
            div()
                .text_size(px(12.0))
                .text_color(t.text_secondary)
                .child(label),
        );
    }
    row.child(bars).into_any_element()
}

// ── Interactive Control Renderers ───────────────────────────────────────────

fn render_button(node: &ElementNode, _window: &mut Window, ctx: &RenderContext<'_>) -> AnyElement {
    let t = ctx.theme;
    let label = node.prop_str("label").unwrap_or_else(|| "Action".into());
    let variant = node
        .prop_str("variant")
        .unwrap_or_else(|| "secondary".into());
    let size = node.prop_str("size").unwrap_or_else(|| "md".into());

    let (px_x, px_y, text_sz) = match size.as_str() {
        "sm" => (10.0, 5.0, 12.0),
        "lg" => (16.0, 9.0, 14.0),
        _ => (13.0, 7.0, 13.0),
    };

    let (bg, hover_bg, fg, border) = match variant.as_str() {
        "primary" => (t.accent, t.accent_hover, t.text_on_accent, t.accent),
        "danger" => (t.danger, t.danger, t.text_on_accent, t.danger),
        "ghost" => (t.bg_surface, t.bg_hover, t.text_primary, t.border),
        _ => (t.bg_elevated, t.bg_hover, t.text_primary, t.border_strong),
    };

    // Per OpenUI Lang 1.0 spec: if no action prop is provided, clicking fires `@ToAssistant(label)`.
    let plan = node
        .prop_action("action")
        .cloned()
        .unwrap_or_else(|| ActionPlan {
            steps: vec![ActionStep::ToAssistant {
                message: label.clone(),
                context: None,
            }],
        });

    let on_action = ctx.callbacks.on_action.clone();
    let trigger_label = label.clone();
    let form_name = ctx.form_name.clone();

    div()
        .id(next_id("btn"))
        .cursor_pointer()
        .flex()
        .flex_row()
        .items_center()
        .justify_center()
        .px(px(px_x))
        .py(px(px_y))
        .rounded(px(7.0))
        .bg(bg)
        .border_1()
        .border_color(border)
        .text_size(px(text_sz))
        .font_weight(FontWeight::MEDIUM)
        .text_color(fg)
        .hover(move |s| s.bg(hover_bg))
        .on_click(move |_ev, _window, _cx| {
            (on_action)(trigger_label.clone(), form_name.clone(), plan.clone());
        })
        .child(label)
        .into_any_element()
}

fn render_buttons(node: &ElementNode, window: &mut Window, ctx: &RenderContext<'_>) -> AnyElement {
    let dir = node.prop_str("direction").unwrap_or_else(|| "row".into());
    let mut d = div().flex().gap(px(8.0)).flex_wrap();
    d = if dir == "col" {
        d.flex_col()
    } else {
        d.flex_row()
    };
    d = append_value_children(d, node.prop("buttons"), window, ctx, false);
    d.into_any_element()
}

fn render_checkbox(
    node: &ElementNode,
    _window: &mut Window,
    ctx: &RenderContext<'_>,
) -> AnyElement {
    let t = ctx.theme;
    let label = node.prop_str("label").unwrap_or_default();
    let desc = node.prop_str("description");
    let binding_key = node
        .prop_binding("checked")
        .map(str::to_string)
        .unwrap_or_else(|| format!("__chk_{}", node.id.as_deref().unwrap_or(&label)));

    let checked = ctx
        .state_value(&binding_key)
        .and_then(Value::as_bool)
        .or_else(|| node.prop_bool("checked"))
        .unwrap_or(false);

    let on_state = ctx.callbacks.on_state_change.clone();
    let next_val = !checked;

    let box_el = div()
        .w(px(17.0))
        .h(px(17.0))
        .rounded(px(4.0))
        .flex()
        .items_center()
        .justify_center()
        .border_1()
        .when(checked, |s| {
            s.bg(t.accent)
                .border_color(t.accent)
                .text_color(t.text_on_accent)
                .text_size(px(11.0))
                .font_weight(FontWeight::BOLD)
                .child("✓")
        })
        .when(!checked, |s| {
            s.bg(t.bg_surface).border_color(t.border_strong)
        });

    let mut text_col = div().flex().flex_col().gap(px(2.0)).child(
        div()
            .text_size(px(13.0))
            .font_weight(FontWeight::MEDIUM)
            .text_color(t.text_primary)
            .child(label),
    );
    if let Some(d) = desc
        && !d.is_empty()
    {
        text_col = text_col.child(div().text_size(px(11.5)).text_color(t.text_muted).child(d));
    }

    div()
        .id(next_id("chk"))
        .cursor_pointer()
        .flex()
        .flex_row()
        .items_start()
        .gap(px(10.0))
        .py(px(4.0))
        .on_click(move |_ev, _window, _cx| {
            (on_state)(binding_key.clone(), Value::Bool(next_val));
        })
        .child(div().pt(px(1.0)).child(box_el))
        .child(text_col)
        .into_any_element()
}

fn render_switch(node: &ElementNode, _window: &mut Window, ctx: &RenderContext<'_>) -> AnyElement {
    let t = ctx.theme;
    let label = node.prop_str("label").unwrap_or_default();
    let desc = node.prop_str("description");
    let binding_key = node
        .prop_binding("checked")
        .map(str::to_string)
        .unwrap_or_else(|| format!("__sw_{}", node.id.as_deref().unwrap_or(&label)));

    let checked = ctx
        .state_value(&binding_key)
        .and_then(Value::as_bool)
        .or_else(|| node.prop_bool("checked"))
        .unwrap_or(false);

    let on_state = ctx.callbacks.on_state_change.clone();
    let next_val = !checked;

    let knob = div()
        .w(px(14.0))
        .h(px(14.0))
        .rounded(px(999.0))
        .bg(t.text_on_accent);

    let track = div()
        .w(px(34.0))
        .h(px(20.0))
        .px(px(3.0))
        .rounded(px(999.0))
        .flex()
        .flex_row()
        .items_center()
        .when(checked, |s| s.bg(t.accent).justify_end())
        .when(!checked, |s| s.bg(t.border_strong).justify_start())
        .child(knob);

    let mut text_col = div()
        .flex()
        .flex_col()
        .gap(px(2.0))
        .flex_1()
        .min_w_0()
        .child(
            div()
                .text_size(px(13.0))
                .font_weight(FontWeight::MEDIUM)
                .text_color(t.text_primary)
                .child(label),
        );
    if let Some(d) = desc
        && !d.is_empty()
    {
        text_col = text_col.child(div().text_size(px(11.5)).text_color(t.text_muted).child(d));
    }

    div()
        .id(next_id("sw"))
        .cursor_pointer()
        .flex()
        .flex_row()
        .w_full()
        .items_center()
        .justify_between()
        .gap(px(12.0))
        .py(px(4.0))
        .on_click(move |_ev, _window, _cx| {
            (on_state)(binding_key.clone(), Value::Bool(next_val));
        })
        .child(text_col)
        .child(track)
        .into_any_element()
}

fn render_input(node: &ElementNode, _window: &mut Window, ctx: &RenderContext<'_>) -> AnyElement {
    let t = ctx.theme;
    let name = node.prop_str("name").unwrap_or_else(|| "field".into());
    let placeholder = node.prop_str("placeholder").unwrap_or_default();
    let input_type = node.prop_str("type").unwrap_or_else(|| "text".into());
    let binding_key = node
        .prop_binding("value")
        .map(str::to_string)
        .unwrap_or_else(|| name.clone());

    let current_val = ctx
        .state_value(&binding_key)
        .and_then(Value::as_opt_string)
        .or_else(|| node.prop_str("value"))
        .unwrap_or_default();

    let display = if current_val.is_empty() {
        placeholder.clone()
    } else if input_type == "password" {
        "•".repeat(current_val.chars().count())
    } else {
        current_val.clone()
    };

    // Clicking an empty input populates a clean example value; clicking a populated numeric input increments it.
    let on_state = ctx.callbacks.on_state_change.clone();
    let on_form = ctx.callbacks.on_form_field.clone();
    let form_name = ctx.form_name.clone();
    let next_sample = if input_type == "number" {
        let cur = current_val.trim().parse::<i64>().unwrap_or(10);
        (cur + 5).to_string()
    } else if current_val.is_empty() && !placeholder.is_empty() {
        placeholder.clone()
    } else {
        current_val.clone()
    };

    div()
        .id(next_id("input"))
        .cursor_pointer()
        .flex()
        .flex_row()
        .w_full()
        .items_center()
        .justify_between()
        .px(px(11.0))
        .py(px(8.0))
        .rounded(px(7.0))
        .bg(t.bg_canvas)
        .border_1()
        .border_color(t.border_strong)
        .hover(|s| s.border_color(t.accent))
        .on_click(move |_ev, _window, _cx| {
            let val = Value::String(next_sample.clone());
            (on_state)(binding_key.clone(), val.clone());
            (on_form)(form_name.clone(), name.clone(), val);
        })
        .child(
            div()
                .text_size(px(13.0))
                .text_color(if current_val.is_empty() {
                    t.text_muted
                } else {
                    t.text_primary
                })
                .child(display),
        )
        .child(
            div()
                .text_size(px(10.5))
                .font_family("JetBrains Mono")
                .text_color(t.text_muted)
                .child(input_type),
        )
        .into_any_element()
}

fn render_select(node: &ElementNode, _window: &mut Window, ctx: &RenderContext<'_>) -> AnyElement {
    let t = ctx.theme;
    let name = node.prop_str("name").unwrap_or_else(|| "select".into());
    let binding_key = node
        .prop_binding("value")
        .map(str::to_string)
        .unwrap_or_else(|| name.clone());

    let current_val = ctx
        .state_value(&binding_key)
        .and_then(Value::as_opt_string)
        .or_else(|| node.prop_str("value"))
        .unwrap_or_default();

    let options: Vec<(String, String)> = node
        .prop_array("items")
        .map(|items| {
            items
                .iter()
                .filter_map(|item| match item {
                    Value::Element(el) => {
                        let v = el.prop_str("value").unwrap_or_default();
                        let l = el.prop_str("label").unwrap_or_else(|| v.clone());
                        Some((v, l))
                    }
                    Value::String(s) => Some((s.clone(), s.clone())),
                    _ => None,
                })
                .collect()
        })
        .unwrap_or_default();

    let mut row = div().flex().flex_row().flex_wrap().w_full().gap(px(6.0));

    for (val, label) in options {
        let selected = val == current_val;
        let on_state = ctx.callbacks.on_state_change.clone();
        let on_form = ctx.callbacks.on_form_field.clone();
        let state_key = binding_key.clone();
        let field_name = name.clone();
        let form_name = ctx.form_name.clone();
        let next_val = val.clone();

        row = row.child(
            div()
                .id(next_id("sel"))
                .cursor_pointer()
                .px(px(11.0))
                .py(px(6.0))
                .rounded(px(7.0))
                .border_1()
                .text_size(px(12.5))
                .font_weight(FontWeight::MEDIUM)
                .when(selected, |s| {
                    s.bg(t.accent_soft)
                        .border_color(t.accent)
                        .text_color(t.accent)
                })
                .when(!selected, |s| {
                    s.bg(t.bg_surface)
                        .border_color(t.border_strong)
                        .text_color(t.text_secondary)
                        .hover(|h| h.bg(t.bg_hover).text_color(t.text_primary))
                })
                .on_click(move |_ev, _window, _cx| {
                    let v = Value::String(next_val.clone());
                    (on_state)(state_key.clone(), v.clone());
                    (on_form)(form_name.clone(), field_name.clone(), v);
                })
                .child(label),
        );
    }

    row.into_any_element()
}

fn render_select_item_standalone(
    node: &ElementNode,
    _window: &mut Window,
    ctx: &RenderContext<'_>,
) -> AnyElement {
    let label = node.prop_str("label").unwrap_or_default();
    render_pill(&label, "neutral", ctx).into_any_element()
}

fn render_form(node: &ElementNode, window: &mut Window, ctx: &RenderContext<'_>) -> AnyElement {
    let form_name = node.prop_str("name").unwrap_or_else(|| "form".into());
    let scoped = ctx.with_form(form_name);

    let mut d = div().flex().flex_col().w_full().min_w_0().gap(px(12.0));
    d = append_value_children(d, node.prop("fields"), window, &scoped, false);
    if let Some(buttons) = node.prop("buttons") {
        d = append_single_child(d, buttons, window, &scoped, false);
    }
    d.into_any_element()
}

fn render_form_control(
    node: &ElementNode,
    window: &mut Window,
    ctx: &RenderContext<'_>,
) -> AnyElement {
    let t = ctx.theme;
    let label = node.prop_str("label").unwrap_or_default();
    let hint = node.prop_str("hint");

    let mut d = div().flex().flex_col().w_full().gap(px(5.0)).child(
        div()
            .text_size(px(12.0))
            .font_weight(FontWeight::MEDIUM)
            .text_color(t.text_secondary)
            .child(label),
    );

    if let Some(input) = node.prop("input") {
        d = append_single_child(d, input, window, ctx, false);
    }

    if let Some(h) = hint
        && !h.is_empty()
    {
        d = d.child(div().text_size(px(11.5)).text_color(t.text_muted).child(h));
    }

    d.into_any_element()
}

/// Graceful fallback for unknown or still-streaming component types.
pub fn render_fallback_element(node: &ElementNode, ctx: &RenderContext<'_>) -> AnyElement {
    let t = ctx.theme;
    div()
        .flex()
        .flex_row()
        .items_center()
        .gap(px(8.0))
        .px(px(10.0))
        .py(px(7.0))
        .rounded(px(6.0))
        .bg(t.bg_subtle)
        .border_1()
        .border_color(t.border)
        .child(render_pill(&node.component, "warning", ctx))
        .child(
            div()
                .text_size(px(12.0))
                .text_color(t.text_muted)
                .child(format!("{} props", node.props.len())),
        )
        .into_any_element()
}

use std::sync::atomic::{AtomicU64, Ordering};

use gpui::{
    AnyElement, Div, ElementId, FontWeight, Rgba, SharedString, Window, div, prelude::*, px,
};

use crate::charts::register_chart_components;
use crate::forms_cards::register_form_and_card_components;
use crate::registry::{ComponentRegistry, ComponentSchema, PropSchema, RenderContext};
use crate::value::{ActionPlan, ActionStep, ElementNode, Value, format_number};

static INTERACTION_ID_SEQ: AtomicU64 = AtomicU64::new(1);

pub(crate) fn next_id(prefix: &str) -> ElementId {
    let n = INTERACTION_ID_SEQ.fetch_add(1, Ordering::Relaxed);
    ElementId::Name(SharedString::from(format!("oui-{prefix}-{n}")))
}

/// Complete canonical table of all 82 standard OpenUI components across the 10 upstream groups
/// (`openuiLibrary.tsx`: Layout 10, Content 11, Tables 3, Charts 2D 6, Charts 1D 4, Scatter 3,
/// Forms 19, Buttons 3, Data Display 6, Cards 17).
pub const STANDARD_OPENUI_COMPONENTS: &[(&str, &str)] = &[
    // Layout (10)
    ("Layout", "Stack"),
    ("Layout", "Tabs"),
    ("Layout", "TabItem"),
    ("Layout", "Accordion"),
    ("Layout", "AccordionItem"),
    ("Layout", "Steps"),
    ("Layout", "StepsItem"),
    ("Layout", "Carousel"),
    ("Layout", "Separator"),
    ("Layout", "Modal"),
    // Content (11)
    ("Content", "Card"),
    ("Content", "CardHeader"),
    ("Content", "TextContent"),
    ("Content", "MarkDownRenderer"),
    ("Content", "Callout"),
    ("Content", "TextCallout"),
    ("Content", "Image"),
    ("Content", "ImageBlock"),
    ("Content", "ImageGallery"),
    ("Content", "CodeBlock"),
    ("Content", "InlineHeader"),
    // Tables (3)
    ("Tables", "Table"),
    ("Tables", "Col"),
    ("Tables", "EditableTable"),
    // Charts (2D) (6)
    ("Charts (2D)", "BarChart"),
    ("Charts (2D)", "LineChart"),
    ("Charts (2D)", "AreaChart"),
    ("Charts (2D)", "RadarChart"),
    ("Charts (2D)", "HorizontalBarChart"),
    ("Charts (2D)", "Series"),
    // Charts (1D) (4)
    ("Charts (1D)", "PieChart"),
    ("Charts (1D)", "RadialChart"),
    ("Charts (1D)", "SingleStackedBarChart"),
    ("Charts (1D)", "Slice"),
    // Charts (Scatter) (3)
    ("Charts (Scatter)", "ScatterChart"),
    ("Charts (Scatter)", "ScatterSeries"),
    ("Charts (Scatter)", "Point"),
    // Forms (19)
    ("Forms", "Form"),
    ("Forms", "FormControl"),
    ("Forms", "Label"),
    ("Forms", "Input"),
    ("Forms", "TextArea"),
    ("Forms", "Select"),
    ("Forms", "SelectItem"),
    ("Forms", "DatePicker"),
    ("Forms", "Slider"),
    ("Forms", "CheckBoxGroup"),
    ("Forms", "CheckBoxItem"),
    ("Forms", "RadioGroup"),
    ("Forms", "RadioItem"),
    ("Forms", "SwitchGroup"),
    ("Forms", "SwitchItem"),
    ("Forms", "Chips"),
    ("Forms", "ChipItem"),
    ("Forms", "OptionCards"),
    ("Forms", "OptionCard"),
    // Buttons (3)
    ("Buttons", "Button"),
    ("Buttons", "Buttons"),
    ("Buttons", "IconButton"),
    // Data Display (6)
    ("Data Display", "TagBlock"),
    ("Data Display", "Tag"),
    ("Data Display", "Icon"),
    ("Data Display", "EntityList"),
    ("Data Display", "ListBlock"),
    ("Data Display", "ListItem"),
    // Cards (17)
    ("Cards", "SnippetCardBlock"),
    ("Cards", "SnippetCardItem"),
    ("Cards", "OverviewCardBlock"),
    ("Cards", "OverviewCardItem"),
    ("Cards", "ContextCardBlock"),
    ("Cards", "ContextCardItem"),
    ("Cards", "CompositeCardBlock"),
    ("Cards", "CompositeCardItem"),
    ("Cards", "VisualCardBlock"),
    ("Cards", "VisualCardItem"),
    ("Cards", "Text"),
    ("Cards", "BoldText"),
    ("Cards", "IconText"),
    ("Cards", "ImageText"),
    ("Cards", "ImageTextLarge"),
    ("Cards", "MetricIndicatorInline"),
    ("Cards", "MetricIndicatorWithStrikethrough"),
];

/// Register all 82 standard OpenUI components plus convenience aliases (`Row`, `Title`, `Badge`,
/// `Stat`, `Metric`, `List`, `Alert`, `Divider`, `ProgressBar`, `Sparkline`, `Checkbox`, `Switch`).
pub fn register_builtin_components(reg: &mut ComponentRegistry) {
    // ── Layout (10) ─────────────────────────────────────────────────────────
    reg.register_component(
        ComponentSchema::new(
            "Stack",
            "Layout",
            "Flex container stacking children vertically or horizontally",
        )
        .prop(PropSchema::required("children", "Element[]"))
        .prop(
            PropSchema::optional("direction", "\"column\" | \"row\"")
                .with_default(Value::String("column".into())),
        )
        .prop(
            PropSchema::optional(
                "gap",
                "\"none\" | \"xs\" | \"s\" | \"m\" | \"l\" | \"xl\" | number",
            )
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

    reg.register_component(
        ComponentSchema::new("Accordion", "Layout", "Collapsible vertical sections")
            .prop(PropSchema::required("items", "AccordionItem[]")),
        render_accordion,
    );

    reg.register_component(
        ComponentSchema::new(
            "AccordionItem",
            "Layout",
            "Single collapsible section inside Accordion",
        )
        .prop(PropSchema::required("value", "string"))
        .prop(PropSchema::required("trigger", "string"))
        .prop(PropSchema::required("content", "Element | Element[]")),
        render_accordion_item_standalone,
    );

    reg.register_component(
        ComponentSchema::new(
            "Steps",
            "Layout",
            "Numbered step-by-step progression timeline",
        )
        .prop(PropSchema::required("items", "StepsItem[]")),
        render_steps,
    );

    reg.register_component(
        ComponentSchema::new("StepsItem", "Layout", "Single numbered step inside Steps")
            .prop(PropSchema::required("title", "string"))
            .prop(PropSchema::required("details", "string")),
        render_steps_item_standalone,
    );

    reg.register_component(
        ComponentSchema::new(
            "Carousel",
            "Layout",
            "Horizontal scrollable row of slides/cards",
        )
        .prop(PropSchema::required("children", "Element[] | Element[][]"))
        .prop(
            PropSchema::optional("variant", "\"card\" | \"sunk\"")
                .with_default(Value::String("card".into())),
        ),
        render_carousel,
    );

    reg.register_component(
        ComponentSchema::new(
            "Separator",
            "Layout",
            "Visual horizontal or vertical divider",
        )
        .prop(
            PropSchema::optional("orientation", "\"horizontal\" | \"vertical\"")
                .with_default(Value::String("horizontal".into())),
        )
        .prop(PropSchema::optional("decorative", "boolean")),
        render_separator,
    );

    reg.register_component(
        ComponentSchema::new(
            "Modal",
            "Layout",
            "Dialog panel controlled by reactive `$open` boolean",
        )
        .prop(PropSchema::required("title", "string"))
        .prop(PropSchema::optional("open", "boolean").reactive())
        .prop(PropSchema::required("children", "Element[]"))
        .prop(PropSchema::optional("size", "\"sm\" | \"md\" | \"lg\"")),
        render_modal,
    );

    // ── Content (11) ────────────────────────────────────────────────────────
    reg.register_component(
        ComponentSchema::new(
            "Card",
            "Content",
            "Elevated surface card with subtle border and padding",
        )
        .prop(PropSchema::required("children", "Element[]"))
        .prop(
            PropSchema::optional(
                "variant",
                "\"card\" | \"sunk\" | \"clear\" | \"default\" | \"subtle\" | \"elevated\"",
            )
            .with_default(Value::String("card".into())),
        )
        .prop(
            PropSchema::optional("direction", "\"column\" | \"row\"")
                .with_default(Value::String("column".into())),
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
            "Content",
            "Header row for a card with title, optional subtitle, and trailing badge",
        )
        .prop(PropSchema::optional("title", "string"))
        .prop(PropSchema::optional("subtitle", "string"))
        .prop(PropSchema::optional("badge", "string | Element")),
        render_card_header,
    );

    reg.register_component(
        ComponentSchema::new("TextContent", "Content", "OpenUI standard text block with size token")
            .prop(PropSchema::required("text", "string"))
            .prop(PropSchema::optional("size", "\"small\" | \"default\" | \"large\" | \"small-heavy\" | \"large-heavy\" | \"heavy\" | \"muted\"").with_default(Value::String("default".into()))),
        render_text_content,
    );

    reg.register_component(
        ComponentSchema::new(
            "MarkDownRenderer",
            "Content",
            "Formatted markdown text renderer supporting headings, lists, and code lines",
        )
        .prop(PropSchema::required("textMarkdown", "string"))
        .prop(PropSchema::optional(
            "variant",
            "\"clear\" | \"card\" | \"sunk\"",
        )),
        render_markdown,
    );

    reg.register_component(
        ComponentSchema::new(
            "Callout",
            "Content",
            "Semantic status callout banner with optional reactive `$visible`",
        )
        .prop(PropSchema::required(
            "variant",
            "\"info\" | \"warning\" | \"error\" | \"success\" | \"neutral\" | \"danger\"",
        ))
        .prop(PropSchema::required("title", "string"))
        .prop(PropSchema::optional("description", "string"))
        .prop(PropSchema::optional("visible", "boolean").reactive()),
        render_callout,
    );

    reg.register_component(
        ComponentSchema::new(
            "TextCallout",
            "Content",
            "Compact inline semantic text callout",
        )
        .prop(
            PropSchema::optional(
                "variant",
                "\"neutral\" | \"info\" | \"warning\" | \"success\" | \"danger\"",
            )
            .with_default(Value::String("info".into())),
        )
        .prop(PropSchema::optional("title", "string"))
        .prop(PropSchema::optional("description", "string")),
        render_callout,
    );

    reg.register_component(
        ComponentSchema::new(
            "Image",
            "Content",
            "Framed media card with alt text and optional source URL",
        )
        .prop(PropSchema::required("alt", "string"))
        .prop(PropSchema::optional("src", "string")),
        render_image,
    );

    reg.register_component(
        ComponentSchema::new(
            "ImageBlock",
            "Content",
            "Full-width image block with caption",
        )
        .prop(PropSchema::required("src", "string"))
        .prop(PropSchema::optional("alt", "string")),
        render_image_block,
    );

    reg.register_component(
        ComponentSchema::new(
            "ImageGallery",
            "Content",
            "Responsive multi-image gallery grid",
        )
        .prop(PropSchema::required(
            "images",
            "{src: string, alt?: string, details?: string}[]",
        )),
        render_image_gallery,
    );

    reg.register_component(
        ComponentSchema::new(
            "CodeBlock",
            "Content",
            "Monospace code snippet block (supports `(code, lang?, title?)` and `(lang, code)`)",
        )
        .prop(PropSchema::required("first", "string"))
        .prop(PropSchema::optional("second", "string"))
        .prop(PropSchema::optional("title", "string")),
        render_code_block,
    );

    reg.register_component(
        ComponentSchema::new(
            "InlineHeader",
            "Content",
            "Compact section heading with optional one-line description",
        )
        .prop(PropSchema::required("title", "string"))
        .prop(PropSchema::optional("description", "string")),
        render_inline_header,
    );

    // ── Tables (3) ──────────────────────────────────────────────────────────
    reg.register_component(
        ComponentSchema::new(
            "Table",
            "Tables",
            "Column-oriented data table `Table([Col(...)])` or `(headers, rows)`",
        )
        .prop(PropSchema::required("columns", "Col[] | string[]"))
        .prop(PropSchema::optional("rows", "any[][]")),
        render_table,
    );

    reg.register_component(
        ComponentSchema::new(
            "Col",
            "Tables",
            "Table column `Col(label, data, type?)` or vertical layout column",
        )
        .prop(PropSchema::required("first", "string | Element[]"))
        .prop(PropSchema::optional("second", "any[] | string"))
        .prop(PropSchema::optional(
            "third",
            "\"string\" | \"number\" | \"action\" | \"badge\"",
        )),
        render_col,
    );

    reg.register_component(
        ComponentSchema::new(
            "EditableTable",
            "Tables",
            "Interactive spreadsheet-like table with editable cells",
        )
        .prop(PropSchema::required("name", "string"))
        .prop(PropSchema::required("columns", "Col[] | string[]"))
        .prop(PropSchema::optional("rows", "any[][]"))
        .prop(PropSchema::optional("value", "any").reactive()),
        render_editable_table,
    );

    // ── Buttons (3) ─────────────────────────────────────────────────────────
    reg.register_component(
        ComponentSchema::new(
            "Button",
            "Buttons",
            "Clickable button triggering an `@Action` or `Action([...])`",
        )
        .prop(PropSchema::required("label", "string"))
        .prop(PropSchema::optional("action", "Action"))
        .prop(
            PropSchema::optional(
                "variant",
                "\"primary\" | \"secondary\" | \"tertiary\" | \"ghost\" | \"danger\"",
            )
            .with_default(Value::String("secondary".into())),
        )
        .prop(PropSchema::optional(
            "type",
            "\"normal\" | \"destructive\" | \"button\" | \"submit\"",
        ))
        .prop(PropSchema::optional(
            "size",
            "\"extra-small\" | \"sm\" | \"small\" | \"md\" | \"medium\" | \"lg\" | \"large\"",
        )),
        render_button,
    );

    reg.register_component(
        ComponentSchema::new(
            "Buttons",
            "Buttons",
            "Group of buttons laid out horizontally or vertically",
        )
        .prop(PropSchema::required("buttons", "Button[]"))
        .prop(
            PropSchema::optional("direction", "\"row\" | \"column\"")
                .with_default(Value::String("row".into())),
        ),
        render_buttons,
    );

    reg.register_component(
        ComponentSchema::new("IconButton", "Buttons", "Compact icon-only action button")
            .prop(PropSchema::required("icon", "string"))
            .prop(PropSchema::required("name", "string"))
            .prop(PropSchema::optional("action", "Action"))
            .prop(PropSchema::optional(
                "variant",
                "\"primary\" | \"secondary\" | \"ghost\"",
            )),
        render_icon_button,
    );

    // ── Data Display (6) ────────────────────────────────────────────────────
    reg.register_component(
        ComponentSchema::new("TagBlock", "Data Display", "Wrap row of styled Tag pills")
            .prop(PropSchema::required("tags", "string[] | Tag[]"))
            .prop(PropSchema::optional("size", "\"sm\" | \"md\" | \"lg\"")),
        render_tag_block,
    );

    reg.register_component(
        ComponentSchema::new(
            "Tag",
            "Data Display",
            "Compact semantic tag pill with optional icon",
        )
        .prop(PropSchema::required("text", "string"))
        .prop(PropSchema::optional("icon", "string"))
        .prop(PropSchema::optional("size", "\"sm\" | \"md\" | \"lg\""))
        .prop(
            PropSchema::optional(
                "variant",
                "\"neutral\" | \"info\" | \"success\" | \"warning\" | \"danger\" | \"accent\"",
            )
            .with_default(Value::String("neutral".into())),
        ),
        render_tag,
    );

    reg.register_component(
        ComponentSchema::new(
            "Icon",
            "Data Display",
            "Crisp vector/glyph icon by kebab-case Lucide name",
        )
        .prop(PropSchema::required("name", "string"))
        .prop(PropSchema::optional(
            "size",
            "\"sm\" | \"md\" | \"lg\" | number",
        ))
        .prop(PropSchema::optional(
            "variant",
            "\"neutral\" | \"accent\" | \"success\" | \"warning\" | \"danger\"",
        )),
        render_icon,
    );

    reg.register_component(
        ComponentSchema::new(
            "EntityList",
            "Data Display",
            "Two-column key/value metadata table",
        )
        .prop(PropSchema::required(
            "items",
            "{label: string, value: string}[] | Element[]",
        ))
        .prop(PropSchema::optional("size", "\"default\" | \"compact\"")),
        render_entity_list,
    );

    reg.register_component(
        ComponentSchema::new(
            "ListBlock",
            "Data Display",
            "Structured vertical list of ListItem rows",
        )
        .prop(PropSchema::required(
            "items",
            "ListItem[] | Element[] | string[]",
        ))
        .prop(PropSchema::optional(
            "variant",
            "\"number\" | \"image\" | \"default\"",
        ))
        .prop(PropSchema::optional("size", "\"default\" | \"compact\"")),
        render_list,
    );

    reg.register_component(
        ComponentSchema::new(
            "ListItem",
            "Data Display",
            "Row inside a ListBlock/List with title, subtitle, trailing value/action, and status",
        )
        .prop(PropSchema::required("title", "string"))
        .prop(PropSchema::optional("subtitle", "string"))
        .prop(PropSchema::optional(
            "trailing",
            "string | Element | object",
        ))
        .prop(PropSchema::optional(
            "variant",
            "\"neutral\" | \"success\" | \"warning\" | \"danger\" | \"info\" | string",
        ))
        .prop(PropSchema::optional("action", "Action")),
        render_list_item,
    );

    // ── Charts (13 standard + ProgressBar & Sparkline) ──────────────────────
    register_chart_components(reg);

    // ── Forms (19 standard) & Cards (17 standard) ───────────────────────────
    register_form_and_card_components(reg);

    // ── Ergonomic Aliases (preserved for full V1 & Intelligent UI compat) ───
    reg.register_component(
        ComponentSchema::new(
            "Row",
            "Layout",
            "Horizontal flex row container (alias for Stack row)",
        )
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

    reg.register_component(
        ComponentSchema::new(
            "Divider",
            "Layout",
            "Horizontal divider with optional label (alias for Separator)",
        )
        .prop(PropSchema::optional("label", "string")),
        render_divider,
    );

    reg.register_component(
        ComponentSchema::new(
            "Title",
            "Content",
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
        ComponentSchema::new(
            "Badge",
            "Data Display",
            "Compact semantic pill label (alias for Tag)",
        )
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
        ComponentSchema::new(
            "Stat",
            "Data Display",
            "KPI metric tile with label, value, delta, and trend",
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
        ComponentSchema::new("Metric", "Data Display", "KPI metric tile (alias for Stat)")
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
            "Data Display",
            "Structured list (alias for ListBlock)",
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
            "Alert",
            "Content",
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
}

// ── Shared Layout & Styling Helpers ─────────────────────────────────────────

pub(crate) fn gap_px(val: Option<&Value>, default_px: f32) -> f32 {
    match val {
        Some(Value::Number(n)) => *n as f32,
        Some(Value::String(s)) => match s.as_str() {
            "none" | "0" => 0.0,
            "xs" => 4.0,
            "s" | "sm" => 8.0,
            "m" | "md" => 12.0,
            "l" | "lg" => 18.0,
            "xl" | "2xl" => 24.0,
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

pub(crate) fn append_value_children(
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

pub(crate) fn append_single_child(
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

pub(crate) fn semantic_colors(variant: &str, ctx: &RenderContext<'_>) -> (Rgba, Rgba) {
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

pub(crate) fn render_pill(label: &str, variant: &str, ctx: &RenderContext<'_>) -> Div {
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

pub(crate) fn icon_glyph(name: &str) -> &'static str {
    match name.to_lowercase().as_str() {
        "check" | "circle-check" | "check-circle" => "✓",
        "alert-triangle" | "triangle-alert" | "warning" => "▲",
        "alert-circle" | "circle-alert" | "x-circle" | "x" => "✕",
        "info" => "ℹ",
        "sparkles" | "star" => "★",
        "arrow-up" | "trending-up" => "↗",
        "arrow-down" | "trending-down" => "↘",
        "arrow-right" | "chevron-right" => "→",
        "mail" | "send" => "✉",
        "phone" | "call" => "☎",
        "calendar" | "clock" => "◷",
        "user" | "users" => "◉",
        "shield" | "lock" => "◆",
        "zap" | "activity" => "⚡",
        "search" => "⌕",
        "plus" => "+",
        "settings" | "sliders" => "⚙",
        "copy" => "⧉",
        "external-link" => "↗",
        "building" | "briefcase" => "▣",
        _ => "•",
    }
}

// ── Layout Renderers ────────────────────────────────────────────────────────

fn render_stack(node: &ElementNode, window: &mut Window, ctx: &RenderContext<'_>) -> AnyElement {
    let direction = node
        .prop_str("direction")
        .unwrap_or_else(|| "column".into());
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

        header = header.child(
            div()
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
                .child(trigger),
        );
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

fn render_accordion(
    node: &ElementNode,
    window: &mut Window,
    ctx: &RenderContext<'_>,
) -> AnyElement {
    let t = ctx.theme;
    let Some(items) = node.prop_array("items") else {
        return div().into_any_element();
    };
    let acc_key = format!("__acc_{}", node.id.as_deref().unwrap_or("default"));
    let first_val = items
        .iter()
        .find_map(|v| match v {
            Value::Element(el) => el.prop_str("value"),
            _ => None,
        })
        .unwrap_or_default();
    let open_val = ctx
        .state_value(&acc_key)
        .and_then(Value::as_opt_string)
        .unwrap_or(first_val);

    let mut container = div()
        .flex()
        .flex_col()
        .w_full()
        .rounded(px(9.0))
        .border_1()
        .border_color(t.border)
        .bg(t.bg_surface)
        .overflow_hidden();

    for (idx, item) in items.iter().enumerate() {
        if let Value::Element(el) = item {
            let val = el.prop_str("value").unwrap_or_else(|| idx.to_string());
            let trigger = el.prop_str("trigger").unwrap_or_else(|| val.clone());
            let is_open = val == open_val;
            let on_state = ctx.callbacks.on_state_change.clone();
            let key = acc_key.clone();
            let next_val = if is_open { String::new() } else { val.clone() };

            let mut sec = div()
                .flex()
                .flex_col()
                .w_full()
                .when(idx > 0, |s| s.border_t_1().border_color(t.border))
                .child(
                    div()
                        .id(next_id("acc"))
                        .cursor_pointer()
                        .flex()
                        .flex_row()
                        .w_full()
                        .items_center()
                        .justify_between()
                        .px(px(14.0))
                        .py(px(10.0))
                        .hover(|s| s.bg(t.bg_subtle))
                        .on_click(move |_, _, _| {
                            (on_state)(key.clone(), Value::String(next_val.clone()));
                        })
                        .child(
                            div()
                                .text_size(px(13.0))
                                .font_weight(FontWeight::MEDIUM)
                                .text_color(t.text_primary)
                                .child(trigger),
                        )
                        .child(
                            div()
                                .text_size(px(12.0))
                                .text_color(t.text_muted)
                                .child(if is_open { "▾" } else { "▸" }),
                        ),
                );

            if is_open {
                let mut content = div()
                    .flex()
                    .flex_col()
                    .w_full()
                    .gap(px(8.0))
                    .px(px(14.0))
                    .pb(px(12.0));
                content = append_value_children(content, el.prop("content"), window, ctx, false);
                sec = sec.child(content);
            }
            container = container.child(sec);
        }
    }

    container.into_any_element()
}

fn render_accordion_item_standalone(
    node: &ElementNode,
    window: &mut Window,
    ctx: &RenderContext<'_>,
) -> AnyElement {
    let mut d = div()
        .flex()
        .flex_col()
        .w_full()
        .gap(px(6.0))
        .p(px(12.0))
        .rounded(px(8.0))
        .bg(ctx.theme.bg_surface)
        .border_1()
        .border_color(ctx.theme.border)
        .child(
            div()
                .text_size(px(13.0))
                .font_weight(FontWeight::SEMIBOLD)
                .text_color(ctx.theme.text_primary)
                .child(node.prop_str("trigger").unwrap_or_default()),
        );
    d = append_value_children(d, node.prop("content"), window, ctx, false);
    d.into_any_element()
}

fn render_steps(node: &ElementNode, _window: &mut Window, ctx: &RenderContext<'_>) -> AnyElement {
    let t = ctx.theme;
    let mut list = div().flex().flex_col().w_full().gap(px(10.0));
    if let Some(items) = node.prop_array("items") {
        for (idx, item) in items.iter().enumerate() {
            if let Value::Element(el) = item {
                let title = el.prop_str("title").unwrap_or_default();
                let details = el.prop_str("details").unwrap_or_default();
                list = list.child(
                    div()
                        .flex()
                        .flex_row()
                        .w_full()
                        .items_start()
                        .gap(px(12.0))
                        .child(
                            div()
                                .w(px(24.0))
                                .h(px(24.0))
                                .rounded(px(999.0))
                                .bg(t.accent_soft)
                                .border_1()
                                .border_color(t.accent)
                                .flex()
                                .items_center()
                                .justify_center()
                                .font_family("JetBrains Mono")
                                .text_size(px(11.5))
                                .font_weight(FontWeight::SEMIBOLD)
                                .text_color(t.accent)
                                .child((idx + 1).to_string()),
                        )
                        .child(
                            div()
                                .flex()
                                .flex_col()
                                .flex_1()
                                .gap(px(2.0))
                                .child(
                                    div()
                                        .text_size(px(13.0))
                                        .font_weight(FontWeight::SEMIBOLD)
                                        .text_color(t.text_primary)
                                        .child(title),
                                )
                                .child(
                                    div()
                                        .text_size(px(12.5))
                                        .text_color(t.text_secondary)
                                        .child(details),
                                ),
                        ),
                );
            }
        }
    }
    list.into_any_element()
}

fn render_steps_item_standalone(
    node: &ElementNode,
    _window: &mut Window,
    ctx: &RenderContext<'_>,
) -> AnyElement {
    let t = ctx.theme;
    div()
        .flex()
        .flex_col()
        .gap(px(2.0))
        .child(
            div()
                .text_size(px(13.0))
                .font_weight(FontWeight::SEMIBOLD)
                .text_color(t.text_primary)
                .child(node.prop_str("title").unwrap_or_default()),
        )
        .child(
            div()
                .text_size(px(12.0))
                .text_color(t.text_secondary)
                .child(node.prop_str("details").unwrap_or_default()),
        )
        .into_any_element()
}

fn render_carousel(node: &ElementNode, window: &mut Window, ctx: &RenderContext<'_>) -> AnyElement {
    let t = ctx.theme;
    let mut row = div()
        .id(next_id("carousel"))
        .flex()
        .flex_row()
        .w_full()
        .gap(px(12.0))
        .overflow_x_scroll()
        .pb(px(4.0));

    if let Some(slides) = node.prop_array("children") {
        for slide in slides {
            let mut card = div()
                .flex()
                .flex_col()
                .min_w(px(240.0))
                .flex_1()
                .p(px(12.0))
                .gap(px(8.0))
                .rounded(px(9.0))
                .bg(t.bg_surface)
                .border_1()
                .border_color(t.border);
            card = append_value_children(card, Some(slide), window, ctx, false);
            row = row.child(card);
        }
    }
    row.into_any_element()
}

fn render_separator(
    node: &ElementNode,
    _window: &mut Window,
    ctx: &RenderContext<'_>,
) -> AnyElement {
    let orient = node
        .prop_str("orientation")
        .unwrap_or_else(|| "horizontal".into());
    if orient == "vertical" {
        div()
            .w(px(1.0))
            .h(px(20.0))
            .mx(px(4.0))
            .bg(ctx.theme.border)
            .into_any_element()
    } else {
        div()
            .w_full()
            .h(px(1.0))
            .my(px(4.0))
            .bg(ctx.theme.border)
            .into_any_element()
    }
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

fn render_modal(node: &ElementNode, window: &mut Window, ctx: &RenderContext<'_>) -> AnyElement {
    let t = ctx.theme;
    let binding_key = node.prop_binding("open").map(str::to_string);
    let is_open = binding_key
        .as_deref()
        .and_then(|k| ctx.state_value(k).and_then(Value::as_bool))
        .or_else(|| node.prop_bool("open"))
        .unwrap_or(true);

    if !is_open {
        return div().into_any_element();
    }

    let title = node.prop_str("title").unwrap_or_else(|| "Dialog".into());
    let on_state = ctx.callbacks.on_state_change.clone();

    let mut header = div()
        .flex()
        .flex_row()
        .w_full()
        .items_center()
        .justify_between()
        .pb(px(10.0))
        .border_b_1()
        .border_color(t.border)
        .child(
            div()
                .text_size(px(15.0))
                .font_weight(FontWeight::SEMIBOLD)
                .text_color(t.text_primary)
                .child(title),
        );

    if let Some(key) = binding_key {
        header = header.child(
            div()
                .id(next_id("modal-close"))
                .cursor_pointer()
                .px(px(8.0))
                .py(px(3.0))
                .rounded(px(6.0))
                .bg(t.bg_subtle)
                .text_size(px(12.0))
                .text_color(t.text_secondary)
                .hover(|s| s.bg(t.bg_hover).text_color(t.text_primary))
                .on_click(move |_, _, _| {
                    (on_state)(key.clone(), Value::Bool(false));
                })
                .child("✕"),
        );
    }

    let mut dialog = div()
        .flex()
        .flex_col()
        .w_full()
        .p(px(16.0))
        .gap(px(12.0))
        .rounded(px(12.0))
        .bg(t.bg_elevated)
        .border_1()
        .border_color(t.border_strong)
        .child(header);
    dialog = append_value_children(dialog, node.prop("children"), window, ctx, false);
    dialog.into_any_element()
}

// ── Content Renderers ───────────────────────────────────────────────────────

fn render_card(node: &ElementNode, window: &mut Window, ctx: &RenderContext<'_>) -> AnyElement {
    let t = ctx.theme;
    let variant = node.prop_str("variant").unwrap_or_else(|| "card".into());
    let direction = node
        .prop_str("direction")
        .unwrap_or_else(|| "column".into());
    let is_row = direction == "row";
    let gap = gap_px(node.prop("gap"), 12.0);

    let bg = match variant.as_str() {
        "subtle" | "sunk" => t.bg_subtle,
        "elevated" => t.bg_elevated,
        "clear" => t.bg_canvas,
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
            Value::Element(el) => row = row.child(ctx.render_child(el, window)),
            Value::String(s) if !s.is_empty() => row = row.child(render_pill(s, "neutral", ctx)),
            _ => {}
        }
    }
    row.into_any_element()
}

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

fn render_text_content(
    node: &ElementNode,
    _window: &mut Window,
    ctx: &RenderContext<'_>,
) -> AnyElement {
    let t = ctx.theme;
    let text = node.prop_str("text").unwrap_or_default();
    let variant = node
        .prop_str("size")
        .or_else(|| node.prop_str("variant"))
        .unwrap_or_else(|| "default".into());

    let (size, weight, color) = match variant.as_str() {
        "large-heavy" => (18.0, FontWeight::SEMIBOLD, t.text_primary),
        "large" => (16.0, FontWeight::MEDIUM, t.text_primary),
        "small-heavy" => (12.0, FontWeight::SEMIBOLD, t.text_primary),
        "heavy" => (14.0, FontWeight::SEMIBOLD, t.text_primary),
        "small" => (12.0, FontWeight::NORMAL, t.text_secondary),
        "muted" => (13.0, FontWeight::NORMAL, t.text_muted),
        _ => (13.5, FontWeight::NORMAL, t.text_primary),
    };

    div()
        .text_size(px(size))
        .font_weight(weight)
        .text_color(color)
        .line_height(px(size * 1.45))
        .child(text)
        .into_any_element()
}

fn render_markdown(
    node: &ElementNode,
    _window: &mut Window,
    ctx: &RenderContext<'_>,
) -> AnyElement {
    let t = ctx.theme;
    let md = node.prop_str("textMarkdown").unwrap_or_default();
    let variant = node.prop_str("variant").unwrap_or_else(|| "clear".into());

    let mut col = div().flex().flex_col().w_full().gap(px(5.0));
    if variant == "card" || variant == "sunk" {
        col = col
            .p(px(12.0))
            .rounded(px(8.0))
            .bg(if variant == "sunk" {
                t.bg_subtle
            } else {
                t.bg_surface
            })
            .border_1()
            .border_color(t.border);
    }

    for line in md.lines() {
        let trimmed = line.trim();
        if trimmed.is_empty() {
            continue;
        }
        if let Some(h) = trimmed.strip_prefix("### ") {
            col = col.child(
                div()
                    .text_size(px(14.0))
                    .font_weight(FontWeight::SEMIBOLD)
                    .text_color(t.text_primary)
                    .child(h.to_string()),
            );
        } else if let Some(h) = trimmed.strip_prefix("## ") {
            col = col.child(
                div()
                    .text_size(px(16.0))
                    .font_weight(FontWeight::SEMIBOLD)
                    .text_color(t.text_primary)
                    .child(h.to_string()),
            );
        } else if let Some(h) = trimmed.strip_prefix("# ") {
            col = col.child(
                div()
                    .text_size(px(18.0))
                    .font_weight(FontWeight::SEMIBOLD)
                    .text_color(t.text_primary)
                    .child(h.to_string()),
            );
        } else if let Some(item) = trimmed
            .strip_prefix("- ")
            .or_else(|| trimmed.strip_prefix("* "))
        {
            col = col.child(
                div()
                    .flex()
                    .flex_row()
                    .gap(px(8.0))
                    .pl(px(4.0))
                    .child(div().text_size(px(13.0)).text_color(t.accent).child("•"))
                    .child(
                        div()
                            .flex_1()
                            .text_size(px(13.0))
                            .text_color(t.text_primary)
                            .child(item.replace("**", "")),
                    ),
            );
        } else {
            col = col.child(
                div()
                    .text_size(px(13.0))
                    .line_height(px(19.0))
                    .text_color(t.text_primary)
                    .child(trimmed.replace("**", "")),
            );
        }
    }
    col.into_any_element()
}

fn render_callout(node: &ElementNode, _window: &mut Window, ctx: &RenderContext<'_>) -> AnyElement {
    let t = ctx.theme;
    if let Some(vis_key) = node.prop_binding("visible")
        && ctx.state_value(vis_key).and_then(Value::as_bool) == Some(false)
    {
        return div().into_any_element();
    }
    if node.prop_bool("visible") == Some(false) {
        return div().into_any_element();
    }

    let variant = node.prop_str("variant").unwrap_or_else(|| "info".into());
    let title = node.prop_str("title").unwrap_or_default();
    let desc = node.prop_str("description");
    let (accent, soft_bg) = semantic_colors(&variant, ctx);

    let mut body = div().flex().flex_col().gap(px(3.0)).min_w_0().flex_1();
    if !title.is_empty() {
        body = body.child(
            div()
                .text_size(px(13.0))
                .font_weight(FontWeight::SEMIBOLD)
                .text_color(t.text_primary)
                .child(title),
        );
    }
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

fn render_image(node: &ElementNode, _window: &mut Window, ctx: &RenderContext<'_>) -> AnyElement {
    let t = ctx.theme;
    let alt = node.prop_str("alt").unwrap_or_else(|| "Image".into());
    let src = node.prop_str("src").unwrap_or_default();
    div()
        .flex()
        .flex_col()
        .w_full()
        .p(px(14.0))
        .gap(px(4.0))
        .rounded(px(9.0))
        .bg(t.bg_subtle)
        .border_1()
        .border_color(t.border)
        .child(
            div()
                .text_size(px(13.0))
                .font_weight(FontWeight::MEDIUM)
                .text_color(t.text_primary)
                .child(format!("◫ {alt}")),
        )
        .when(!src.is_empty(), |d| {
            d.child(
                div()
                    .font_family("JetBrains Mono")
                    .text_size(px(11.0))
                    .text_color(t.text_muted)
                    .child(src),
            )
        })
        .into_any_element()
}

fn render_image_block(
    node: &ElementNode,
    _window: &mut Window,
    ctx: &RenderContext<'_>,
) -> AnyElement {
    let t = ctx.theme;
    let src = node.prop_str("src").unwrap_or_default();
    let alt = node
        .prop_str("alt")
        .unwrap_or_else(|| "Media preview".into());
    div()
        .flex()
        .flex_col()
        .w_full()
        .h(px(110.0))
        .items_center()
        .justify_center()
        .gap(px(4.0))
        .rounded(px(9.0))
        .bg(t.bg_subtle)
        .border_1()
        .border_color(t.border)
        .child(
            div()
                .text_size(px(13.0))
                .font_weight(FontWeight::MEDIUM)
                .text_color(t.text_primary)
                .child(format!("◫ {alt}")),
        )
        .when(!src.is_empty(), |d| {
            d.child(
                div()
                    .font_family("JetBrains Mono")
                    .text_size(px(10.5))
                    .text_color(t.text_muted)
                    .child(src),
            )
        })
        .into_any_element()
}

fn render_image_gallery(
    node: &ElementNode,
    _window: &mut Window,
    ctx: &RenderContext<'_>,
) -> AnyElement {
    let t = ctx.theme;
    let mut row = div().flex().flex_row().flex_wrap().w_full().gap(px(10.0));
    if let Some(images) = node.prop_array("images") {
        for item in images {
            let (alt, details) = match item {
                Value::Object(map) => (
                    map.get("alt")
                        .and_then(Value::as_opt_string)
                        .or_else(|| map.get("src").and_then(Value::as_opt_string))
                        .unwrap_or_else(|| "Image".into()),
                    map.get("details").and_then(Value::as_opt_string),
                ),
                other => (other.to_display_string(), None),
            };
            row = row.child(
                div()
                    .flex()
                    .flex_col()
                    .flex_1()
                    .min_w(px(150.0))
                    .p(px(12.0))
                    .gap(px(4.0))
                    .rounded(px(8.0))
                    .bg(t.bg_subtle)
                    .border_1()
                    .border_color(t.border)
                    .child(
                        div()
                            .text_size(px(12.5))
                            .font_weight(FontWeight::MEDIUM)
                            .text_color(t.text_primary)
                            .child(format!("◫ {alt}")),
                    )
                    .when_some(details, |d, det| {
                        d.child(
                            div()
                                .text_size(px(11.0))
                                .text_color(t.text_muted)
                                .child(det),
                        )
                    }),
            );
        }
    }
    row.into_any_element()
}

fn render_code_block(
    node: &ElementNode,
    _window: &mut Window,
    ctx: &RenderContext<'_>,
) -> AnyElement {
    let t = ctx.theme;
    let first = node.prop_str("first").unwrap_or_default();
    let second = node.prop_str("second").unwrap_or_default();
    let title = node.prop_str("title");

    // Supports both OpenUI standard `CodeBlock(language, codeString)` AND V1 `CodeBlock(code, language, title)`.
    let is_lang_first = matches!(
        first.to_lowercase().as_str(),
        "rust"
            | "rs"
            | "bash"
            | "sh"
            | "json"
            | "ts"
            | "tsx"
            | "js"
            | "sql"
            | "python"
            | "py"
            | "yaml"
            | "toml"
            | "openui"
            | "text"
    ) && !second.is_empty();

    let (lang, code) = if is_lang_first {
        (first, second)
    } else if second.is_empty() {
        ("text".into(), first)
    } else {
        (second, first)
    };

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

fn render_inline_header(
    node: &ElementNode,
    _window: &mut Window,
    ctx: &RenderContext<'_>,
) -> AnyElement {
    let t = ctx.theme;
    let title = node.prop_str("title").unwrap_or_default();
    let desc = node.prop_str("description");
    div()
        .flex()
        .flex_col()
        .w_full()
        .gap(px(2.0))
        .child(
            div()
                .text_size(px(14.0))
                .font_weight(FontWeight::SEMIBOLD)
                .text_color(t.text_primary)
                .child(title),
        )
        .when_some(desc.filter(|s| !s.is_empty()), |d, s| {
            d.child(
                div()
                    .text_size(px(12.0))
                    .text_color(t.text_secondary)
                    .child(s),
            )
        })
        .into_any_element()
}

// ── Tables Renderers ────────────────────────────────────────────────────────

fn render_table(node: &ElementNode, _window: &mut Window, ctx: &RenderContext<'_>) -> AnyElement {
    render_table_inner(node, ctx, false)
}

fn render_editable_table(
    node: &ElementNode,
    _window: &mut Window,
    ctx: &RenderContext<'_>,
) -> AnyElement {
    render_table_inner(node, ctx, true)
}

fn render_table_inner(node: &ElementNode, ctx: &RenderContext<'_>, editable: bool) -> AnyElement {
    let t = ctx.theme;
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
    if editable {
        header_row = header_row.child(render_pill("Editable", "accent", ctx));
    }
    table = table.child(header_row);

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
                    || lower.contains("strong")
                    || lower.contains("ready")
                {
                    "success"
                } else if lower.contains("warn")
                    || lower.contains("degraded")
                    || lower.contains("pending")
                    || lower.contains("review")
                    || lower.contains("watch")
                {
                    "warning"
                } else if lower.contains("fail")
                    || lower.contains("crit")
                    || lower.contains("risk")
                    || lower.contains("blocked")
                    || lower.contains("urgent")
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

// ── Buttons & Data Display Renderers ────────────────────────────────────────

fn render_button(node: &ElementNode, _window: &mut Window, ctx: &RenderContext<'_>) -> AnyElement {
    let t = ctx.theme;
    let label = node.prop_str("label").unwrap_or_else(|| "Action".into());
    let variant = node
        .prop_str("variant")
        .unwrap_or_else(|| "secondary".into());
    let btn_type = node.prop_str("type").unwrap_or_default();
    let size = node.prop_str("size").unwrap_or_else(|| "md".into());

    let (px_x, px_y, text_sz) = match size.as_str() {
        "extra-small" => (8.0, 4.0, 11.0),
        "sm" | "small" => (10.0, 5.0, 12.0),
        "lg" | "large" => (16.0, 9.0, 14.0),
        _ => (13.0, 7.0, 13.0),
    };

    let (bg, hover_bg, fg, border) = if btn_type == "destructive" || variant == "danger" {
        (t.danger, t.danger, t.text_on_accent, t.danger)
    } else {
        match variant.as_str() {
            "primary" => (t.accent, t.accent_hover, t.text_on_accent, t.accent),
            "ghost" | "tertiary" => (t.bg_surface, t.bg_hover, t.text_primary, t.border),
            _ => (t.bg_elevated, t.bg_hover, t.text_primary, t.border_strong),
        }
    };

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
    d = if dir == "col" || dir == "column" {
        d.flex_col()
    } else {
        d.flex_row()
    };
    d = append_value_children(d, node.prop("buttons"), window, ctx, false);
    d.into_any_element()
}

fn render_icon_button(
    node: &ElementNode,
    _window: &mut Window,
    ctx: &RenderContext<'_>,
) -> AnyElement {
    let t = ctx.theme;
    let icon = node.prop_str("icon").unwrap_or_else(|| "sparkles".into());
    let name = node.prop_str("name").unwrap_or_else(|| icon.clone());
    let plan = node
        .prop_action("action")
        .cloned()
        .unwrap_or_else(|| ActionPlan {
            steps: vec![ActionStep::ToAssistant {
                message: name.clone(),
                context: None,
            }],
        });
    let on_action = ctx.callbacks.on_action.clone();
    let form_name = ctx.form_name.clone();

    div()
        .id(next_id("iconbtn"))
        .cursor_pointer()
        .w(px(30.0))
        .h(px(30.0))
        .rounded(px(7.0))
        .bg(t.bg_elevated)
        .border_1()
        .border_color(t.border_strong)
        .flex()
        .items_center()
        .justify_center()
        .text_size(px(13.0))
        .text_color(t.text_primary)
        .hover(|s| s.bg(t.bg_hover))
        .on_click(move |_, _, _| {
            (on_action)(name.clone(), form_name.clone(), plan.clone());
        })
        .child(icon_glyph(&icon))
        .into_any_element()
}

fn render_tag_block(
    node: &ElementNode,
    window: &mut Window,
    ctx: &RenderContext<'_>,
) -> AnyElement {
    let mut row = div().flex().flex_row().flex_wrap().w_full().gap(px(6.0));
    if let Some(tags) = node.prop_array("tags") {
        for tag in tags {
            match tag {
                Value::Element(el) => row = row.child(ctx.render_child(el, window)),
                other => row = row.child(render_pill(&other.to_display_string(), "neutral", ctx)),
            }
        }
    }
    row.into_any_element()
}

fn render_tag(node: &ElementNode, _window: &mut Window, ctx: &RenderContext<'_>) -> AnyElement {
    let text = node.prop_str("text").unwrap_or_default();
    let icon = node.prop_str("icon");
    let variant = node.prop_str("variant").unwrap_or_else(|| "neutral".into());
    let (fg, bg) = semantic_colors(&variant, ctx);
    let mut pill = div()
        .flex()
        .flex_row()
        .items_center()
        .gap(px(4.0))
        .px(px(8.0))
        .py(px(3.0))
        .rounded(px(999.0))
        .bg(bg)
        .text_size(px(11.5))
        .font_weight(FontWeight::MEDIUM)
        .text_color(fg);
    if let Some(ic) = icon
        && !ic.is_empty()
    {
        pill = pill.child(icon_glyph(&ic));
    }
    pill.child(text).into_any_element()
}

fn render_badge(node: &ElementNode, _window: &mut Window, ctx: &RenderContext<'_>) -> AnyElement {
    let label = node.prop_str("label").unwrap_or_default();
    let variant = node.prop_str("variant").unwrap_or_else(|| "neutral".into());
    render_pill(&label, &variant, ctx).into_any_element()
}

fn render_icon(node: &ElementNode, _window: &mut Window, ctx: &RenderContext<'_>) -> AnyElement {
    let name = node.prop_str("name").unwrap_or_else(|| "sparkles".into());
    let variant = node.prop_str("variant").unwrap_or_else(|| "accent".into());
    let (fg, _) = semantic_colors(&variant, ctx);
    div()
        .text_size(px(14.0))
        .text_color(fg)
        .child(icon_glyph(&name))
        .into_any_element()
}

fn render_entity_list(
    node: &ElementNode,
    window: &mut Window,
    ctx: &RenderContext<'_>,
) -> AnyElement {
    let t = ctx.theme;
    let mut container = div()
        .flex()
        .flex_col()
        .w_full()
        .rounded(px(8.0))
        .border_1()
        .border_color(t.border)
        .bg(t.bg_surface)
        .overflow_hidden();

    if let Some(items) = node.prop_array("items") {
        for (idx, item) in items.iter().enumerate() {
            let mut row = div()
                .flex()
                .flex_row()
                .w_full()
                .items_center()
                .justify_between()
                .px(px(12.0))
                .py(px(8.0))
                .when(idx > 0, |s| s.border_t_1().border_color(t.border));

            match item {
                Value::Object(map) => {
                    let k = map
                        .get("label")
                        .or_else(|| map.get("key"))
                        .map(Value::to_display_string)
                        .unwrap_or_default();
                    let v = map
                        .get("value")
                        .map(Value::to_display_string)
                        .unwrap_or_default();
                    row = row
                        .child(
                            div()
                                .text_size(px(12.5))
                                .text_color(t.text_secondary)
                                .child(k),
                        )
                        .child(
                            div()
                                .text_size(px(12.5))
                                .font_weight(FontWeight::MEDIUM)
                                .text_color(t.text_primary)
                                .child(v),
                        );
                }
                Value::Element(el) => {
                    row = row.child(ctx.render_child(el, window));
                }
                other => {
                    row = row.child(
                        div()
                            .text_size(px(12.5))
                            .text_color(t.text_primary)
                            .child(other.to_display_string()),
                    );
                }
            }
            container = container.child(row);
        }
    }
    container.into_any_element()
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
            Value::Element(el) => row = row.child(ctx.render_child(el, window)),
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

    if let Some(var) = &variant
        && matches!(
            var.as_str(),
            "success" | "warning" | "danger" | "info" | "neutral" | "accent"
        )
    {
        let (dot_color, _) = semantic_colors(var, ctx);
        row = row.child(div().w(px(7.0)).h(px(7.0)).rounded(px(999.0)).bg(dot_color));
    }

    row = row.child(left);

    if let Some(trailing) = node.prop("trailing") {
        match trailing {
            Value::Element(el) => row = row.child(ctx.render_child(el, window)),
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

    if let Some(plan) = node.prop_action("action").cloned() {
        let on_action = ctx.callbacks.on_action.clone();
        let label = variant
            .filter(|v| {
                !matches!(
                    v.as_str(),
                    "success" | "warning" | "danger" | "info" | "neutral"
                )
            })
            .unwrap_or_else(|| "Open".into());
        let trigger = label.clone();
        let form_name = ctx.form_name.clone();
        row = row.child(
            div()
                .id(next_id("li-act"))
                .cursor_pointer()
                .px(px(9.0))
                .py(px(4.0))
                .rounded(px(6.0))
                .bg(t.bg_elevated)
                .border_1()
                .border_color(t.border_strong)
                .text_size(px(11.5))
                .font_weight(FontWeight::MEDIUM)
                .text_color(t.text_primary)
                .hover(|s| s.bg(t.bg_hover))
                .on_click(move |_, _, _| {
                    (on_action)(trigger.clone(), form_name.clone(), plan.clone());
                })
                .child(label),
        );
    }

    row.into_any_element()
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

use gpui::{AnyElement, FontWeight, Window, div, prelude::*, px};

use crate::components::primitives::{icon_glyph, render_pill, semantic_colors};
use crate::registry::{ComponentRegistry, ComponentSchema, PropSchema, RenderContext};
use crate::value::{ElementNode, Value, format_number};

pub fn register(reg: &mut ComponentRegistry) {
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

    // Ergonomic aliases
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
}

fn render_tag_block(
    node: &ElementNode,
    window: &mut Window,
    ctx: &RenderContext<'_>,
) -> AnyElement {
    let mut row = div().flex().flex_row().flex_wrap().w_full().gap(px(6.0));
    if let Some(tags) = node.prop_array("tags") {
        for (slot, tag) in tags.iter().enumerate() {
            match tag {
                Value::Element(el) => row = row.child(ctx.render_child_at(el, slot, window)),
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
        .rounded(px(t.radius_md))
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
                    row = row.child(ctx.render_child_at(el, idx, window));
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
        .rounded(px(t.radius_lg))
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
        .rounded(px(t.radius_md))
        .border_1()
        .border_color(t.border)
        .bg(t.bg_surface)
        .overflow_hidden();

    let mut rendered_count = 0usize;
    for (slot, item) in items.iter().enumerate() {
        if item.is_null() {
            continue;
        }
        let mut row = div().w_full().min_w_0();
        if divided && rendered_count > 0 {
            row = row.border_t_1().border_color(t.border);
        }
        match item {
            Value::Element(el) => row = row.child(ctx.render_child_at(el, slot, window)),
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
            Value::Element(el) => row = row.child(ctx.render_child_at(el, 0, window)),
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
                        .font_family(t.font_mono)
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
                    "success" | "warning" | "danger" | "info" | "neutral" | "accent"
                )
            })
            .unwrap_or_else(|| "Open".into());
        let trigger = label.clone();
        let form_name = ctx.form_name.clone();
        row = row.child(
            div()
                .id(ctx.element_id("li-act", 0))
                .cursor_pointer()
                .px(px(9.0))
                .py(px(4.0))
                .rounded(px(t.radius_sm))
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

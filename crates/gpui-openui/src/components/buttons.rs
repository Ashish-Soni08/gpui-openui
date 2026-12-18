use gpui::{AnyElement, FontWeight, Window, div, prelude::*, px};

use crate::components::primitives::{append_value_children, icon_glyph};
use crate::registry::{ComponentRegistry, ComponentSchema, PropSchema, RenderContext};
use crate::value::{ActionPlan, ActionStep, ElementNode, Value};

pub fn register(reg: &mut ComponentRegistry) {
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
}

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
                lazy: None,
            }],
        });

    let on_action = ctx.callbacks.on_action.clone();
    let trigger_label = label.clone();
    let form_name = ctx.form_name.clone();

    div()
        .id(ctx.element_id("btn", 0))
        .cursor_pointer()
        .flex()
        .flex_row()
        .items_center()
        .justify_center()
        .px(px(px_x))
        .py(px(px_y))
        .rounded(px(t.radius_sm))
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
                lazy: None,
            }],
        });
    let on_action = ctx.callbacks.on_action.clone();
    let form_name = ctx.form_name.clone();

    div()
        .id(ctx.element_id("iconbtn", 0))
        .cursor_pointer()
        .w(px(30.0))
        .h(px(30.0))
        .rounded(px(t.radius_sm))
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

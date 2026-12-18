mod inputs;
mod selectors;
mod toggles;

use gpui::{AnyElement, FontWeight, Window, div, prelude::*, px};

use crate::components::{append_single_child, append_value_children};
use crate::registry::{ComponentRegistry, ComponentSchema, PropSchema, RenderContext};
use crate::validation::validate_field;
use crate::value::{ElementNode, Value};

/// Register all 19 standard OpenUI Form components
/// (plus backward-compatible `Checkbox` / `Switch` aliases).
pub fn register_form_components(reg: &mut ComponentRegistry) {
    reg.register_component(
        ComponentSchema::new(
            "Form",
            "Forms",
            "Scoped form container with fields and action buttons",
        )
        .prop(PropSchema::required("name", "string"))
        .prop(PropSchema::required("buttons", "Buttons | Element[]"))
        .prop(PropSchema::optional("fields", "FormControl[]")),
        render_form,
    );

    reg.register_component(
        ComponentSchema::new(
            "FormControl",
            "Forms",
            "Labeled form field wrapper with optional hint",
        )
        .prop(PropSchema::required("label", "string"))
        .prop(PropSchema::required("input", "Element"))
        .prop(PropSchema::optional("hint", "string")),
        render_form_control,
    );

    reg.register_component(
        ComponentSchema::new("Label", "Forms", "Form field text label")
            .prop(PropSchema::required("text", "string")),
        render_label,
    );

    inputs::register(reg);
    toggles::register(reg);
    selectors::register(reg);
}

fn render_form(node: &ElementNode, window: &mut Window, ctx: &RenderContext<'_>) -> AnyElement {
    let form_name = node.prop_str("name").unwrap_or_else(|| "form".into());
    let scoped = ctx.with_form(form_name);

    let mut d = div().flex().flex_col().w_full().min_w_0().gap(px(12.0));
    d = append_value_children(d, node.prop("fields"), window, &scoped, false);
    if let Some(buttons) = node.prop("buttons") {
        d = append_single_child(d, buttons, window, &scoped, false, 10_000);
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
        d = append_single_child(d, input, window, ctx, false, 0);
    }
    if let Some(h) = hint
        && !h.is_empty()
    {
        d = d.child(div().text_size(px(11.5)).text_color(t.text_muted).child(h));
    }
    d.into_any_element()
}

fn render_label(node: &ElementNode, _window: &mut Window, ctx: &RenderContext<'_>) -> AnyElement {
    div()
        .text_size(px(12.0))
        .font_weight(FontWeight::MEDIUM)
        .text_color(ctx.theme.text_secondary)
        .child(node.prop_str("text").unwrap_or_default())
        .into_any_element()
}

/// Check whether a form node's `rules` fail for `current_value`.
pub(crate) fn field_validation_error(node: &ElementNode, current_value: &Value) -> Option<String> {
    let rules = node.prop("rules")?;
    validate_field(&current_value.to_json(), &rules.to_json())
}

/// Evaluate optional OpenUI `rules` on a form control's current value and wrap the control
/// with inline validation error messages when any rules fail.
pub(crate) fn wrap_with_validation(
    control: AnyElement,
    node: &ElementNode,
    current_value: &Value,
    ctx: &RenderContext<'_>,
) -> AnyElement {
    wrap_with_validation_error(control, field_validation_error(node, current_value), ctx)
}

/// Wrap `control` with an inline validation error message when `err` is `Some(...)`,
/// allowing callers that already computed `field_validation_error` for border styling
/// to avoid running validation twice per frame.
pub(crate) fn wrap_with_validation_error(
    control: AnyElement,
    err: Option<String>,
    ctx: &RenderContext<'_>,
) -> AnyElement {
    let Some(err) = err else {
        return control;
    };

    let t = ctx.theme;
    div()
        .flex()
        .flex_col()
        .w_full()
        .gap(px(4.0))
        .child(control)
        .child(div().text_size(px(11.0)).text_color(t.danger).child(err))
        .into_any_element()
}

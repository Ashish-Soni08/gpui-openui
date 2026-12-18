use gpui::{AnyElement, FontWeight, Window, div, prelude::*, px};

use crate::forms::wrap_with_validation;
use crate::registry::{ComponentRegistry, ComponentSchema, PropSchema, RenderContext};
use crate::value::{ElementNode, Value, format_number};

pub fn register(reg: &mut ComponentRegistry) {
    reg.register_component(
        ComponentSchema::new(
            "Input",
            "Forms",
            "Single-line text input field with reactive `$binding`",
        )
        .prop(PropSchema::required("name", "string"))
        .prop(PropSchema::optional("placeholder", "string"))
        .prop(PropSchema::optional(
            "type",
            "\"text\" | \"email\" | \"password\" | \"number\" | \"url\"",
        ))
        .prop(PropSchema::optional("rules", "object"))
        .prop(PropSchema::optional("value", "string").reactive()),
        render_input,
    );

    reg.register_component(
        ComponentSchema::new(
            "TextArea",
            "Forms",
            "Multi-line text area input with reactive `$binding`",
        )
        .prop(PropSchema::required("name", "string"))
        .prop(PropSchema::optional("placeholder", "string"))
        .prop(PropSchema::optional("rows", "number").with_default(Value::Number(3.0)))
        .prop(PropSchema::optional("rules", "object"))
        .prop(PropSchema::optional("value", "string").reactive()),
        render_textarea,
    );

    reg.register_component(
        ComponentSchema::new(
            "DatePicker",
            "Forms",
            "Interactive date / date-range selector with `$binding`",
        )
        .prop(PropSchema::required("name", "string"))
        .prop(
            PropSchema::optional("mode", "\"single\" | \"range\"")
                .with_default(Value::String("single".into())),
        )
        .prop(PropSchema::optional("rules", "object"))
        .prop(PropSchema::optional("value", "string").reactive()),
        render_date_picker,
    );

    reg.register_component(
        ComponentSchema::new(
            "Slider",
            "Forms",
            "Interactive continuous or discrete numeric range slider",
        )
        .prop(PropSchema::required("name", "string"))
        .prop(PropSchema::required(
            "variant",
            "\"continuous\" | \"discrete\"",
        ))
        .prop(PropSchema::required("min", "number"))
        .prop(PropSchema::required("max", "number"))
        .prop(PropSchema::optional("step", "number"))
        .prop(PropSchema::optional("defaultValue", "number[]"))
        .prop(PropSchema::optional("label", "string"))
        .prop(PropSchema::optional("rules", "object"))
        .prop(PropSchema::optional("value", "number[]").reactive()),
        render_slider,
    );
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

    let on_field = ctx.callbacks.on_field_update.clone();
    let form_name = ctx.form_name.clone();
    let next_sample = if input_type == "number" {
        let cur = current_val.trim().parse::<i64>().unwrap_or(10);
        cur.saturating_add(5).to_string()
    } else if current_val.is_empty() && !placeholder.is_empty() {
        placeholder.clone()
    } else {
        current_val.clone()
    };

    let val_err = crate::forms::field_validation_error(node, &Value::String(current_val.clone()));
    let has_error = val_err.is_some();

    let el = div()
        .id(ctx.element_id("input", 0))
        .cursor_pointer()
        .flex()
        .flex_row()
        .w_full()
        .items_center()
        .justify_between()
        .px(px(11.0))
        .py(px(8.0))
        .rounded(px(t.radius_sm))
        .bg(t.bg_canvas)
        .border_1()
        .border_color(if has_error { t.danger } else { t.border_strong })
        .hover(|s| s.border_color(t.accent))
        .on_click(move |_ev, _window, _cx| {
            let val = Value::String(next_sample.clone());
            (on_field)(
                Some(binding_key.clone()),
                form_name.clone(),
                Some(name.clone()),
                val,
                "Input",
            );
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
                .font_family(t.font_mono)
                .text_color(t.text_muted)
                .child(input_type),
        )
        .into_any_element();

    crate::forms::wrap_with_validation_error(el, val_err, ctx)
}

fn render_textarea(
    node: &ElementNode,
    _window: &mut Window,
    ctx: &RenderContext<'_>,
) -> AnyElement {
    let t = ctx.theme;
    let name = node.prop_str("name").unwrap_or_else(|| "notes".into());
    let placeholder = node.prop_str("placeholder").unwrap_or_default();
    let rows = node
        .prop_f64("rows")
        .filter(|r| r.is_finite())
        .unwrap_or(3.0)
        .clamp(2.0, 10.0) as f32;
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
    } else {
        current_val.clone()
    };

    let on_field = ctx.callbacks.on_field_update.clone();
    let form_name = ctx.form_name.clone();
    let fill = if current_val.is_empty() {
        placeholder
    } else {
        current_val.clone()
    };

    let val_err = crate::forms::field_validation_error(node, &Value::String(current_val.clone()));
    let has_error = val_err.is_some();

    let el = div()
        .id(ctx.element_id("textarea", 0))
        .cursor_pointer()
        .w_full()
        .min_h(px(rows * 22.0 + 16.0))
        .p(px(10.0))
        .rounded(px(t.radius_sm))
        .bg(t.bg_canvas)
        .border_1()
        .border_color(if has_error { t.danger } else { t.border_strong })
        .hover(|s| s.border_color(t.accent))
        .text_size(px(12.5))
        .text_color(if current_val.is_empty() {
            t.text_muted
        } else {
            t.text_primary
        })
        .on_click(move |_ev, _window, _cx| {
            let val = Value::String(fill.clone());
            (on_field)(
                Some(binding_key.clone()),
                form_name.clone(),
                Some(name.clone()),
                val,
                "TextArea",
            );
        })
        .child(display)
        .into_any_element();

    crate::forms::wrap_with_validation_error(el, val_err, ctx)
}

fn render_date_picker(
    node: &ElementNode,
    _window: &mut Window,
    ctx: &RenderContext<'_>,
) -> AnyElement {
    let t = ctx.theme;
    let name = node.prop_str("name").unwrap_or_else(|| "date".into());
    let mode = node.prop_str("mode").unwrap_or_else(|| "single".into());
    let binding_key = node
        .prop_binding("value")
        .map(str::to_string)
        .unwrap_or_else(|| name.clone());

    let presets = if mode == "range" {
        [
            "2026-12-01 → 2026-12-07",
            "2026-12-01 → 2026-12-15",
            "2026-11-15 → 2026-12-15",
        ]
    } else {
        ["2026-12-15", "2026-12-20", "2026-12-31"]
    };

    let current = ctx
        .state_value(&binding_key)
        .and_then(Value::as_opt_string)
        .or_else(|| node.prop_str("value"))
        .unwrap_or_else(|| presets[0].to_string());

    let next_idx = presets
        .iter()
        .position(|p| *p == current)
        .map(|i| (i + 1) % presets.len())
        .unwrap_or(0);
    let next_val = presets[next_idx].to_string();

    let on_field = ctx.callbacks.on_field_update.clone();
    let form_name = ctx.form_name.clone();
    let val_err = crate::forms::field_validation_error(node, &Value::String(current.clone()));
    let has_error = val_err.is_some();

    let el = div()
        .id(ctx.element_id("date", 0))
        .cursor_pointer()
        .flex()
        .flex_row()
        .w_full()
        .items_center()
        .justify_between()
        .px(px(11.0))
        .py(px(8.0))
        .rounded(px(t.radius_sm))
        .bg(t.bg_canvas)
        .border_1()
        .border_color(if has_error { t.danger } else { t.border_strong })
        .hover(|s| s.border_color(t.accent))
        .on_click(move |_ev, _window, _cx| {
            let v = Value::String(next_val.clone());
            (on_field)(
                Some(binding_key.clone()),
                form_name.clone(),
                Some(name.clone()),
                v,
                "DatePicker",
            );
        })
        .child(
            div()
                .flex()
                .flex_row()
                .items_center()
                .gap(px(8.0))
                .child(div().text_size(px(12.5)).text_color(t.accent).child("◫"))
                .child(
                    div()
                        .font_family(t.font_mono)
                        .text_size(px(12.5))
                        .text_color(t.text_primary)
                        .child(current.clone()),
                ),
        )
        .child(
            div()
                .text_size(px(11.0))
                .text_color(t.text_muted)
                .child(mode),
        )
        .into_any_element();

    crate::forms::wrap_with_validation_error(el, val_err, ctx)
}

fn render_slider(node: &ElementNode, _window: &mut Window, ctx: &RenderContext<'_>) -> AnyElement {
    let t = ctx.theme;
    let name = node.prop_str("name").unwrap_or_else(|| "slider".into());
    let min = node
        .prop_f64("min")
        .filter(|v| v.is_finite())
        .unwrap_or(0.0);
    let raw_max = node
        .prop_f64("max")
        .filter(|v| v.is_finite())
        .unwrap_or(min + 100.0);
    let max = if raw_max > min { raw_max } else { min + 1.0 };
    let step_default = if (max - min).is_finite() {
        (max - min) / 10.0
    } else {
        (max * 0.5 - min * 0.5) * 0.2
    };
    let step = node
        .prop_f64("step")
        .filter(|v| v.is_finite() && *v > 0.0)
        .unwrap_or(step_default)
        .max(1e-6);
    let label = node.prop_str("label").unwrap_or_else(|| name.clone());
    let binding_key = node
        .prop_binding("value")
        .map(str::to_string)
        .unwrap_or_else(|| name.clone());

    let extract_num = |v: &Value| -> Option<f64> {
        match v.unwrap_binding() {
            Value::Array(a) => a.first().and_then(Value::as_f64),
            other => other.as_f64(),
        }
    };

    // Preserve scalar vs array shape of the bound state value so expressions like `$budget * 2`
    // keep working when the slider is adjusted.
    let state_or_prop = ctx
        .state_value(&binding_key)
        .or_else(|| node.prop("value"))
        .or_else(|| node.prop("defaultValue"));
    let is_scalar = matches!(
        state_or_prop.map(Value::unwrap_binding),
        Some(Value::Number(_))
    );

    let raw_current = ctx
        .state_value(&binding_key)
        .and_then(extract_num)
        .or_else(|| node.prop("value").and_then(extract_num))
        .or_else(|| node.prop("defaultValue").and_then(extract_num))
        .unwrap_or(min * 0.5 + max * 0.5);
    let current = if raw_current.is_finite() {
        raw_current.clamp(min, max)
    } else {
        min
    };

    let frac = crate::charts::geometry::normalize_unit(current, min, max) as f32;
    let dec_val = (current - step).clamp(min, max);
    let inc_val = (current + step).clamp(min, max);

    let wrap_val = move |n: f64| -> Value {
        if is_scalar {
            Value::Number(n)
        } else {
            Value::Array(vec![Value::Number(n)])
        }
    };

    let on_field_dec = ctx.callbacks.on_field_update.clone();
    let on_field_inc = ctx.callbacks.on_field_update.clone();
    let form_dec = ctx.form_name.clone();
    let form_inc = ctx.form_name.clone();
    let name_dec = name.clone();
    let name_inc = name;
    let key_dec = binding_key.clone();
    let key_inc = binding_key;
    let dec_wrapped = wrap_val(dec_val);
    let inc_wrapped = wrap_val(inc_val);
    let cur_wrapped = wrap_val(current);

    let el = div()
        .flex()
        .flex_col()
        .w_full()
        .gap(px(6.0))
        .child(
            div()
                .flex()
                .flex_row()
                .w_full()
                .items_center()
                .justify_between()
                .child(
                    div()
                        .text_size(px(12.5))
                        .text_color(t.text_secondary)
                        .child(label),
                )
                .child(
                    div()
                        .font_family(t.font_mono)
                        .text_size(px(12.0))
                        .font_weight(FontWeight::SEMIBOLD)
                        .text_color(t.text_primary)
                        .child(format_number(current)),
                ),
        )
        .child(
            div()
                .flex()
                .flex_row()
                .w_full()
                .items_center()
                .gap(px(8.0))
                .child(
                    div()
                        .id(ctx.element_id("sld-dec", 0))
                        .cursor_pointer()
                        .px(px(7.0))
                        .py(px(2.0))
                        .rounded(px(t.radius_sm))
                        .bg(t.bg_subtle)
                        .border_1()
                        .border_color(t.border_strong)
                        .text_size(px(12.0))
                        .text_color(t.text_primary)
                        .on_click(move |_, _, _| {
                            (on_field_dec)(
                                Some(key_dec.clone()),
                                form_dec.clone(),
                                Some(name_dec.clone()),
                                dec_wrapped.clone(),
                                "Slider",
                            );
                        })
                        .child("−"),
                )
                .child(
                    div()
                        .flex_1()
                        .h(px(7.0))
                        .rounded(px(999.0))
                        .bg(t.bg_subtle)
                        .overflow_hidden()
                        .child(div().h_full().w(gpui::relative(frac)).bg(t.accent)),
                )
                .child(
                    div()
                        .id(ctx.element_id("sld-inc", 1))
                        .cursor_pointer()
                        .px(px(7.0))
                        .py(px(2.0))
                        .rounded(px(t.radius_sm))
                        .bg(t.bg_subtle)
                        .border_1()
                        .border_color(t.border_strong)
                        .text_size(px(12.0))
                        .text_color(t.text_primary)
                        .on_click(move |_, _, _| {
                            (on_field_inc)(
                                Some(key_inc.clone()),
                                form_inc.clone(),
                                Some(name_inc.clone()),
                                inc_wrapped.clone(),
                                "Slider",
                            );
                        })
                        .child("+"),
                ),
        )
        .into_any_element();

    wrap_with_validation(el, node, &cur_wrapped, ctx)
}

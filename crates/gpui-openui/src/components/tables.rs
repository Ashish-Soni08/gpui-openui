use gpui::{AnyElement, FontWeight, Window, div, prelude::*, px};

use crate::components::primitives::{append_value_children, gap_px, render_pill};
use crate::registry::{ComponentRegistry, ComponentSchema, PropSchema, RenderContext};
use crate::value::{ElementNode, Value};

pub fn register(reg: &mut ComponentRegistry) {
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
}

fn render_col(node: &ElementNode, window: &mut Window, ctx: &RenderContext<'_>) -> AnyElement {
    let gap = gap_px(node.prop("second"), 10.0);
    let mut d = div().flex().flex_col().w_full().min_w_0().gap(px(gap));
    d = append_value_children(d, node.prop("first"), window, ctx, false);
    d.into_any_element()
}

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
        .rounded(px(t.radius_md))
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
                    .font_family(t.font_mono)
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

mod buttons;
mod content;
mod data_display;
mod layout;
pub(crate) mod primitives;
mod tables;

pub(crate) use primitives::{
    append_single_child, append_value_children, icon_glyph, render_pill, semantic_colors,
};
pub use primitives::{render_fallback_element, render_fallback_with_error};

use crate::cards::register_card_components;
use crate::charts::register_chart_components;
use crate::forms::register_form_components;
use crate::registry::ComponentRegistry;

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
    layout::register(reg);
    content::register(reg);
    tables::register(reg);
    buttons::register(reg);
    data_display::register(reg);
    register_chart_components(reg);
    register_form_components(reg);
    register_card_components(reg);
}

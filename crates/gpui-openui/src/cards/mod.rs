mod blocks;
mod content;

use crate::registry::ComponentRegistry;

/// Register all 17 standard OpenUI Card & CardBlock components.
pub fn register_card_components(reg: &mut ComponentRegistry) {
    blocks::register(reg);
    content::register(reg);
}

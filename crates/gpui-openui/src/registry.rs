use std::collections::HashMap;
use std::collections::hash_map::DefaultHasher;
use std::hash::{Hash, Hasher};
use std::sync::Arc;

use gpui::{AnyElement, ElementId, SharedString, Window};
use indexmap::IndexMap;

use crate::functions::FunctionRegistry;
use crate::theme::Theme;
use crate::value::{ActionPlan, ElementNode, Value};

/// Atomic field update callback: `(state_key, form_name, field_name, value, component_type)`.
pub type FieldUpdateCallback =
    Arc<dyn Fn(Option<String>, Option<String>, Option<String>, Value, &'static str) + Send + Sync>;

/// Host-provided action/state mutation dispatcher passed to component renderers.
#[derive(Clone)]
pub struct InteractionCallbacks {
    pub on_action: Arc<dyn Fn(String, Option<String>, ActionPlan) + Send + Sync>,
    pub on_state_change: Arc<dyn Fn(String, Value) + Send + Sync>,
    pub on_form_field: Arc<dyn Fn(Option<String>, String, Value) + Send + Sync>,
    pub on_field_update: FieldUpdateCallback,
}

/// Context passed into every native GPUI component renderer.
pub struct RenderContext<'a> {
    pub registry: &'a ComponentRegistry,
    pub theme: &'a Theme,
    pub state: &'a IndexMap<String, Value>,
    pub callbacks: &'a InteractionCallbacks,
    pub form_name: Option<String>,
    pub depth: usize,
    pub id_path: u64,
}

impl<'a> RenderContext<'a> {
    /// Derive a deterministic `ElementId` from the component tree path + local slot,
    /// preserving GPUI scroll, hover, and focus continuity across re-renders.
    pub fn element_id(&self, prefix: &str, local_slot: usize) -> ElementId {
        let mut h = DefaultHasher::new();
        self.id_path.hash(&mut h);
        prefix.hash(&mut h);
        local_slot.hash(&mut h);
        ElementId::Name(SharedString::from(format!(
            "oui-{prefix}-{:016x}",
            h.finish()
        )))
    }

    /// Derive a child `RenderContext` with a deterministic path hash for `(slot, node)`.
    pub fn child_context(&self, slot: usize, node: &ElementNode) -> RenderContext<'a> {
        let mut h = DefaultHasher::new();
        self.id_path.hash(&mut h);
        slot.hash(&mut h);
        node.component.hash(&mut h);
        if let Some(id) = &node.id {
            id.hash(&mut h);
        }
        RenderContext {
            registry: self.registry,
            theme: self.theme,
            state: self.state,
            callbacks: self.callbacks,
            form_name: self.form_name.clone(),
            depth: self.depth + 1,
            id_path: h.finish(),
        }
    }

    pub fn render_child(&self, node: &ElementNode, window: &mut Window) -> AnyElement {
        self.render_child_at(node, 0, window)
    }

    pub fn render_child_at(
        &self,
        node: &ElementNode,
        slot: usize,
        window: &mut Window,
    ) -> AnyElement {
        if self.depth > 32 {
            return crate::components::render_fallback_element(node, self);
        }
        let child_ctx = self.child_context(slot, node);
        self.registry.render_element(node, window, &child_ctx)
    }

    pub fn with_form(&self, form_name: String) -> RenderContext<'a> {
        let mut h = DefaultHasher::new();
        self.id_path.hash(&mut h);
        "form".hash(&mut h);
        form_name.hash(&mut h);
        RenderContext {
            registry: self.registry,
            theme: self.theme,
            state: self.state,
            callbacks: self.callbacks,
            form_name: Some(form_name),
            depth: self.depth + 1,
            id_path: h.finish(),
        }
    }

    pub fn state_value(&self, name: &str) -> Option<&Value> {
        self.state.get(name.trim_start_matches('$'))
    }
}

/// Custom native GPUI component renderer closure.
pub type ComponentRenderer =
    Arc<dyn Fn(&ElementNode, &mut Window, &RenderContext<'_>) -> AnyElement + Send + Sync>;

/// Typed prop definition used for positional-argument mapping and system prompt generation.
#[derive(Debug, Clone)]
pub struct PropSchema {
    pub name: String,
    pub ty: String,
    pub required: bool,
    pub reactive: bool,
    pub default: Option<Value>,
}

impl PropSchema {
    pub fn required(name: impl Into<String>, ty: impl Into<String>) -> Self {
        Self {
            name: name.into(),
            ty: ty.into(),
            required: true,
            reactive: false,
            default: None,
        }
    }

    pub fn optional(name: impl Into<String>, ty: impl Into<String>) -> Self {
        Self {
            name: name.into(),
            ty: ty.into(),
            required: false,
            reactive: false,
            default: None,
        }
    }

    pub fn with_default(mut self, val: Value) -> Self {
        self.default = Some(val);
        self
    }

    pub fn reactive(mut self) -> Self {
        self.reactive = true;
        self
    }
}

/// Schema describing a component in OpenUI Lang 1.0.
#[derive(Debug, Clone)]
pub struct ComponentSchema {
    pub name: String,
    pub description: String,
    pub group: String,
    pub props: Vec<PropSchema>,
}

impl ComponentSchema {
    pub fn new(
        name: impl Into<String>,
        group: impl Into<String>,
        description: impl Into<String>,
    ) -> Self {
        Self {
            name: name.into(),
            description: description.into(),
            group: group.into(),
            props: Vec::new(),
        }
    }

    pub fn prop(mut self, prop: PropSchema) -> Self {
        self.props.push(prop);
        self
    }

    /// Render the concise OpenUI Lang 1.0 positional signature for system prompts.
    pub fn signature(&self) -> String {
        let params: Vec<String> = self
            .props
            .iter()
            .map(|p| {
                let opt = if p.required { "" } else { "?" };
                let ty = if p.reactive {
                    format!("$binding<{}>", p.ty)
                } else {
                    p.ty.clone()
                };
                format!("{}{}: {}", p.name, opt, ty)
            })
            .collect();
        format!("{}({})", self.name, params.join(", "))
    }
}

/// Schema describing a custom host `@Action`.
#[derive(Debug, Clone)]
pub struct ActionSchema {
    pub name: String,
    pub description: String,
    pub params: Vec<PropSchema>,
}

impl ActionSchema {
    pub fn new(name: impl Into<String>, description: impl Into<String>) -> Self {
        Self {
            name: name.into(),
            description: description.into(),
            params: Vec::new(),
        }
    }

    pub fn param(mut self, prop: PropSchema) -> Self {
        self.params.push(prop);
        self
    }

    pub fn signature(&self) -> String {
        let params: Vec<String> = self
            .params
            .iter()
            .map(|p| {
                let opt = if p.required { "" } else { "?" };
                format!("{}{}: {}", p.name, opt, p.ty)
            })
            .collect();
        format!("@{}({})", self.name, params.join(", "))
    }
}

/// Options controlling `ComponentRegistry::generate_system_prompt`.
#[derive(Debug, Clone)]
pub struct PromptOptions {
    pub preamble: Option<String>,
    pub include_builtin_functions: bool,
    pub include_reactive_state: bool,
    pub include_tool_calls: bool,
    pub edit_mode: bool,
}

impl Default for PromptOptions {
    fn default() -> Self {
        Self {
            preamble: None,
            include_builtin_functions: true,
            include_reactive_state: true,
            include_tool_calls: false,
            edit_mode: false,
        }
    }
}

/// Extensible registry of OpenUI Lang 1.0 components, custom `@Functions`, and custom `@Actions`.
#[derive(Clone)]
pub struct ComponentRegistry {
    root_component: String,
    schemas: IndexMap<String, ComponentSchema>,
    renderers: HashMap<String, ComponentRenderer>,
    functions: FunctionRegistry,
    actions: IndexMap<String, ActionSchema>,
}

impl Default for ComponentRegistry {
    fn default() -> Self {
        Self::with_builtins()
    }
}

impl ComponentRegistry {
    /// Create an empty registry (for custom-only setups or conformance testing).
    pub fn empty(root_component: impl Into<String>) -> Self {
        Self {
            root_component: root_component.into(),
            schemas: IndexMap::new(),
            renderers: HashMap::new(),
            functions: FunctionRegistry::new(),
            actions: IndexMap::new(),
        }
    }

    /// Create a registry pre-populated with all 82 standard OpenUI components plus ergonomic aliases.
    pub fn with_builtins() -> Self {
        let mut reg = Self::empty("Stack");
        crate::components::register_builtin_components(&mut reg);
        reg
    }

    /// Create a registry containing strictly the 82 standard OpenUI components (and standard aliases),
    /// without optional GPU extras.
    pub fn with_standard_components() -> Self {
        Self::with_builtins()
    }

    /// Register the 4 optional GPU-native derived extra components (`Heatmap`, `Gauge`,
    /// `DiffBlock`, `Timeline`) into this registry.
    pub fn register_extras(&mut self) {
        crate::extras::register_extra_components(self);
    }

    pub fn root_component(&self) -> &str {
        &self.root_component
    }

    pub fn set_root_component(&mut self, name: impl Into<String>) {
        self.root_component = name.into();
    }

    /// Register or override a component schema and its native GPUI renderer.
    pub fn register_component<F>(&mut self, schema: ComponentSchema, renderer: F)
    where
        F: Fn(&ElementNode, &mut Window, &RenderContext<'_>) -> AnyElement + Send + Sync + 'static,
    {
        let name = schema.name.clone();
        self.schemas.insert(name.clone(), schema);
        self.renderers.insert(name, Arc::new(renderer));
    }

    /// Register a strongly-typed `#[derive(OpenUIComponent)]` component with automatic prop decoding.
    pub fn register_typed<T, F>(&mut self, renderer: F)
    where
        T: crate::derive::OpenUIComponentProps + 'static,
        F: Fn(T, &mut Window, &RenderContext<'_>) -> AnyElement + Send + Sync + 'static,
    {
        let schema = T::component_schema();
        self.register_component(
            schema,
            move |node, window, ctx| match T::from_element_node(node) {
                Ok(props) => renderer(props, window, ctx),
                Err(err) => crate::components::render_fallback_with_error(node, Some(&err), ctx),
            },
        );
    }

    /// Register a schema without a GPUI renderer (useful for headless parser/conformance tests).
    pub fn register_schema(&mut self, schema: ComponentSchema) {
        self.schemas.insert(schema.name.clone(), schema);
    }

    /// Register a custom synchronous pure `@Function`.
    pub fn register_function<F>(
        &mut self,
        name: impl Into<String>,
        signature: impl Into<String>,
        description: impl Into<String>,
        f: F,
    ) where
        F: Fn(&[Value]) -> Result<Value, String> + Send + Sync + 'static,
    {
        self.functions.register(name, signature, description, f);
    }

    /// Register a custom `@Action` dispatched to the host's `on_action` handler.
    pub fn register_action(&mut self, schema: ActionSchema) {
        self.actions.insert(schema.name.clone(), schema);
    }

    pub fn schema(&self, name: &str) -> Option<&ComponentSchema> {
        self.schemas.get(name)
    }

    pub fn action_schema(&self, name: &str) -> Option<&ActionSchema> {
        self.actions.get(name)
    }

    pub fn functions(&self) -> &FunctionRegistry {
        &self.functions
    }

    pub fn component_names(&self) -> Vec<&str> {
        self.schemas.keys().map(String::as_str).collect()
    }

    pub fn component_count(&self) -> usize {
        self.schemas.len()
    }

    pub fn has_renderer(&self, name: &str) -> bool {
        self.renderers.contains_key(name)
    }

    pub fn render_element(
        &self,
        node: &ElementNode,
        window: &mut Window,
        ctx: &RenderContext<'_>,
    ) -> AnyElement {
        if let Some(renderer) = self.renderers.get(&node.component) {
            renderer(node, window, ctx)
        } else {
            crate::components::render_fallback_element(node, ctx)
        }
    }

    /// Generate a complete OpenUI Lang 1.0 system prompt documenting all registered components,
    /// built-in and custom `@Functions`, `@Actions`, and reactive `$state` syntax.
    pub fn generate_system_prompt(&self, opts: &PromptOptions) -> String {
        let mut out = String::new();
        if let Some(pre) = &opts.preamble {
            out.push_str(pre);
            out.push_str("\n\n");
        } else {
            out.push_str(
                "You generate interactive native desktop UI using OpenUI Lang 1.0.\n\
                 Output ONLY valid OpenUI Lang 1.0 assignment statements, one per line, starting with `root = Stack([...])`.\n\n",
            );
        }

        out.push_str("## Syntax Rules\n");
        out.push_str("- One statement per line: `identifier = Expression`\n");
        out.push_str(&format!(
            "- Entry point: `root = {}(...)` at the top so the UI streams progressively top-down.\n",
            self.root_component
        ));
        out.push_str("- Arguments are strictly positional (no named kwargs). Pass `null` to skip an optional argument.\n");
        out.push_str("- Forward references are allowed: reference child identifiers in `root` before defining them below.\n");
        out.push_str(
            "- Emit raw OpenUI Lang statements directly (no markdown prose around them).\n\n",
        );

        if opts.include_reactive_state {
            out.push_str("## Reactive State & Actions\n");
            out.push_str("- Declare reactive variables with `$name = defaultValue` (e.g. `$range = \"30d\"`).\n");
            out.push_str("- Bind `$var` to interactive inputs (`Input`, `Checkbox`, `Switch`, `Select`, `Tabs`).\n");
            out.push_str("- Single action: `@ToAssistant(\"msg\", context?)`, `@OpenUrl(\"https://...\")`, `@Set($var, value)`, `@Reset($a, $b)`.\n");
            out.push_str("- Multiple actions in order: `Action([@Set($x, 1), @ToAssistant(\"Updated\")])`.\n");
            out.push_str("- Conditional UI: `detail = $expanded ? Card([...]) : null`.\n\n");
        }

        if opts.include_tool_calls {
            out.push_str("## Queries & Mutations\n");
            out.push_str("- `data = Query(\"tool_name\", {arg: $var}, {rows: []}, 30)`\n");
            out.push_str("- `save = Mutation(\"tool_name\", {title: $title})` triggered via `@Run(save)`.\n\n");
        }

        if opts.edit_mode {
            out.push_str("## Incremental Editing\n");
            out.push_str(
                "- Output only changed statements; assign `stmt = null` to delete a statement.\n\n",
            );
        }

        if opts.include_builtin_functions {
            out.push_str("## Built-in Functions (`@` prefix required)\n");
            out.push_str("- Aggregation: `@Count(arr)`, `@Sum(nums)`, `@Avg(nums)`, `@Min(nums)`, `@Max(nums)`, `@First(arr)`, `@Last(arr)`\n");
            out.push_str("- Collections: `@Filter(arr, field, op, val)` (ops: `==`, `!=`, `>`, `<`, `>=`, `<=`, `contains`), `@Sort(arr, field, \"asc\"|\"desc\")`, `@Each(arr, \"item\", Template)`\n");
            out.push_str("- Math & Formatting: `@Round(n, decimals?)`, `@Abs(n)`, `@Floor(n)`, `@Ceil(n)`, `@Format(val, \"currency\"|\"percent\"|\"compact\"|\"number\")`, `@If(cond, a, b)`\n");
            for f in self.functions.custom_defs() {
                out.push_str(&format!("- `{}` — {}\n", f.signature, f.description));
            }
            out.push('\n');
        }

        if !self.actions.is_empty() {
            out.push_str("## Custom Actions\n");
            for a in self.actions.values() {
                out.push_str(&format!("- `{}` — {}\n", a.signature(), a.description));
            }
            out.push('\n');
        }

        out.push_str("## Available Components\n");
        let mut grouped: IndexMap<&str, Vec<&ComponentSchema>> = IndexMap::new();
        for schema in self.schemas.values() {
            grouped
                .entry(schema.group.as_str())
                .or_default()
                .push(schema);
        }
        for (group, items) in grouped {
            out.push_str(&format!("### {group}\n"));
            for item in items {
                out.push_str(&format!(
                    "- `{}` — {}\n",
                    item.signature(),
                    item.description
                ));
            }
            out.push('\n');
        }

        out
    }
}

use proc_macro::TokenStream;
use quote::quote;
use syn::{
    Attribute, Data, DeriveInput, Expr, Fields, Lit, Meta, Token, parse::Parser, parse_macro_input,
    punctuated::Punctuated,
};

/// Derive OpenUI string-choice metadata and typed decoding for a unit enum.
///
/// Supports `#[openui(rename = "...")]` on individual variants.
#[proc_macro_derive(OpenUIChoice, attributes(openui))]
pub fn derive_openui_choice(input: TokenStream) -> TokenStream {
    let input = parse_macro_input!(input as DeriveInput);
    let enum_ident = input.ident;

    let Data::Enum(data_enum) = input.data else {
        return syn::Error::new_spanned(
            enum_ident,
            "#[derive(OpenUIChoice)] can only be applied to enums",
        )
        .to_compile_error()
        .into();
    };

    let mut labels: Vec<String> = Vec::new();
    let mut match_arms = Vec::new();

    for variant in data_enum.variants {
        if !matches!(variant.fields, Fields::Unit) {
            return syn::Error::new_spanned(
                variant,
                "#[derive(OpenUIChoice)] only supports unit enum variants",
            )
            .to_compile_error()
            .into();
        }
        let v_ident = variant.ident;
        let label =
            extract_rename(&variant.attrs).unwrap_or_else(|| to_kebab_case(&v_ident.to_string()));
        labels.push(label.clone());
        match_arms.push(quote! {
            #label => Ok(Self::#v_ident),
        });
    }

    let choices_list = labels.iter().map(|s| quote! { #s });
    let expected_msg = labels.join(", ");

    let expanded = quote! {
        impl ::gpui_openui::OpenUIChoice for #enum_ident {
            fn openui_choices() -> &'static [&'static str] {
                &[#(#choices_list),*]
            }

            fn from_openui_value(value: &::gpui_openui::Value) -> ::std::result::Result<Self, ::std::string::String> {
                let raw = value
                    .as_opt_string()
                    .ok_or_else(|| format!("expected choice string (one of: {})", #expected_msg))?;
                match raw.as_str() {
                    #(#match_arms)*
                    other => Err(format!("invalid choice `{other}`; expected one of: {}", #expected_msg)),
                }
            }
        }

        impl ::gpui_openui::OpenUIFromValue for #enum_ident {
            fn openui_type_name() -> ::std::string::String {
                <Self as ::gpui_openui::OpenUIChoice>::openui_type_expr()
            }

            fn openui_prop_json_schema() -> ::gpui_openui::serde_json::Value {
                <Self as ::gpui_openui::OpenUIChoice>::openui_json_schema()
            }

            fn from_openui_value(value: ::std::option::Option<&::gpui_openui::Value>) -> ::std::result::Result<Self, ::std::string::String> {
                let v = value.ok_or_else(|| format!("missing required choice (one of: {})", #expected_msg))?;
                <Self as ::gpui_openui::OpenUIChoice>::from_openui_value(v)
            }
        }
    };

    TokenStream::from(expanded)
}

/// Derive `OpenUIComponentProps` for a struct, generating:
/// - Ordered positional `ComponentSchema` (with doc comments as descriptions)
/// - Positional JSON Schema object (`$defs` compatible)
/// - Typed `from_element_node(&ElementNode)` decoder with defaults and optional field handling
///
/// Supported attributes:
/// - Struct-level: `#[openui(name = "CustomName", group = "MyGroup")]`
/// - Field-level: `#[openui(rename = "propName", reactive, default = expr)]`
#[proc_macro_derive(OpenUIComponent, attributes(openui))]
pub fn derive_openui_component(input: TokenStream) -> TokenStream {
    let input = parse_macro_input!(input as DeriveInput);
    let struct_ident = input.ident;
    let struct_doc = extract_doc(&input.attrs);
    let struct_meta = parse_openui_attrs(&input.attrs);

    let comp_name = struct_meta.name.unwrap_or_else(|| struct_ident.to_string());
    let comp_group = struct_meta.group.unwrap_or_else(|| "Custom".to_string());

    let Data::Struct(data_struct) = input.data else {
        return syn::Error::new_spanned(
            struct_ident,
            "#[derive(OpenUIComponent)] can only be applied to structs",
        )
        .to_compile_error()
        .into();
    };

    let Fields::Named(named) = data_struct.fields else {
        return syn::Error::new_spanned(
            struct_ident,
            "#[derive(OpenUIComponent)] requires a struct with named fields",
        )
        .to_compile_error()
        .into();
    };

    let mut prop_builders = Vec::new();
    let mut json_prop_inserts = Vec::new();
    let mut required_pushes = Vec::new();
    let mut field_decoders = Vec::new();

    for field in named.named {
        let f_ident = field.ident.expect("named field");
        let f_ty = field.ty;
        let f_doc = extract_doc(&field.attrs);
        let f_meta = parse_openui_attrs(&field.attrs);
        let prop_name = f_meta.rename.unwrap_or_else(|| f_ident.to_string());
        let is_reactive = f_meta.reactive;
        let has_default = f_meta.default.is_some();

        let reactive_chain = if is_reactive {
            quote! { .reactive() }
        } else {
            quote! {}
        };

        prop_builders.push(quote! {
            let __optional = <#f_ty as ::gpui_openui::OpenUIFromValue>::is_openui_optional() || #has_default;
            let __ty_name = <#f_ty as ::gpui_openui::OpenUIFromValue>::openui_type_name();
            let __ps = if __optional {
                ::gpui_openui::PropSchema::optional(#prop_name, __ty_name)
            } else {
                ::gpui_openui::PropSchema::required(#prop_name, __ty_name)
            }#reactive_chain;
            __schema = __schema.prop(__ps);
        });

        let desc_insert = if f_doc.is_empty() {
            quote! {}
        } else {
            quote! {
                if let ::gpui_openui::serde_json::Value::Object(ref mut m) = __p_json {
                    m.insert("description".into(), ::gpui_openui::serde_json::Value::String(#f_doc.into()));
                }
            }
        };

        json_prop_inserts.push(quote! {
            let mut __p_json = <#f_ty as ::gpui_openui::OpenUIFromValue>::openui_prop_json_schema();
            #desc_insert
            __props_map.insert(#prop_name.to_string(), __p_json);
        });

        required_pushes.push(quote! {
            if !(<#f_ty as ::gpui_openui::OpenUIFromValue>::is_openui_optional() || #has_default) {
                __required.push(::gpui_openui::serde_json::Value::String(#prop_name.to_string()));
            }
        });

        if let Some(default_expr) = f_meta.default {
            field_decoders.push(quote! {
                #f_ident: match node.prop(#prop_name) {
                    ::std::option::Option::None | ::std::option::Option::Some(::gpui_openui::Value::Null) => (#default_expr).into(),
                    some_val => <#f_ty as ::gpui_openui::OpenUIFromValue>::from_openui_value(some_val)
                        .map_err(|e| format!("{}.{}: {e}", #comp_name, #prop_name))?,
                },
            });
        } else {
            field_decoders.push(quote! {
                #f_ident: <#f_ty as ::gpui_openui::OpenUIFromValue>::from_openui_value(node.prop(#prop_name))
                    .map_err(|e| format!("{}.{}: {e}", #comp_name, #prop_name))?,
            });
        }
    }

    let expanded = quote! {
        impl ::gpui_openui::OpenUIComponentProps for #struct_ident {
            fn component_name() -> &'static str {
                #comp_name
            }

            fn component_schema() -> ::gpui_openui::ComponentSchema {
                let mut __schema = ::gpui_openui::ComponentSchema::new(
                    #comp_name,
                    #comp_group,
                    #struct_doc,
                );
                #(#prop_builders)*
                __schema
            }

            fn component_json_schema() -> ::gpui_openui::serde_json::Value {
                let mut __props_map = ::gpui_openui::serde_json::Map::new();
                let mut __required: ::std::vec::Vec<::gpui_openui::serde_json::Value> = ::std::vec::Vec::new();
                #(#json_prop_inserts)*
                #(#required_pushes)*
                let mut __obj = ::gpui_openui::serde_json::Map::new();
                __obj.insert("type".into(), ::gpui_openui::serde_json::Value::String("object".into()));
                if !#struct_doc.is_empty() {
                    __obj.insert("description".into(), ::gpui_openui::serde_json::Value::String(#struct_doc.into()));
                }
                __obj.insert("properties".into(), ::gpui_openui::serde_json::Value::Object(__props_map));
                if !__required.is_empty() {
                    __obj.insert("required".into(), ::gpui_openui::serde_json::Value::Array(__required));
                }
                ::gpui_openui::serde_json::Value::Object(__obj)
            }

            fn from_element_node(node: &::gpui_openui::ElementNode) -> ::std::result::Result<Self, ::std::string::String> {
                Ok(Self {
                    #(#field_decoders)*
                })
            }
        }
    };

    TokenStream::from(expanded)
}

#[derive(Default)]
struct OpenUIAttr {
    name: Option<String>,
    group: Option<String>,
    rename: Option<String>,
    reactive: bool,
    default: Option<Expr>,
}

fn parse_openui_attrs(attrs: &[Attribute]) -> OpenUIAttr {
    let mut out = OpenUIAttr::default();
    for attr in attrs {
        if !attr.path().is_ident("openui") {
            continue;
        }
        let Meta::List(list) = &attr.meta else {
            continue;
        };
        let parser = Punctuated::<Meta, Token![,]>::parse_terminated;
        let Ok(metas) = parser.parse2(list.tokens.clone()) else {
            continue;
        };
        for meta in metas {
            match meta {
                Meta::Path(p) if p.is_ident("reactive") => out.reactive = true,
                Meta::NameValue(nv) => {
                    if nv.path.is_ident("name") {
                        out.name = expr_to_string(&nv.value);
                    } else if nv.path.is_ident("group") {
                        out.group = expr_to_string(&nv.value);
                    } else if nv.path.is_ident("rename") {
                        out.rename = expr_to_string(&nv.value);
                    } else if nv.path.is_ident("default") {
                        out.default = Some(nv.value);
                    }
                }
                _ => {}
            }
        }
    }
    out
}

fn extract_rename(attrs: &[Attribute]) -> Option<String> {
    parse_openui_attrs(attrs).rename
}

fn expr_to_string(expr: &Expr) -> Option<String> {
    if let Expr::Lit(lit) = expr
        && let Lit::Str(s) = &lit.lit
    {
        return Some(s.value());
    }
    None
}

fn extract_doc(attrs: &[Attribute]) -> String {
    let mut lines = Vec::new();
    for attr in attrs {
        if attr.path().is_ident("doc")
            && let Meta::NameValue(nv) = &attr.meta
            && let Some(s) = expr_to_string(&nv.value)
        {
            lines.push(s.trim().to_string());
        }
    }
    lines.join(" ")
}

fn to_kebab_case(s: &str) -> String {
    let mut out = String::new();
    for (i, ch) in s.chars().enumerate() {
        if ch.is_uppercase() {
            if i > 0 {
                out.push('-');
            }
            for lc in ch.to_lowercase() {
                out.push(lc);
            }
        } else {
            out.push(ch);
        }
    }
    out
}

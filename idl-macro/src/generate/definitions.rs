//! Generates IDL custom type and event definitions.

use super::{
    ident,
    token::{
        helper_ident, rust_type, rust_type_from_parent, token_from_parent_source, token_from_source,
    },
};
use crate::schema::{IdlDocument, IdlEvent, IdlField, IdlTypeDef, IdlVariant};
use convert_case::{Case, Casing};
use proc_macro2::{Ident, TokenStream};
use quote::{format_ident, quote};

/// Generates an event type, decoder, and inventory registration.
pub(super) fn generate_event(event: &IdlEvent, document: &IdlDocument) -> syn::Result<TokenStream> {
    let name = ident(&event.name);
    let decoder = format_ident!("__decode_event_{}", event.name.to_lowercase());
    let prefix_decoder = format_ident!("__decode_event_prefix_{}", event.name.to_lowercase());
    let app_name = &document.metadata.name;
    let event_name = &event.name;
    let type_tag = event.type_tag;
    let field_names = event
        .fields
        .iter()
        .map(|field| ident(field.name.as_deref().expect("validated named field")))
        .collect::<Vec<_>>();
    let fields = event
        .fields
        .iter()
        .map(generate_event_field)
        .collect::<syn::Result<Vec<_>>>()?;
    let token_fields = event_named_tokens(&event.fields, &field_names)?;
    Ok(quote! {
        #[derive(
            Debug,
            Clone,
            PartialEq,
            Eq,
            ::milon_idl_core::__private::serde::Serialize,
            ::milon_idl_core::__private::serde::Deserialize,
        )]
        #[serde(crate = "::milon_idl_core::__private::serde")]
        #[doc = concat!("Generated event type for `", #event_name, "`.")]
        pub struct #name {
            #(#fields),*
        }

        impl #name {
            /// Stable type tag used to identify this event on the wire.
            pub const TYPE_TAG: u64 = #type_tag;

            /// Decodes an event payload, including and validating its type tag.
            pub fn decode_event(bytes: &[u8]) -> ::milon_idl_core::Result<Self> {
                let (_type_tag, event) =
                    ::milon_idl_core::__private::postcard::from_bytes::<(u64, Self)>(bytes)?;
                Ok(event)
            }
        }

        fn #decoder(bytes: &[u8]) -> ::milon_idl_core::Result<::milon_idl_core::DecodedEvent> {
            let (actual_type_tag, event) =
                ::milon_idl_core::__private::postcard::from_bytes::<(u64, #name)>(bytes)?;
            if actual_type_tag != #name::TYPE_TAG {
                return Err(::milon_idl_core::Error::EventTypeTagMismatch {
                    expected: #name::TYPE_TAG,
                    actual: actual_type_tag,
                });
            }
            let #name { #(#field_names),* } = event;
            Ok(::milon_idl_core::DecodedEvent {
                app_name: #app_name,
                event_name: #event_name,
                type_tag: #name::TYPE_TAG,
                token: ::milon_idl_core::Token::Struct {
                    name: #event_name,
                    fields: vec![#(#token_fields),*],
                },
            })
        }

        fn #prefix_decoder(bytes: &[u8]) -> ::milon_idl_core::Result<(::milon_idl_core::DecodedEvent, &[u8])> {
            let (event, remaining) =
                ::milon_idl_core::__private::postcard::take_from_bytes::<#name>(bytes)?;
            let #name { #(#field_names),* } = event;
            Ok((::milon_idl_core::DecodedEvent {
                app_name: #app_name,
                event_name: #event_name,
                type_tag: #name::TYPE_TAG,
                token: ::milon_idl_core::Token::Struct {
                    name: #event_name,
                    fields: vec![#(#token_fields),*],
                },
            }, remaining))
        }

        ::milon_idl_core::__private::inventory::submit! {
            ::milon_idl_core::EventDecoder {
                type_tag: #name::TYPE_TAG,
                app_name: #app_name,
                event_name: #event_name,
                decode: #decoder,
            }
        }

        ::milon_idl_core::__private::inventory::submit! {
            ::milon_idl_core::EventPrefixDecoder {
                type_tag: #name::TYPE_TAG,
                event_name: #event_name,
                decode: #prefix_decoder,
            }
        }
    })
}

/// Generates a custom IDL type and optional legacy resource decoders.
pub(super) fn generate_type_def(
    type_def: &IdlTypeDef,
    document: &IdlDocument,
    use_legacy_resource_decoder: bool,
) -> syn::Result<TokenStream> {
    let name = ident(&type_def.name);
    let type_tag = type_def.type_tag;
    let resource_name = &type_def.name;
    let legacy_decoder = if use_legacy_resource_decoder {
        generate_legacy_resource_decoder(type_def, document)
    } else {
        TokenStream::new()
    };
    match type_def.kind.as_str() {
        "struct" => {
            let fields = type_def
                .fields
                .iter()
                .map(generate_named_field)
                .collect::<syn::Result<Vec<_>>>()?;
            Ok(quote! {
                #[derive(
                    Debug,
                    Clone,
                    PartialEq,
                    Eq,
                    ::milon_idl_core::__private::serde::Serialize,
                    ::milon_idl_core::__private::serde::Deserialize,
                )]
                #[serde(crate = "::milon_idl_core::__private::serde")]
                #[doc = concat!("Generated IDL type for `", #resource_name, "`.")]
                pub struct #name {
                    #(#fields),*
                }

                impl #name {
                    /// Stable type tag used to identify this type on the wire.
                    pub const TYPE_TAG: u64 = #type_tag;
                }

                #legacy_decoder
            })
        },
        "enum" => {
            let variants = type_def
                .variants
                .iter()
                .map(generate_enum_variant)
                .collect::<syn::Result<Vec<_>>>()?;
            Ok(quote! {
                #[derive(
                    Debug,
                    Clone,
                    PartialEq,
                    Eq,
                    ::milon_idl_core::__private::serde::Serialize,
                    ::milon_idl_core::__private::serde::Deserialize,
                )]
                #[serde(crate = "::milon_idl_core::__private::serde")]
                #[doc = concat!("Generated IDL enum for `", #resource_name, "`.")]
                pub enum #name {
                    #(#variants),*
                }

                impl #name {
                    /// Stable type tag used to identify this type on the wire.
                    pub const TYPE_TAG: u64 = #type_tag;
                }

                #legacy_decoder
            })
        },
        _ => unreachable!("validated IDL type kind"),
    }
}

fn generate_legacy_resource_decoder(type_def: &IdlTypeDef, document: &IdlDocument) -> TokenStream {
    let name = ident(&type_def.name);
    let decoder = format_ident!("__decode_resource_{}", type_def.name.to_lowercase());
    let prefix_decoder = format_ident!("__decode_resource_prefix_{}", type_def.name.to_lowercase());
    let token_helper = helper_ident(&type_def.name);
    let app_name = &document.metadata.name;
    let resource_name = &type_def.name;
    let type_tag = type_def.type_tag;
    quote! {
        fn #decoder(bytes: &[u8]) -> ::milon_idl_core::Result<::milon_idl_core::DecodedResource> {
            let value = ::milon_idl_core::__private::postcard::from_bytes::<#name>(bytes)?;
            Ok(::milon_idl_core::DecodedResource {
                name: #resource_name,
                type_tag: #type_tag,
                token: #token_helper(value),
            })
        }

        fn #prefix_decoder(bytes: &[u8]) -> ::milon_idl_core::Result<(::milon_idl_core::DecodedResource, &[u8])> {
            let (value, remaining) =
                ::milon_idl_core::__private::postcard::take_from_bytes::<#name>(bytes)?;
            Ok((::milon_idl_core::DecodedResource {
                name: #resource_name,
                type_tag: #type_tag,
                token: #token_helper(value),
            }, remaining))
        }

        ::milon_idl_core::__private::inventory::submit! {
            ::milon_idl_core::ResourceDecoder {
                type_tag: #name::TYPE_TAG,
                app_name: #app_name,
                resource_name: #resource_name,
                decode: #decoder,
            }
        }

        ::milon_idl_core::__private::inventory::submit! {
            ::milon_idl_core::ResourcePrefixDecoder {
                type_tag: #name::TYPE_TAG,
                resource_name: #resource_name,
                decode: #prefix_decoder,
            }
        }
    }
}

/// Generates decoders and registrations for a builtin resource type.
pub(super) fn generate_builtin_resource_decoder(type_def: &IdlTypeDef) -> syn::Result<TokenStream> {
    let identifier_suffix = builtin_identifier_suffix(&type_def.name);
    let decoder = format_ident!("__decode_builtin_resource_{identifier_suffix}");
    let prefix_decoder = format_ident!("__decode_builtin_resource_prefix_{identifier_suffix}");
    let resource_type = rust_type(&type_def.name)?;
    let token = token_from_source(&type_def.name, quote!(value))?;
    let resource_name = builtin_resource_name(&type_def.name);
    let type_tag = type_def.type_tag;

    Ok(quote! {
        fn #decoder(bytes: &[u8]) -> ::milon_idl_core::Result<::milon_idl_core::DecodedResource> {
            let value = ::milon_idl_core::__private::postcard::from_bytes::<#resource_type>(bytes)?;
            Ok(::milon_idl_core::DecodedResource {
                name: #resource_name,
                type_tag: #type_tag,
                token: #token,
            })
        }

        fn #prefix_decoder(bytes: &[u8]) -> ::milon_idl_core::Result<(::milon_idl_core::DecodedResource, &[u8])> {
            let (value, remaining) = ::milon_idl_core::__private::postcard::take_from_bytes::<#resource_type>(bytes)?;
            Ok((::milon_idl_core::DecodedResource {
                name: #resource_name,
                type_tag: #type_tag,
                token: #token,
            }, remaining))
        }

        ::milon_idl_core::__private::inventory::submit! {
            ::milon_idl_core::ResourceDecoder {
                type_tag: #type_tag,
                app_name: "builtin",
                resource_name: #resource_name,
                decode: #decoder,
            }
        }

        ::milon_idl_core::__private::inventory::submit! {
            ::milon_idl_core::ResourcePrefixDecoder {
                type_tag: #type_tag,
                resource_name: #resource_name,
                decode: #prefix_decoder,
            }
        }
    })
}

fn builtin_identifier_suffix(name: &str) -> String {
    name.chars()
        .map(|character| {
            if character.is_ascii_alphanumeric() {
                character
            } else {
                '_'
            }
        })
        .collect::<String>()
        .to_case(Case::Snake)
        .trim_matches('_')
        .to_owned()
}

pub(super) fn builtin_resource_name(name: &str) -> &str {
    match name {
        "Amount" | "Epoch" => "u64",
        "ValidatorIndex" => "u16",
        "HashValue" => "B256",
        "PoolId" | "ValidatorId" => "B256",
        _ => name,
    }
}

/// Generates a public Rust field declaration for a validated named IDL field.
pub(super) fn generate_named_field(field: &IdlField) -> syn::Result<TokenStream> {
    let name = ident(field.name.as_deref().expect("validated named field"));
    let ty = rust_type(&field.ty)?;
    Ok(quote!(pub #name: #ty))
}

fn generate_event_field(field: &IdlField) -> syn::Result<TokenStream> {
    let name = ident(field.name.as_deref().expect("validated named field"));
    let ty = rust_type_from_parent(&field.ty)?;
    Ok(quote!(pub #name: #ty))
}

pub(super) fn generate_token_helper(type_def: &IdlTypeDef) -> syn::Result<TokenStream> {
    let type_name = ident(&type_def.name);
    let helper = helper_ident(&type_def.name);
    let token = match type_def.kind.as_str() {
        "struct" => {
            let field_names = type_def
                .fields
                .iter()
                .map(|field| ident(field.name.as_deref().expect("validated named field")))
                .collect::<Vec<_>>();
            let fields = named_tokens(&type_def.fields, &field_names)?;
            let type_name_literal = &type_def.name;
            quote! {
                let #type_name { #(#field_names),* } = value;
                ::milon_idl_core::Token::Struct {
                    name: #type_name_literal,
                    fields: vec![#(#fields),*],
                }
            }
        },
        "enum" => {
            let arms = type_def
                .variants
                .iter()
                .enumerate()
                .map(|(index, variant)| generate_enum_token_arm(&type_name, index, variant))
                .collect::<syn::Result<Vec<_>>>()?;
            quote!(match value { #(#arms),* })
        },
        _ => unreachable!("validated IDL type kind"),
    };
    Ok(quote! {
        fn #helper(value: #type_name) -> ::milon_idl_core::Token {
            #token
        }
    })
}

fn generate_enum_token_arm(
    type_name: &Ident,
    discriminator: usize,
    variant: &IdlVariant,
) -> syn::Result<TokenStream> {
    let variant_name = ident(&variant.name);
    let type_name_literal = type_name.to_string();
    let variant_name_literal = &variant.name;
    let (pattern, fields) = match variant.kind.as_str() {
        "unit" => (
            quote!(#type_name::#variant_name),
            quote!(::milon_idl_core::EnumFields::Unit),
        ),
        "struct" => {
            let names = variant
                .fields
                .iter()
                .map(|field| ident(field.name.as_deref().expect("validated named field")))
                .collect::<Vec<_>>();
            let fields = named_tokens(&variant.fields, &names)?;
            (
                quote!(#type_name::#variant_name { #(#names),* }),
                quote!(::milon_idl_core::EnumFields::Struct(vec![#(#fields),*])),
            )
        },
        "tuple" => {
            let names = (0..variant.fields.len())
                .map(|index| format_ident!("field_{index}"))
                .collect::<Vec<_>>();
            let tokens = variant
                .fields
                .iter()
                .zip(&names)
                .map(|(field, name)| token_from_source(&field.ty, quote!(#name)))
                .collect::<syn::Result<Vec<_>>>()?;
            (
                quote!(#type_name::#variant_name(#(#names),*)),
                quote!(::milon_idl_core::EnumFields::Tuple(vec![#(#tokens),*])),
            )
        },
        _ => unreachable!("validated enum variant kind"),
    };
    let discriminator = u32::try_from(discriminator).expect("variant count validated by memory");
    Ok(quote! {
        #pattern => ::milon_idl_core::Token::Enum {
            name: #type_name_literal,
            variant: #variant_name_literal,
            discriminator: #discriminator,
            fields: #fields,
        }
    })
}

/// Generates dynamic token values for a sequence of named fields.
pub(super) fn named_tokens(fields: &[IdlField], names: &[Ident]) -> syn::Result<Vec<TokenStream>> {
    fields
        .iter()
        .zip(names)
        .map(|(field, name)| {
            let field_name = field.name.as_deref().expect("validated named field");
            let token = token_from_source(&field.ty, quote!(#name))?;
            Ok(quote! {
                ::milon_idl_core::NamedToken {
                    name: #field_name,
                    value: #token,
                }
            })
        })
        .collect()
}

fn event_named_tokens(fields: &[IdlField], names: &[Ident]) -> syn::Result<Vec<TokenStream>> {
    fields
        .iter()
        .zip(names)
        .map(|(field, name)| {
            let field_name = field.name.as_deref().expect("validated named field");
            let token = token_from_parent_source(&field.ty, quote!(#name))?;
            Ok(quote! {
                ::milon_idl_core::NamedToken {
                    name: #field_name,
                    value: #token,
                }
            })
        })
        .collect()
}

fn generate_enum_variant(variant: &IdlVariant) -> syn::Result<TokenStream> {
    let name = ident(&variant.name);
    match variant.kind.as_str() {
        "unit" => Ok(quote!(#name)),
        "struct" => {
            let fields = variant
                .fields
                .iter()
                .map(|field| {
                    let name = ident(field.name.as_deref().expect("validated named field"));
                    let ty = rust_type(&field.ty)?;
                    Ok(quote!(#name: #ty))
                })
                .collect::<syn::Result<Vec<_>>>()?;
            Ok(quote!(#name { #(#fields),* }))
        },
        "tuple" => {
            let fields = variant
                .fields
                .iter()
                .map(|field| rust_type(&field.ty))
                .collect::<syn::Result<Vec<_>>>()?;
            Ok(quote!(#name(#(#fields),*)))
        },
        _ => unreachable!("validated enum variant kind"),
    }
}

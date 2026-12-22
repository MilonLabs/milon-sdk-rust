//! Generates typed resources declared by an IDL document.

use super::{
    definitions::builtin_resource_name,
    ident,
    token::{rust_type_from_parent, token_from_parent_source},
};
use crate::schema::{IdlDocument, IdlResource};
use proc_macro2::TokenStream;
use quote::{format_ident, quote};
use std::collections::HashSet;

pub(super) fn generate_resources(document: &IdlDocument) -> syn::Result<TokenStream> {
    let (unique_resources, shared_tags) = resources_by_type_tag(&document.resources);
    let variants = document
        .resources
        .iter()
        .map(generate_variant)
        .collect::<syn::Result<Vec<_>>>()?;
    let decoded_arms = document
        .resources
        .iter()
        .map(generate_decoded_arm)
        .collect::<syn::Result<Vec<_>>>()?;
    let type_tag_arms = document.resources.iter().map(|resource| {
        let variant = resource_ident(resource);
        let type_tag = resource.type_tag;
        quote!(Self::#variant(_) => #type_tag)
    });
    let type_tag_body = if document.resources.is_empty() {
        quote!(unreachable!(
            "an empty resource enum cannot be instantiated"
        ))
    } else {
        quote!(match self { #(#type_tag_arms),* })
    };

    let decode_arms = unique_resources
        .iter()
        .map(|resource| generate_decode_arm(resource, false))
        .collect::<syn::Result<Vec<_>>>()?;
    let prefix_decode_arms = unique_resources
        .iter()
        .map(|resource| generate_decode_arm(resource, true))
        .collect::<syn::Result<Vec<_>>>()?;
    let registrations = generate_registrations(document, &unique_resources, &shared_tags);
    let tagged_resource_body = generate_tagged_resource_body(&unique_resources, &shared_tags);

    Ok(quote! {
        pub mod resources {
            #[derive(
                Debug,
                Clone,
                PartialEq,
                Eq,
                ::milon_idl_core::__private::serde::Serialize,
                ::milon_idl_core::__private::serde::Deserialize,
            )]
            #[serde(crate = "::milon_idl_core::__private::serde")]
            /// Generated resource payloads declared by this application's IDL.
            pub enum Resource {
                #(#variants),*
            }

            impl Resource {
                /// Decodes a complete resource payload selected by its type tag.
                /// A shared tag selects the first declared variant for that payload type.
                pub fn decode(type_tag: u64, bytes: &[u8]) -> ::milon_idl_core::Result<Self> {
                    if bytes.is_empty() {
                        return Err(::milon_idl_core::Error::ResourceIsEmpty);
                    }
                    match type_tag {
                        #(#decode_arms,)*
                        _ => Err(::milon_idl_core::Error::UnknownResourceTypeTag(type_tag)),
                    }
                }

                /// Decodes one resource and returns the unconsumed input suffix.
                pub fn decode_prefix(
                    type_tag: u64,
                    bytes: &[u8],
                ) -> ::milon_idl_core::Result<(Self, &[u8])> {
                    if bytes.is_empty() {
                        return Err(::milon_idl_core::Error::ResourceIsEmpty);
                    }
                    match type_tag {
                        #(#prefix_decode_arms,)*
                        _ => Err(::milon_idl_core::Error::UnknownResourceTypeTag(type_tag)),
                    }
                }

                /// Returns the wire type tag for this resource payload.
                pub fn type_tag(&self) -> u64 {
                    #type_tag_body
                }

                /// Converts this typed resource into the SDK's dynamic representation.
                pub fn into_decoded(self) -> ::milon_idl_core::DecodedResource {
                    match self {
                        #(#decoded_arms),*
                    }
                }
            }

            fn into_tagged_decoded(resource: Resource) -> ::milon_idl_core::DecodedResource {
                #tagged_resource_body
            }

            /// Decodes a complete resource by its tag, using the value type as the
            /// name when multiple resources share the tag.
            pub fn decode_resource(
                type_tag: u64,
                bytes: &[u8],
            ) -> ::milon_idl_core::Result<::milon_idl_core::DecodedResource> {
                Resource::decode(type_tag, bytes).map(into_tagged_decoded)
            }

            /// Decodes one dynamic resource and returns the unconsumed input suffix.
            pub fn decode_resource_prefix(
                type_tag: u64,
                bytes: &[u8],
            ) -> ::milon_idl_core::Result<(::milon_idl_core::DecodedResource, &[u8])> {
                let (resource, remaining) = Resource::decode_prefix(type_tag, bytes)?;
                Ok((into_tagged_decoded(resource), remaining))
            }

            #(#registrations)*
        }
    })
}

fn generate_tagged_resource_body(
    resources: &[&IdlResource],
    shared_tags: &HashSet<u64>,
) -> TokenStream {
    if shared_tags.is_empty() {
        return quote!(resource.into_decoded());
    }
    let shared_names = resources
        .iter()
        .filter(|resource| shared_tags.contains(&resource.type_tag))
        .map(|resource| {
            let tag = resource.type_tag;
            let name = builtin_resource_name(&resource.ty);
            quote!(#tag => #name)
        });
    quote! {
        let mut decoded = resource.into_decoded();
        decoded.name = match decoded.type_tag {
            #(#shared_names,)*
            _ => decoded.name,
        };
        decoded
    }
}

fn generate_registrations(
    document: &IdlDocument,
    resources: &[&IdlResource],
    shared_tags: &HashSet<u64>,
) -> Vec<TokenStream> {
    // A built-in tag identifies a value type across applications. Only its
    // built-in decoder should register globally, even when an app names a resource.
    let builtin_tags: HashSet<_> = document
        .types
        .iter()
        .filter(|type_def| type_def.kind == "builtin")
        .map(|type_def| type_def.type_tag)
        .collect();
    resources
        .iter()
        .filter(|resource| !builtin_tags.contains(&resource.type_tag))
        .enumerate()
        .map(|(index, resource)| {
            let name = if shared_tags.contains(&resource.type_tag) {
                builtin_resource_name(&resource.ty)
            } else {
                resource_name(resource)
            };
            generate_registration(index, resource, document, name)
        })
        .collect()
}

fn generate_variant(resource: &IdlResource) -> syn::Result<TokenStream> {
    let variant = resource_ident(resource);
    let payload = rust_type_from_parent(&resource.wire_type())?;
    Ok(quote!(#variant(#payload)))
}

fn generate_decode_arm(resource: &IdlResource, prefix: bool) -> syn::Result<TokenStream> {
    let variant = resource_ident(resource);
    let payload = rust_type_from_parent(&resource.wire_type())?;
    let type_tag = resource.type_tag;
    if prefix {
        return Ok(quote! {
            #type_tag => {
                let (value, remaining) =
                    ::milon_idl_core::__private::postcard::take_from_bytes::<#payload>(bytes)?;
                Ok((Self::#variant(value), remaining))
            }
        });
    }
    Ok(quote! {
        #type_tag => Ok(Self::#variant(
            ::milon_idl_core::__private::postcard::from_bytes::<#payload>(bytes)?,
        ))
    })
}

fn generate_decoded_arm(resource: &IdlResource) -> syn::Result<TokenStream> {
    let variant = resource_ident(resource);
    let name = resource_name(resource);
    let type_tag = resource.type_tag;
    let token = token_from_parent_source(&resource.wire_type(), quote!(value))?;
    Ok(quote! {
        Self::#variant(value) => ::milon_idl_core::DecodedResource {
            name: #name,
            type_tag: #type_tag,
            token: #token,
        }
    })
}

fn generate_registration(
    index: usize,
    resource: &IdlResource,
    document: &IdlDocument,
    resource_name: &str,
) -> TokenStream {
    let decoder = format_ident!("__decode_resource_{index}");
    let prefix_decoder = format_ident!("__decode_resource_prefix_{index}");
    let type_tag = resource.type_tag;
    let app_name = &document.metadata.name;
    quote! {
        fn #decoder(bytes: &[u8]) -> ::milon_idl_core::Result<::milon_idl_core::DecodedResource> {
            decode_resource(#type_tag, bytes)
        }

        fn #prefix_decoder(
            bytes: &[u8],
        ) -> ::milon_idl_core::Result<(::milon_idl_core::DecodedResource, &[u8])> {
            decode_resource_prefix(#type_tag, bytes)
        }

        ::milon_idl_core::__private::inventory::submit! {
            ::milon_idl_core::ResourceDecoder {
                type_tag: #type_tag,
                app_name: #app_name,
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
    }
}

fn resources_by_type_tag(resources: &[IdlResource]) -> (Vec<&IdlResource>, HashSet<u64>) {
    let mut seen = HashSet::with_capacity(resources.len());
    let mut unique = Vec::new();
    let mut shared = HashSet::new();
    for resource in resources {
        if seen.insert(resource.type_tag) {
            unique.push(resource);
        } else {
            shared.insert(resource.type_tag);
        }
    }
    (unique, shared)
}

fn resource_ident(resource: &IdlResource) -> syn::Ident {
    ident(resource_name(resource))
}

fn resource_name(resource: &IdlResource) -> &str {
    resource
        .name
        .strip_prefix('_')
        .expect("validated resource name")
}

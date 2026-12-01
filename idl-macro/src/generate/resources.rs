//! Generates typed resources declared by an IDL document.

use super::{
    ident,
    token::{rust_type_from_parent, token_from_parent_source},
};
use crate::schema::{IdlDocument, IdlResource};
use proc_macro2::TokenStream;
use quote::{format_ident, quote};
use std::collections::HashSet;

pub(super) fn generate_resources(document: &IdlDocument) -> syn::Result<TokenStream> {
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

    let unique_resources = unique_resources_by_type_tag(&document.resources);
    let decode_arms = unique_resources
        .iter()
        .map(|resource| generate_decode_arm(resource, false))
        .collect::<syn::Result<Vec<_>>>()?;
    let prefix_decode_arms = unique_resources
        .iter()
        .map(|resource| generate_decode_arm(resource, true))
        .collect::<syn::Result<Vec<_>>>()?;
    let registrations = unique_resources
        .iter()
        .enumerate()
        .map(|(index, resource)| generate_registration(index, resource, document))
        .collect::<Vec<_>>();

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

            /// Decodes a complete resource into its dynamic representation.
            pub fn decode_resource(
                type_tag: u64,
                bytes: &[u8],
            ) -> ::milon_idl_core::Result<::milon_idl_core::DecodedResource> {
                Resource::decode(type_tag, bytes).map(Resource::into_decoded)
            }

            /// Decodes one dynamic resource and returns the unconsumed input suffix.
            pub fn decode_resource_prefix(
                type_tag: u64,
                bytes: &[u8],
            ) -> ::milon_idl_core::Result<(::milon_idl_core::DecodedResource, &[u8])> {
                let (resource, remaining) = Resource::decode_prefix(type_tag, bytes)?;
                Ok((resource.into_decoded(), remaining))
            }

            #(#registrations)*
        }
    })
}

fn generate_variant(resource: &IdlResource) -> syn::Result<TokenStream> {
    let variant = resource_ident(resource);
    let payload = rust_type_from_parent(&resource.ty)?;
    Ok(quote!(#variant(#payload)))
}

fn generate_decode_arm(resource: &IdlResource, prefix: bool) -> syn::Result<TokenStream> {
    let variant = resource_ident(resource);
    let payload = rust_type_from_parent(&resource.ty)?;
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
    let token = token_from_parent_source(&resource.ty, quote!(value))?;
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
) -> TokenStream {
    let decoder = format_ident!("__decode_resource_{index}");
    let prefix_decoder = format_ident!("__decode_resource_prefix_{index}");
    let type_tag = resource.type_tag;
    let resource_name = resource_name(resource);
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

fn unique_resources_by_type_tag(resources: &[IdlResource]) -> Vec<&IdlResource> {
    let mut seen = HashSet::with_capacity(resources.len());
    resources
        .iter()
        .filter(|resource| seen.insert(resource.type_tag))
        .collect()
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

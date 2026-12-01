use proc_macro2::TokenStream;
use quote::quote;
use syn::{Data, DataStruct, DeriveInput, Error, Fields, Result, parse2};

/// Expands the `Tokenizable` derive into validated struct/token conversions.
pub fn expand(input: TokenStream) -> Result<TokenStream> {
    let input = parse2::<DeriveInput>(input)?;
    let name = input.ident;
    let fields = match input.data {
        Data::Struct(DataStruct {
            fields: Fields::Named(fields),
            ..
        }) => fields.named,
        Data::Struct(_) => {
            return Err(Error::new_spanned(
                name,
                "Tokenizable can only be derived for structs with named fields",
            ));
        },
        _ => {
            return Err(Error::new_spanned(
                name,
                "Tokenizable can only be derived for structs",
            ));
        },
    };
    if fields.is_empty() {
        return Err(Error::new_spanned(
            name,
            "Tokenizable requires at least one named field",
        ));
    }

    let field_names = fields
        .iter()
        .map(|field| field.ident.as_ref().expect("named field"))
        .collect::<Vec<_>>();
    let field_types = fields.iter().map(|field| &field.ty).collect::<Vec<_>>();
    let field_literals = field_names
        .iter()
        .map(|field_name| field_name.to_string())
        .collect::<Vec<_>>();
    let expected_fields = field_names.len();
    let struct_name = name.to_string();

    Ok(quote! {
        impl ::milon_idl_core::Tokenizable for #name {
            fn from_token(
                token: ::milon_idl_core::Token,
            ) -> ::core::result::Result<Self, ::milon_idl_core::InvalidOutputType> {
                let ::milon_idl_core::Token::Struct { name, fields } = token else {
                    return Err(::milon_idl_core::InvalidOutputType(format!(
                        "expected {} struct token",
                        #struct_name
                    )));
                };
                if name != #struct_name {
                    return Err(::milon_idl_core::InvalidOutputType(format!(
                        "expected {} struct, got {name}",
                        #struct_name
                    )));
                }
                let fields: [::milon_idl_core::NamedToken; #expected_fields] =
                    fields.try_into().map_err(|fields: ::std::vec::Vec<::milon_idl_core::NamedToken>| {
                        ::milon_idl_core::InvalidOutputType(format!(
                            "expected {} {} fields, got {}",
                            #expected_fields,
                            #struct_name,
                            fields.len()
                        ))
                    })?;
                let [#(#field_names),*] = fields;
                #(
                    if #field_names.name != #field_literals {
                        return Err(::milon_idl_core::InvalidOutputType(format!(
                            "expected field {}, got {}",
                            #field_literals,
                            #field_names.name,
                        )));
                    }
                )*
                Ok(Self {
                    #(#field_names: <#field_types as ::milon_idl_core::Tokenizable>::from_token(
                        #field_names.value,
                    )?,)*
                })
            }

            fn into_token(self) -> ::milon_idl_core::Token {
                ::milon_idl_core::Token::Struct {
                    name: #struct_name,
                    fields: ::std::vec![
                        #(::milon_idl_core::NamedToken {
                            name: #field_literals,
                            value: <#field_types as ::milon_idl_core::Tokenizable>::into_token(
                                self.#field_names,
                            ),
                        },)*
                    ],
                }
            }
        }
    })
}

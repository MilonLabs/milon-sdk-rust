//! Owned IDL token values.

use crate::Signer;
use milon_crypto::{Address, PublicKey, signature::Signature};
use milon_primitives::Bitmap64;
#[cfg(feature = "json")]
use serde::ser::SerializeStruct;
use std::fmt;

mod borrowed;
mod detokenize;

pub use borrowed::{EnumFieldsRef, NamedTokenRef, TokenRef};
pub use detokenize::{Detokenize, InvalidOutputType, Tokenizable};

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NamedToken {
    pub name: &'static str,
    pub value: Token,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum EnumFields {
    Unit,
    Tuple(Vec<Token>),
    Struct(Vec<NamedToken>),
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Token {
    /// Opaque value whose application-defined type is not known to this SDK.
    Unknown {
        raw_bytes: Vec<u8>,
        type_tag: u64,
    },
    Unit,
    Bool(bool),
    U8(u8),
    U16(u16),
    U32(u32),
    U64(u64),
    U128(u128),
    I8(i8),
    I16(i16),
    I32(i32),
    I64(i64),
    I128(i128),
    String(String),
    Address(Address),
    Signer(Signer),
    PublicKey(Box<PublicKey>),
    Signature(Box<Signature>),
    Bitmap64(Bitmap64),
    /// Variable-length byte payload.
    Bytes(milon_primitives::Bytes),
    /// Fixed-length byte payload with its length preserved by the value.
    ///
    /// The runtime token is type-erased because [`FixedBytes`] carries its
    /// length as a const generic parameter.
    FixedBytes(milon_primitives::Bytes),
    Vec(Vec<Token>),
    Array(Vec<Token>),
    Tuple(Vec<Token>),
    Option(Option<Box<Token>>),
    Map(Vec<(Token, Token)>),
    Struct {
        name: &'static str,
        fields: Vec<NamedToken>,
    },
    Enum {
        name: &'static str,
        variant: &'static str,
        discriminator: u32,
        fields: EnumFields,
    },
}

#[cfg(test)]
mod unknown_tests {
    use super::Token;

    #[test]
    fn unknown_token_preserves_type_tag_and_raw_bytes() {
        let token = Token::Unknown {
            raw_bytes: vec![1, 2, 3],
            type_tag: 0xBAD,
        };

        assert!(matches!(
            token,
            Token::Unknown { raw_bytes, type_tag }
                if raw_bytes == vec![1, 2, 3] && type_tag == 0xBAD
        ));
    }
}

impl fmt::Display for NamedToken {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        #[cfg(feature = "json")]
        {
            return write_json(self, formatter);
        }

        #[cfg(not(feature = "json"))]
        write!(formatter, "{self:?}")
    }
}

impl fmt::Display for EnumFields {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        #[cfg(feature = "json")]
        {
            return write_json(self, formatter);
        }

        #[cfg(not(feature = "json"))]
        write!(formatter, "{self:?}")
    }
}

impl fmt::Display for Token {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        #[cfg(feature = "json")]
        {
            return write_json(self, formatter);
        }

        #[cfg(not(feature = "json"))]
        write!(formatter, "{self:?}")
    }
}

#[cfg(feature = "json")]
fn write_json<T>(value: &T, formatter: &mut fmt::Formatter<'_>) -> fmt::Result
where
    T: serde::Serialize,
{
    let json = serde_json::to_string(value).map_err(|_| fmt::Error)?;
    formatter.write_str(&json)
}

#[cfg(feature = "json")]
impl serde::Serialize for NamedToken {
    fn serialize<S>(&self, serializer: S) -> Result<S::Ok, S::Error>
    where
        S: serde::Serializer,
    {
        let mut state = serializer.serialize_struct("NamedToken", 2)?;
        state.serialize_field("name", self.name)?;
        state.serialize_field("value", &self.value)?;
        state.end()
    }
}

#[cfg(feature = "json")]
impl serde::Serialize for EnumFields {
    fn serialize<S>(&self, serializer: S) -> Result<S::Ok, S::Error>
    where
        S: serde::Serializer,
    {
        match self {
            Self::Unit => serializer.serialize_unit(),
            Self::Tuple(tokens) => tokens.serialize(serializer),
            Self::Struct(fields) => fields.serialize(serializer),
        }
    }
}

#[cfg(feature = "json")]
impl serde::Serialize for Token {
    fn serialize<S>(&self, serializer: S) -> Result<S::Ok, S::Error>
    where
        S: serde::Serializer,
    {
        match self {
            Self::Unknown {
                raw_bytes,
                type_tag,
            } => {
                let mut state = serializer.serialize_struct("TokenUnknown", 2)?;
                state.serialize_field("type_tag", type_tag)?;
                state.serialize_field("raw_bytes", raw_bytes)?;
                state.end()
            },
            Self::Unit => serializer.serialize_unit(),
            Self::Bool(value) => serializer.serialize_bool(*value),
            Self::U8(value) => serializer.serialize_u8(*value),
            Self::U16(value) => serializer.serialize_u16(*value),
            Self::U32(value) => serializer.serialize_u32(*value),
            Self::U64(value) => serializer.serialize_u64(*value),
            Self::U128(value) => serializer.serialize_u128(*value),
            Self::I8(value) => serializer.serialize_i8(*value),
            Self::I16(value) => serializer.serialize_i16(*value),
            Self::I32(value) => serializer.serialize_i32(*value),
            Self::I64(value) => serializer.serialize_i64(*value),
            Self::I128(value) => serializer.serialize_i128(*value),
            Self::String(value) => serializer.serialize_str(value),
            Self::Address(value) => value.serialize(serializer),
            Self::Signer(value) => value.serialize(serializer),
            Self::PublicKey(value) => value.serialize(serializer),
            Self::Signature(value) => value.serialize(serializer),
            Self::Bitmap64(value) => value.serialize(serializer),
            Self::Bytes(value) | Self::FixedBytes(value) => value.serialize(serializer),
            Self::Vec(tokens) | Self::Array(tokens) | Self::Tuple(tokens) => {
                tokens.serialize(serializer)
            },
            Self::Option(token) => token.serialize(serializer),
            Self::Map(entries) => entries.serialize(serializer),
            Self::Struct { name, fields } => {
                let mut state = serializer.serialize_struct("TokenStruct", 2)?;
                state.serialize_field("method", name)?;
                state.serialize_field("fields", fields)?;
                state.end()
            },
            Self::Enum {
                name,
                variant,
                discriminator,
                fields,
            } => {
                let mut state = serializer.serialize_struct("TokenEnum", 4)?;
                state.serialize_field("enum", name)?;
                state.serialize_field("variant", variant)?;
                state.serialize_field("discriminator", discriminator)?;
                state.serialize_field("fields", fields)?;
                state.end()
            },
        }
    }
}

#[cfg(feature = "json")]
impl<'de> serde::Deserialize<'de> for Token {
    fn deserialize<D>(deserializer: D) -> Result<Self, D::Error>
    where
        D: serde::Deserializer<'de>,
    {
        let value = serde_json::Value::deserialize(deserializer)?;
        from_json_value(value).map_err(serde::de::Error::custom)
    }
}

#[cfg(feature = "json")]
fn from_json_value(value: serde_json::Value) -> Result<Token, String> {
    match value {
        serde_json::Value::Null => Ok(Token::Unit),
        serde_json::Value::Bool(value) => Ok(Token::Bool(value)),
        serde_json::Value::Number(value) => value
            .as_u64()
            .map(Token::U64)
            .or_else(|| value.as_i64().map(Token::I64))
            .ok_or_else(|| "JSON number is outside the supported token range".to_owned()),
        serde_json::Value::String(value) => Ok(Token::String(value)),
        serde_json::Value::Array(values) => {
            if values.len() == 1 {
                if let Some(token) = values[0]
                    .as_object()
                    .and_then(|instruction| instruction.get("token"))
                {
                    return from_json_value(token.clone());
                }
            }
            values
                .into_iter()
                .map(from_json_value)
                .collect::<Result<Vec<_>, _>>()
                .map(Token::Vec)
        },
        serde_json::Value::Object(mut fields) => {
            let method = fields
                .remove("method")
                .and_then(|value| value.as_str().map(str::to_owned))
                .ok_or_else(|| "token object is missing a string `method` field".to_owned())?;
            let fields = fields
                .remove("fields")
                .ok_or_else(|| "token object is missing a `fields` field".to_owned())?;
            let fields = fields
                .as_array()
                .ok_or_else(|| "token `fields` must be an array".to_owned())?
                .iter()
                .map(|field| {
                    let field = field
                        .as_object()
                        .ok_or_else(|| "token field must be an object".to_owned())?;
                    let name = field
                        .get("name")
                        .and_then(serde_json::Value::as_str)
                        .ok_or_else(|| "token field is missing a string `name`".to_owned())?;
                    let value = field
                        .get("value")
                        .cloned()
                        .ok_or_else(|| "token field is missing a `value`".to_owned())?;
                    Ok(NamedToken {
                        name: Box::leak(name.to_owned().into_boxed_str()),
                        value: from_json_value(value)?,
                    })
                })
                .collect::<Result<Vec<_>, String>>()?;
            Ok(Token::Struct {
                name: Box::leak(method.into_boxed_str()),
                fields,
            })
        },
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{AnySigner, B256, Bytes, FixedBytes, Signer};
    use milon_crypto::{Address, PublicKey, signature::Signature};
    use milon_primitives::Bitmap64;

    fn assert_token_round_trip<T>(value: T)
    where
        T: Clone + std::fmt::Debug + PartialEq + Tokenizable,
    {
        assert_eq!(T::from_token(value.clone().into_token()).unwrap(), value);
    }

    #[test]
    fn detokenize_normalizes_single_and_multiple_outputs() {
        assert_eq!(u64::from_tokens(vec![Token::U64(7)]).unwrap(), 7);
        assert_eq!(
            <(u8, String)>::from_tokens(vec![Token::U8(2), Token::String("milon".into())]).unwrap(),
            (2, "milon".into())
        );
        assert_eq!(<()>::from_tokens(vec![Token::U8(9)]).unwrap(), ());
    }

    #[test]
    fn scalar_tokenizable_round_trips_and_rejects_wrong_variant() {
        assert_eq!(i32::from_token(Token::I32(-4)).unwrap(), -4);
        assert_eq!(true.into_token(), Token::Bool(true));
        assert!(matches!(
            u16::from_token(Token::I16(4)),
            Err(InvalidOutputType(_))
        ));
    }

    #[test]
    fn scalar_and_crypto_tokens_round_trip() {
        assert_token_round_trip(true);
        assert_token_round_trip(1_u8);
        assert_token_round_trip(2_u16);
        assert_token_round_trip(3_u32);
        assert_token_round_trip(4_u64);
        assert_token_round_trip(5_u128);
        assert_token_round_trip(-1_i8);
        assert_token_round_trip(-2_i16);
        assert_token_round_trip(-3_i32);
        assert_token_round_trip(-4_i64);
        assert_token_round_trip(-5_i128);
        assert_token_round_trip("milon".to_owned());

        let address = Address::from_bytes(&[3_u8; 20]).unwrap();
        assert_token_round_trip(address);
        assert_token_round_trip(Signer::new(address));
        assert_token_round_trip(AnySigner::new(address));
        assert_token_round_trip(PublicKey::default());
        assert_token_round_trip(Signature::ED25519([5_u8; 64].into()));
        assert_token_round_trip(Bitmap64::from_raw(5));
        assert_token_round_trip(B256::from([6_u8; 32]));
    }

    #[test]
    fn byte_values_use_dedicated_token_variants() {
        let bytes = vec![1_u8, 2, 3];
        assert_eq!(
            Vec::<u8>::from_token(Token::Bytes(Bytes::from(bytes.clone()))).unwrap(),
            bytes
        );

        let fixed = FixedBytes::from([4_u8; 32]);
        assert_eq!(fixed.into_token(), Token::FixedBytes(vec![4_u8; 32].into()));
    }

    #[test]
    fn nested_containers_round_trip_without_shape_coercion() {
        type Value = Option<Vec<(u8, String)>>;
        let value = Some(vec![(1, "one".to_owned())]);

        assert_eq!(
            Value::from_token(value.clone().into_token()).unwrap(),
            value
        );
        assert_eq!(
            <[u16; 2]>::from_token(Token::Array(vec![Token::U16(3), Token::U16(5)])).unwrap(),
            [3, 5]
        );
        assert!(Vec::<u8>::from_token(Token::Array(vec![Token::U8(1)])).is_err());
        assert!(<[u8; 2]>::from_token(Token::Array(vec![Token::U8(1)])).is_err());
        assert!(<(u8, u8)>::from_token(Token::Tuple(vec![Token::U8(1)])).is_err());
    }

    #[test]
    fn map_consumes_entries_into_btree_map() {
        let token = Token::Map(vec![(Token::String("a".into()), Token::U64(3))]);

        assert_eq!(
            std::collections::BTreeMap::<String, u64>::from_token(token)
                .unwrap()
                .get("a"),
            Some(&3)
        );
    }

    #[test]
    fn containers_reject_mismatched_token_variants() {
        assert!(Option::<u8>::from_token(Token::U8(1)).is_err());
        assert!(Vec::<u8>::from_token(Token::Tuple(vec![Token::U8(1)])).is_err());
        assert!(<[u8; 1]>::from_token(Token::Vec(vec![Token::U8(1)])).is_err());
        assert!(std::collections::BTreeMap::<String, u8>::from_token(Token::Vec(vec![])).is_err());
        assert!(<(u8,)>::from_token(Token::Vec(vec![Token::U8(1)])).is_err());
    }

    #[test]
    fn borrowed_token_can_be_owned() {
        let borrowed = TokenRef::Struct {
            name: "Account",
            fields: vec![
                NamedTokenRef {
                    name: "name",
                    value: TokenRef::String("alice"),
                },
                NamedTokenRef {
                    name: "enabled",
                    value: TokenRef::Bool(true),
                },
            ],
        };

        assert_eq!(borrowed.into_owned(), Token::Struct {
            name: "Account",
            fields: vec![
                NamedToken {
                    name: "name",
                    value: Token::String("alice".to_owned()),
                },
                NamedToken {
                    name: "enabled",
                    value: Token::Bool(true),
                },
            ],
        });
    }

    #[test]
    fn borrowed_enum_tuple_can_be_owned_recursively() {
        let borrowed = TokenRef::Enum {
            name: "DemoMode",
            variant: "Weighted",
            discriminator: 2,
            fields: EnumFieldsRef::Tuple(vec![
                TokenRef::Map(vec![(TokenRef::String("gold"), TokenRef::U64(10))]),
                TokenRef::Option(Some(Box::new(TokenRef::String("note")))),
            ]),
        };

        assert_eq!(borrowed.into_owned(), Token::Enum {
            name: "DemoMode",
            variant: "Weighted",
            discriminator: 2,
            fields: EnumFields::Tuple(vec![
                Token::Map(vec![(Token::String("gold".to_owned()), Token::U64(10))]),
                Token::Option(Some(Box::new(Token::String("note".to_owned())))),
            ]),
        });
    }

    #[test]
    fn borrowed_enum_struct_and_empty_shapes_can_be_owned() {
        let borrowed = TokenRef::Enum {
            name: "DemoMode",
            variant: "Two",
            discriminator: 1,
            fields: EnumFieldsRef::Struct(vec![NamedTokenRef {
                name: "items",
                value: TokenRef::Array(vec![
                    TokenRef::Unit,
                    TokenRef::Option(None),
                    TokenRef::U128(42),
                ]),
            }]),
        };

        assert_eq!(borrowed.into_owned(), Token::Enum {
            name: "DemoMode",
            variant: "Two",
            discriminator: 1,
            fields: EnumFields::Struct(vec![NamedToken {
                name: "items",
                value: Token::Array(vec![Token::Unit, Token::Option(None), Token::U128(42)]),
            }]),
        });
    }

    #[test]
    fn borrowed_crypto_leaf_tokens_can_be_owned() {
        let address = Address::from_bytes(&[3u8; 20]).unwrap();
        let signer = Signer::new(address);
        let public_key = PublicKey::default();
        let signature = Signature::ED25519([5u8; 64].into());

        assert_eq!(
            TokenRef::Address(&address).into_owned(),
            Token::Address(address)
        );
        assert_eq!(
            TokenRef::Signer(&signer).into_owned(),
            Token::Signer(signer)
        );
        assert_eq!(
            TokenRef::PublicKey(&public_key).into_owned(),
            Token::PublicKey(Box::new(public_key))
        );
        assert_eq!(
            TokenRef::Signature(&signature).into_owned(),
            Token::Signature(Box::new(signature))
        );
        assert_eq!(
            TokenRef::Bitmap64(Bitmap64::from_raw(5)).into_owned(),
            Token::Bitmap64(Bitmap64::from_raw(5))
        );
    }

    #[test]
    fn borrowed_enum_unit_fields_can_be_owned() {
        let borrowed = TokenRef::Enum {
            name: "DemoMode",
            variant: "One",
            discriminator: 0,
            fields: EnumFieldsRef::Unit,
        };

        assert_eq!(borrowed.into_owned(), Token::Enum {
            name: "DemoMode",
            variant: "One",
            discriminator: 0,
            fields: EnumFields::Unit,
        });
    }

    #[cfg(not(feature = "json"))]
    #[test]
    fn token_display_supports_to_string_without_json_feature() {
        let token = Token::Struct {
            name: "Account",
            fields: vec![NamedToken {
                name: "enabled",
                value: Token::Bool(true),
            }],
        };

        assert_eq!(
            token.to_string(),
            "Struct { name: \"Account\", fields: [NamedToken { name: \"enabled\", value: Bool(true) }] }"
        );
    }

    #[cfg(feature = "json")]
    #[test]
    fn token_display_outputs_custom_json_with_json_feature() {
        let pool = Signer::new(Address::from_bytes(&[7u8; 20]).unwrap());
        let token = Token::Struct {
            name: "InitPool",
            fields: vec![
                NamedToken {
                    name: "pool",
                    value: Token::Signer(pool),
                },
                NamedToken {
                    name: "label",
                    value: Token::String("rpc framework event demo".to_owned()),
                },
            ],
        };

        assert_eq!(
            token.to_string(),
            format!(
                r#"{{"method":"InitPool","fields":[{{"name":"pool","value":{pool_json}}},{{"name":"label","value":"rpc framework event demo"}}]}}"#,
                pool_json = serde_json::to_string(&pool).unwrap()
            )
        );
        assert_eq!(serde_json::to_string(&token).unwrap(), token.to_string());
    }
}

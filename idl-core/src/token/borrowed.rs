//! Borrowed IDL token values.

use super::{EnumFields, NamedToken, Token};
use crate::Signer;
use milon_crypto::{Address, PublicKey, signature::Signature};
use milon_primitives::Bitmap64;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NamedTokenRef<'a> {
    pub name: &'static str,
    pub value: TokenRef<'a>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum EnumFieldsRef<'a> {
    Unit,
    Tuple(Vec<TokenRef<'a>>),
    Struct(Vec<NamedTokenRef<'a>>),
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum TokenRef<'a> {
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
    String(&'a str),
    Address(&'a Address),
    Signer(&'a Signer),
    PublicKey(&'a PublicKey),
    Signature(&'a Signature),
    Bitmap64(Bitmap64),
    Bytes(&'a [u8]),
    FixedBytes(&'a [u8]),
    Vec(Vec<TokenRef<'a>>),
    Array(Vec<TokenRef<'a>>),
    Tuple(Vec<TokenRef<'a>>),
    Option(Option<Box<TokenRef<'a>>>),
    Map(Vec<(TokenRef<'a>, TokenRef<'a>)>),
    Struct {
        name: &'static str,
        fields: Vec<NamedTokenRef<'a>>,
    },
    Enum {
        name: &'static str,
        variant: &'static str,
        discriminator: u32,
        fields: EnumFieldsRef<'a>,
    },
}

impl<'a> NamedTokenRef<'a> {
    #[inline]
    /// Converts this named borrowed token into an owned token recursively.
    ///
    /// String data and nested token containers are copied into owned storage;
    /// scalar values are copied directly.
    pub fn into_owned(self) -> NamedToken {
        NamedToken {
            name: self.name,
            value: self.value.into_owned(),
        }
    }
}

impl<'a> EnumFieldsRef<'a> {
    #[inline]
    /// Converts enum fields and every nested token into owned storage.
    ///
    /// The field shape and declaration order are preserved while borrowed
    /// strings and referenced crypto values are copied as needed.
    pub fn into_owned(self) -> EnumFields {
        match self {
            Self::Unit => EnumFields::Unit,
            Self::Tuple(tokens) => {
                EnumFields::Tuple(tokens.into_iter().map(TokenRef::into_owned).collect())
            },
            Self::Struct(fields) => {
                EnumFields::Struct(fields.into_iter().map(NamedTokenRef::into_owned).collect())
            },
        }
    }
}

impl<'a> TokenRef<'a> {
    /// Converts this borrowed token tree into an owned [`Token`] tree.
    ///
    /// This consumes the borrowed representation and recursively allocates or
    /// copies data that cannot be retained by the owned value.
    pub fn into_owned(self) -> Token {
        match self {
            Self::Unit => Token::Unit,
            Self::Bool(value) => Token::Bool(value),
            Self::U8(value) => Token::U8(value),
            Self::U16(value) => Token::U16(value),
            Self::U32(value) => Token::U32(value),
            Self::U64(value) => Token::U64(value),
            Self::U128(value) => Token::U128(value),
            Self::I8(value) => Token::I8(value),
            Self::I16(value) => Token::I16(value),
            Self::I32(value) => Token::I32(value),
            Self::I64(value) => Token::I64(value),
            Self::I128(value) => Token::I128(value),
            Self::String(value) => Token::String(value.to_owned()),
            Self::Address(value) => Token::Address(*value),
            Self::Signer(value) => Token::Signer(*value),
            Self::PublicKey(value) => Token::PublicKey(Box::new(*value)),
            Self::Signature(value) => Token::Signature(Box::new(value.clone())),
            Self::Bitmap64(value) => Token::Bitmap64(value),
            Self::Bytes(value) => Token::Bytes(value.to_vec()),
            Self::FixedBytes(value) => Token::FixedBytes(value.to_vec()),
            Self::Vec(tokens) => Token::Vec(tokens.into_iter().map(Self::into_owned).collect()),
            Self::Array(tokens) => Token::Array(tokens.into_iter().map(Self::into_owned).collect()),
            Self::Tuple(tokens) => Token::Tuple(tokens.into_iter().map(Self::into_owned).collect()),
            Self::Option(token) => Token::Option(token.map(|token| Box::new(token.into_owned()))),
            Self::Map(entries) => Token::Map(
                entries
                    .into_iter()
                    .map(|(key, value)| (key.into_owned(), value.into_owned()))
                    .collect(),
            ),
            Self::Struct { name, fields } => Token::Struct {
                name,
                fields: fields.into_iter().map(NamedTokenRef::into_owned).collect(),
            },
            Self::Enum {
                name,
                variant,
                discriminator,
                fields,
            } => Token::Enum {
                name,
                variant,
                discriminator,
                fields: fields.into_owned(),
            },
        }
    }
}

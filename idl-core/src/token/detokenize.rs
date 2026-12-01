//! Bidirectional conversions between IDL tokens and Rust values.

use super::Token;
use crate::{AnySigner, FixedBytes, Signer};
use arrayvec::ArrayVec;
use milon_crypto::{Address, PublicKey, signature::Signature};
use milon_primitives::Bitmap64;
use std::collections::BTreeMap;
use thiserror::Error;

/// A token output cannot be converted into the requested Rust type.
#[derive(Clone, Debug, Error)]
#[error("{0}")]
pub struct InvalidOutputType(pub String);

/// Converts ABI-style token outputs into a target value.
pub trait Detokenize: Sized {
    /// Builds a target value from decoded output tokens.
    ///
    /// A single output token is converted directly. Zero or multiple output
    /// tokens are represented as a tuple token, allowing method return values
    /// to preserve their ABI shape.
    ///
    /// # Errors
    ///
    /// Returns [`InvalidOutputType`] when the token shape or one of its nested
    /// values does not match the target type.
    fn from_tokens(tokens: Vec<Token>) -> Result<Self, InvalidOutputType>;
}

impl Detokenize for () {
    fn from_tokens(_: Vec<Token>) -> Result<Self, InvalidOutputType> {
        Ok(())
    }
}

impl<T: Tokenizable> Detokenize for T {
    fn from_tokens(mut tokens: Vec<Token>) -> Result<Self, InvalidOutputType> {
        let token = match tokens.len() {
            0 => Token::Tuple(tokens),
            1 => tokens.pop().ok_or_else(|| {
                InvalidOutputType("expected one output token, got none".to_owned())
            })?,
            _ => Token::Tuple(tokens),
        };
        Self::from_token(token)
    }
}

/// Converts a single Rust value to and from a [`Token`].
pub trait Tokenizable: Sized {
    /// Builds a value from one token with the matching ABI shape.
    ///
    /// Container implementations validate their variant and, where relevant,
    /// their length before converting nested values.
    ///
    /// # Errors
    ///
    /// Returns [`InvalidOutputType`] when the token variant, container length,
    /// or nested value type does not match `Self`.
    fn from_token(token: Token) -> Result<Self, InvalidOutputType>;

    /// Converts this Rust value into its ABI-compatible [`Token`] shape.
    ///
    /// Nested values are converted recursively and container ordering is
    /// preserved according to the implementation for the Rust type.
    fn into_token(self) -> Token;
}

impl Tokenizable for Token {
    fn from_token(token: Token) -> Result<Self, InvalidOutputType> {
        Ok(token)
    }

    fn into_token(self) -> Token {
        self
    }
}

macro_rules! impl_tokenizable_scalar {
	($(($rust:ty, $variant:ident)),+ $(,)?) => {
		$(
			impl Tokenizable for $rust {
				fn from_token(token: Token) -> Result<Self, InvalidOutputType> {
					match token {
						Token::$variant(value) => Ok(value),
						actual => Err(InvalidOutputType(format!(
							"expected {}, got {actual:?}",
							stringify!($rust),
						))),
					}
				}

				fn into_token(self) -> Token {
					Token::$variant(self)
				}
			}
		)+
	};
}

impl_tokenizable_scalar!(
    (bool, Bool),
    (u8, U8),
    (u16, U16),
    (u32, U32),
    (u64, U64),
    (u128, U128),
    (i8, I8),
    (i16, I16),
    (i32, I32),
    (i64, I64),
    (i128, I128),
    (String, String),
    (Address, Address),
    (Signer, Signer),
    (Bitmap64, Bitmap64),
);

impl Tokenizable for AnySigner {
    fn from_token(token: Token) -> Result<Self, InvalidOutputType> {
        match token {
            Token::Address(address) => Ok(Self::new(address)),
            actual => Err(InvalidOutputType(format!(
                "expected AnySigner address, got {actual:?}"
            ))),
        }
    }

    fn into_token(self) -> Token {
        Token::Address(self.into_address())
    }
}

impl<const LENGTH: usize> Tokenizable for FixedBytes<LENGTH> {
    fn from_token(token: Token) -> Result<Self, InvalidOutputType> {
        let Token::FixedBytes(bytes) = token else {
            return Err(InvalidOutputType(format!(
                "expected FixedBytes of length {LENGTH}"
            )));
        };
        let bytes: [u8; LENGTH] = bytes.try_into().map_err(|bytes: Vec<u8>| {
            InvalidOutputType(format!(
                "expected FixedBytes of length {LENGTH}, got {}",
                bytes.len()
            ))
        })?;
        Ok(Self::new(bytes))
    }

    fn into_token(self) -> Token {
        Token::FixedBytes(self.as_slice().to_vec())
    }
}

macro_rules! impl_tokenizable_boxed {
	($(($rust:ty, $variant:ident)),+ $(,)?) => {
		$(
			impl Tokenizable for $rust {
				fn from_token(token: Token) -> Result<Self, InvalidOutputType> {
					match token {
						Token::$variant(value) => Ok(*value),
						actual => Err(InvalidOutputType(format!(
							"expected {}, got {actual:?}",
							stringify!($rust),
						))),
					}
				}

				fn into_token(self) -> Token {
					Token::$variant(Box::new(self))
				}
			}
		)+
	};
}

impl_tokenizable_boxed!((PublicKey, PublicKey), (Signature, Signature),);

impl<T: Tokenizable> Tokenizable for Option<T> {
    fn from_token(token: Token) -> Result<Self, InvalidOutputType> {
        match token {
            Token::Option(None) => Ok(None),
            Token::Option(Some(value)) => T::from_token(*value).map(Some),
            actual => Err(InvalidOutputType(format!(
                "expected Option, got {actual:?}"
            ))),
        }
    }

    fn into_token(self) -> Token {
        Token::Option(self.map(|value| Box::new(value.into_token())))
    }
}

impl<T: Tokenizable> Tokenizable for Vec<T> {
    fn from_token(token: Token) -> Result<Self, InvalidOutputType> {
        match token {
            Token::Bytes(bytes) => bytes
                .into_iter()
                .map(|value| T::from_token(Token::U8(value)))
                .collect(),
            Token::Vec(tokens) => tokens.into_iter().map(T::from_token).collect(),
            actual => Err(InvalidOutputType(format!("expected Vec, got {actual:?}"))),
        }
    }

    fn into_token(self) -> Token {
        Token::Vec(self.into_iter().map(T::into_token).collect())
    }
}

impl<T: Tokenizable, const LENGTH: usize> Tokenizable for [T; LENGTH] {
    fn from_token(token: Token) -> Result<Self, InvalidOutputType> {
        let Token::Array(tokens) = token else {
            return Err(InvalidOutputType(format!(
                "expected Array of length {LENGTH}, got {token:?}"
            )));
        };
        if tokens.len() != LENGTH {
            return Err(InvalidOutputType(format!(
                "expected Array of length {LENGTH}, got {}",
                tokens.len(),
            )));
        }

        let mut values = ArrayVec::<T, LENGTH>::new();
        for token in tokens {
            values
                .try_push(T::from_token(token)?)
                .map_err(|_| InvalidOutputType("array capacity mismatch".to_owned()))?;
        }
        values
            .into_inner()
            .map_err(|_| InvalidOutputType("array conversion failed".to_owned()))
    }

    fn into_token(self) -> Token {
        Token::Array(self.into_iter().map(T::into_token).collect())
    }
}

impl<K: Tokenizable + Ord, V: Tokenizable> Tokenizable for BTreeMap<K, V> {
    fn from_token(token: Token) -> Result<Self, InvalidOutputType> {
        match token {
            Token::Map(entries) => entries
                .into_iter()
                .map(|(key, value)| Ok((K::from_token(key)?, V::from_token(value)?)))
                .collect(),
            actual => Err(InvalidOutputType(format!("expected Map, got {actual:?}"))),
        }
    }

    fn into_token(self) -> Token {
        Token::Map(
            self.into_iter()
                .map(|(key, value)| (key.into_token(), value.into_token()))
                .collect(),
        )
    }
}

macro_rules! impl_tokenizable_tuples {
	($($length:expr => ($($type_parameter:ident:$index:tt),+)),+ $(,)?) => {
		$(
			impl<$($type_parameter: Tokenizable),+> Tokenizable for ($($type_parameter,)+) {
				fn from_token(token: Token) -> Result<Self, InvalidOutputType> {
					match token {
						Token::Tuple(tokens) if tokens.len() == $length => {
							let mut tokens = tokens.into_iter();
							Ok(($(
								$type_parameter::from_token(next_tuple_token(&mut tokens, $length)?)?,
							)+))
						}
						actual => Err(InvalidOutputType(format!(
							"expected Tuple of length {}, got {actual:?}",
							$length,
						))),
					}
				}

				fn into_token(self) -> Token {
					Token::Tuple(vec![$(self.$index.into_token(),)+])
				}
			}
		)+
	};
}

fn next_tuple_token(
    tokens: &mut impl Iterator<Item = Token>,
    length: usize,
) -> Result<Token, InvalidOutputType> {
    tokens.next().ok_or_else(|| {
        InvalidOutputType(format!(
            "expected Tuple of length {length}, token ended early"
        ))
    })
}

impl_tokenizable_tuples!(
    1 => (A:0),
    2 => (A:0, B:1),
    3 => (A:0, B:1, C:2),
    4 => (A:0, B:1, C:2, D:3),
    5 => (A:0, B:1, C:2, D:3, E:4),
    6 => (A:0, B:1, C:2, D:3, E:4, F:5),
    7 => (A:0, B:1, C:2, D:3, E:4, F:5, G:6),
    8 => (A:0, B:1, C:2, D:3, E:4, F:5, G:6, H:7),
    9 => (A:0, B:1, C:2, D:3, E:4, F:5, G:6, H:7, I:8),
    10 => (A:0, B:1, C:2, D:3, E:4, F:5, G:6, H:7, I:8, J:9),
    11 => (A:0, B:1, C:2, D:3, E:4, F:5, G:6, H:7, I:8, J:9, K:10),
    12 => (A:0, B:1, C:2, D:3, E:4, F:5, G:6, H:7, I:8, J:9, K:10, L:11),
);

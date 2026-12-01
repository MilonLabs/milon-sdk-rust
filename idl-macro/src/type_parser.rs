//! Parses IDL type expressions with bounded recursive nesting.

/// Maximum nesting depth accepted for an IDL type expression.
pub(crate) const MAX_TYPE_DEPTH: usize = 64;

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum IdlType {
    Unit,
    Bool,
    U8,
    U16,
    U32,
    U64,
    U128,
    I8,
    I16,
    I32,
    I64,
    I128,
    String,
    Address,
    Signer,
    AnySigner,
    PublicKey,
    Signature,
    Bitmap64,
    Bytes,
    FixedBytes(usize),
    Vec(Box<IdlType>),
    Array(Box<IdlType>, usize),
    Tuple(Vec<IdlType>),
    Option(Box<IdlType>),
    Map(Box<IdlType>, Box<IdlType>),
    Defined(String),
}

/// Parses one IDL type expression and reports errors with its document path.
pub(crate) fn parse_type(source: &str, path: &str) -> Result<IdlType, String> {
    let mut parser = TypeParser::new(source, path);
    let ty = parser.parse_type(0)?;
    parser.skip_whitespace();
    if parser.is_finished() {
        Ok(ty)
    } else {
        Err(parser.error("unexpected trailing input"))
    }
}

/// Returns whether a name denotes an unsupported signed integer type.
pub(crate) fn is_signed_integer_name(name: &str) -> bool {
    name == "isize"
        || name.strip_prefix('i').is_some_and(|suffix| {
            !suffix.is_empty() && suffix.bytes().all(|byte| byte.is_ascii_digit())
        })
}

struct TypeParser<'a> {
    source: &'a str,
    path: &'a str,
    cursor: usize,
}

impl<'a> TypeParser<'a> {
    fn new(source: &'a str, path: &'a str) -> Self {
        Self {
            source,
            path,
            cursor: 0,
        }
    }

    fn parse_type(&mut self, depth: usize) -> Result<IdlType, String> {
        if depth > MAX_TYPE_DEPTH {
            return Err(format!(
                "IDL type nesting exceeds maximum depth {MAX_TYPE_DEPTH} at {}",
                self.path
            ));
        }

        self.skip_whitespace();
        if self.consume("()") {
            return Ok(IdlType::Unit);
        }

        let ident = self.parse_ident()?;
        match ident.as_str() {
            "unit" | "Unit" => Ok(IdlType::Unit),
            "bool" | "Bool" => Ok(IdlType::Bool),
            "u8" => Ok(IdlType::U8),
            "u16" => Ok(IdlType::U16),
            "u32" => Ok(IdlType::U32),
            "u64" => Ok(IdlType::U64),
            "u128" => Ok(IdlType::U128),
            "i8" => Ok(IdlType::I8),
            "i16" => Ok(IdlType::I16),
            "i32" => Ok(IdlType::I32),
            "i64" => Ok(IdlType::I64),
            "i128" => Ok(IdlType::I128),
            "String" => Ok(IdlType::String),
            "Address" => Ok(IdlType::Address),
            "Signer" => Ok(IdlType::Signer),
            "AnySigner" => Ok(IdlType::AnySigner),
            "PublicKey" => Ok(IdlType::PublicKey),
            "Signature" => Ok(IdlType::Signature),
            "Bitmap64" => Ok(IdlType::Bitmap64),
            "bytes" => Ok(IdlType::Bytes),
            "B96" => Ok(IdlType::FixedBytes(12)),
            "B144" => Ok(IdlType::FixedBytes(18)),
            "B256" => Ok(IdlType::FixedBytes(32)),
            "vec" => self
                .parse_one_arg(depth)
                .map(|inner| IdlType::Vec(Box::new(inner))),
            "array" => self.parse_array(depth),
            "tuple" => self.parse_tuple(depth),
            "option" => self
                .parse_one_arg(depth)
                .map(|inner| IdlType::Option(Box::new(inner))),
            "map" => self.parse_map(depth),
            _ if is_signed_integer_name(&ident) => {
                Err(format!("unsupported IDL type `{ident}` at {}", self.path))
            },
            _ => Ok(IdlType::Defined(ident)),
        }
    }

    fn parse_one_arg(&mut self, depth: usize) -> Result<IdlType, String> {
        self.expect_char('<')?;
        let inner = self.parse_type(depth + 1)?;
        self.expect_char('>')?;
        Ok(inner)
    }

    fn parse_array(&mut self, depth: usize) -> Result<IdlType, String> {
        self.expect_char('<')?;
        let inner = self.parse_type(depth + 1)?;
        self.expect_char(';')?;
        self.skip_whitespace();
        let len = self.parse_array_len()?;
        self.expect_char('>')?;
        Ok(IdlType::Array(Box::new(inner), len))
    }

    fn parse_tuple(&mut self, depth: usize) -> Result<IdlType, String> {
        self.expect_char('<')?;
        let mut items = Vec::new();
        loop {
            items.push(self.parse_type(depth + 1)?);
            self.skip_whitespace();
            if self.consume_char('>') {
                break;
            }
            self.expect_char(',')?;
        }
        Ok(IdlType::Tuple(items))
    }

    fn parse_map(&mut self, depth: usize) -> Result<IdlType, String> {
        self.expect_char('<')?;
        let key = self.parse_type(depth + 1)?;
        self.expect_char(',')?;
        let value = self.parse_type(depth + 1)?;
        self.expect_char('>')?;
        Ok(IdlType::Map(Box::new(key), Box::new(value)))
    }

    fn parse_ident(&mut self) -> Result<String, String> {
        self.skip_whitespace();
        let start = self.cursor;
        while let Some(character) = self.peek_char() {
            if character.is_ascii_alphanumeric() || character == '_' {
                self.cursor += character.len_utf8();
            } else {
                break;
            }
        }
        if self.cursor == start {
            return Err(self.error("expected IDL type"));
        }
        Ok(self.source[start..self.cursor].to_owned())
    }

    fn parse_array_len(&mut self) -> Result<usize, String> {
        let start = self.cursor;
        while let Some(character) = self.peek_char() {
            if character.is_ascii_digit() {
                self.cursor += character.len_utf8();
            } else {
                break;
            }
        }
        if self.cursor == start {
            return Err(self.error("expected array length"));
        }
        self.source[start..self.cursor]
            .parse::<usize>()
            .map_err(|_| self.error("invalid array length"))
    }

    fn expect_char(&mut self, expected: char) -> Result<(), String> {
        self.skip_whitespace();
        if self.consume_char(expected) {
            Ok(())
        } else {
            Err(self.error(&format!("expected `{expected}`")))
        }
    }

    fn consume(&mut self, expected: &str) -> bool {
        if self.source[self.cursor..].starts_with(expected) {
            self.cursor += expected.len();
            true
        } else {
            false
        }
    }

    fn consume_char(&mut self, expected: char) -> bool {
        if self.peek_char() == Some(expected) {
            self.cursor += expected.len_utf8();
            true
        } else {
            false
        }
    }

    fn peek_char(&self) -> Option<char> {
        self.source[self.cursor..].chars().next()
    }

    fn skip_whitespace(&mut self) {
        while let Some(character) = self.peek_char() {
            if character.is_whitespace() {
                self.cursor += character.len_utf8();
            } else {
                break;
            }
        }
    }

    fn is_finished(&self) -> bool {
        self.cursor == self.source.len()
    }

    fn error(&self, reason: &str) -> String {
        format!(
            "{reason} at {} near byte {} in `{}`",
            self.path, self.cursor, self.source
        )
    }
}

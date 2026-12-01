//! Value model for dynamically decoded instructions.

use crate::Token;
#[cfg(feature = "json")]
use serde::ser::SerializeStruct;
use std::fmt;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DecodedInstruction {
    pub app_id: u8,
    pub app_name: &'static str,
    pub instruction_name: &'static str,
    pub token: Token,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DecodedEvent {
    pub app_name: &'static str,
    pub event_name: &'static str,
    pub type_tag: u64,
    pub token: Token,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DecodedResource {
    pub name: &'static str,
    pub type_tag: u64,
    pub token: Token,
}

impl fmt::Display for DecodedInstruction {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        #[cfg(feature = "json")]
        {
            return write_json(self, formatter);
        }

        #[cfg(not(feature = "json"))]
        write!(formatter, "{self:?}")
    }
}

impl fmt::Display for DecodedEvent {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        #[cfg(feature = "json")]
        {
            return write_json(self, formatter);
        }

        #[cfg(not(feature = "json"))]
        write!(formatter, "{self:?}")
    }
}

impl fmt::Display for DecodedResource {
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
impl serde::Serialize for DecodedInstruction {
    fn serialize<S>(&self, serializer: S) -> Result<S::Ok, S::Error>
    where
        S: serde::Serializer,
    {
        let mut state = serializer.serialize_struct("DecodedInstruction", 4)?;
        state.serialize_field("app_id", &self.app_id)?;
        state.serialize_field("app_name", self.app_name)?;
        state.serialize_field("instruction_name", self.instruction_name)?;
        state.serialize_field("token", &self.token)?;
        state.end()
    }
}

#[cfg(feature = "json")]
impl serde::Serialize for DecodedEvent {
    fn serialize<S>(&self, serializer: S) -> Result<S::Ok, S::Error>
    where
        S: serde::Serializer,
    {
        let mut state = serializer.serialize_struct("DecodedEvent", 4)?;
        state.serialize_field("app_name", self.app_name)?;
        state.serialize_field("event_name", self.event_name)?;
        state.serialize_field("type_tag", &self.type_tag)?;
        state.serialize_field("token", &self.token)?;
        state.end()
    }
}

#[cfg(feature = "json")]
impl serde::Serialize for DecodedResource {
    fn serialize<S>(&self, serializer: S) -> Result<S::Ok, S::Error>
    where
        S: serde::Serializer,
    {
        let mut state = serializer.serialize_struct("DecodedResource", 2)?;
        state.serialize_field("name", self.name)?;
        state.serialize_field("type_tag", &self.type_tag)?;
        state.serialize_field("token", &self.token)?;
        state.end()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::NamedToken;

    #[cfg(not(feature = "json"))]
    #[test]
    fn decoded_instruction_display_supports_to_string_without_json_feature() {
        let decoded = DecodedInstruction {
            app_id: 1,
            app_name: "demo",
            instruction_name: "InitPool",
            token: Token::Struct {
                name: "InitPool",
                fields: vec![NamedToken {
                    name: "label",
                    value: Token::String("rpc framework event demo".to_owned()),
                }],
            },
        };

        assert_eq!(
            decoded.to_string(),
            "DecodedInstruction { app_id: 1, app_name: \"demo\", instruction_name: \"InitPool\", token: Struct { name: \"InitPool\", fields: [NamedToken { name: \"label\", value: String(\"rpc framework event demo\") }] } }"
        );
    }

    #[cfg(feature = "json")]
    #[test]
    fn decoded_instruction_display_outputs_json_with_json_feature() {
        let decoded = DecodedInstruction {
            app_id: 1,
            app_name: "demo",
            instruction_name: "InitPool",
            token: Token::Struct {
                name: "InitPool",
                fields: vec![NamedToken {
                    name: "label",
                    value: Token::String("rpc framework event demo".to_owned()),
                }],
            },
        };

        assert_eq!(
            decoded.to_string(),
            r#"{"app_id":1,"app_name":"demo","instruction_name":"InitPool","token":{"method":"InitPool","fields":[{"name":"label","value":"rpc framework event demo"}]}}"#
        );
        assert_eq!(
            serde_json::to_string(&decoded).unwrap(),
            decoded.to_string()
        );
    }

    #[cfg(feature = "json")]
    #[test]
    fn decoded_event_display_outputs_json_with_json_feature() {
        let decoded = DecodedEvent {
            app_name: "demo",
            event_name: "PoolInitialized",
            type_tag: 42,
            token: Token::Struct {
                name: "PoolInitialized",
                fields: vec![NamedToken {
                    name: "label",
                    value: Token::String("rpc framework event demo".to_owned()),
                }],
            },
        };

        assert_eq!(
            decoded.to_string(),
            r#"{"app_name":"demo","event_name":"PoolInitialized","type_tag":42,"token":{"method":"PoolInitialized","fields":[{"name":"label","value":"rpc framework event demo"}]}}"#
        );
        assert_eq!(
            serde_json::to_string(&decoded).unwrap(),
            decoded.to_string()
        );
    }
}

//! IDL JSON schema used by the compile-time macro validator.

use serde::Deserialize;

#[derive(Debug, Deserialize)]
pub(crate) struct IdlDocument {
    pub(crate) metadata: IdlMetadata,
    pub(crate) instructions: Vec<IdlInstruction>,
    #[serde(default)]
    pub(crate) errors: Vec<IdlError>,
    #[serde(default)]
    pub(crate) types: Vec<IdlTypeDef>,
    #[serde(default)]
    pub(crate) resources: Vec<IdlResource>,
    #[serde(default)]
    pub(crate) events: Vec<IdlEvent>,
}

#[derive(Debug, Deserialize)]
pub(crate) struct IdlError {
    pub(crate) code: u16,
    pub(crate) name: String,
}

#[derive(Debug, Deserialize)]
pub(crate) struct IdlMetadata {
    pub(crate) app_id: u8,
    pub(crate) name: String,
}

#[derive(Debug, Deserialize)]
pub(crate) struct IdlInstruction {
    pub(crate) name: String,
    pub(crate) kind: String,
    pub(crate) discriminator: u32,
    pub(crate) handler: String,
    /// Supplemental bindings can share a view output with the current IDL.
    #[serde(default)]
    pub(crate) skip_view_output_registration: bool,
    #[serde(default)]
    pub(crate) sponsor: bool,
    #[serde(default)]
    pub(crate) validator: bool,
    #[serde(default)]
    pub(crate) explicit_payment: bool,
    #[serde(default)]
    pub(crate) signer_lookups: serde_json::Map<String, serde_json::Value>,
    #[serde(default)]
    pub(crate) args: Vec<IdlArg>,
    #[serde(default)]
    pub(crate) returns: Option<IdlReturn>,
}

#[derive(Debug, Deserialize)]
pub(crate) struct IdlArg {
    pub(crate) name: String,
    #[serde(rename = "type")]
    pub(crate) ty: String,
}

#[derive(Debug, Deserialize)]
pub(crate) struct IdlReturn {
    #[serde(rename = "type")]
    pub(crate) ty: String,
}

#[derive(Debug, Deserialize)]
pub(crate) struct IdlTypeDef {
    pub(crate) name: String,
    pub(crate) kind: String,
    #[serde(rename = "typeTag")]
    pub(crate) type_tag: u64,
    #[serde(default)]
    pub(crate) fields: Vec<IdlField>,
    #[serde(default)]
    pub(crate) variants: Vec<IdlVariant>,
}

#[derive(Debug, Deserialize)]
pub(crate) struct IdlResource {
    pub(crate) name: String,
    #[serde(rename = "type")]
    pub(crate) ty: String,
    #[serde(rename = "typeTag")]
    pub(crate) type_tag: u64,
}

#[derive(Debug, Deserialize)]
pub(crate) struct IdlEvent {
    pub(crate) name: String,
    #[serde(rename = "typeTag")]
    pub(crate) type_tag: u64,
    #[serde(default)]
    pub(crate) fields: Vec<IdlField>,
}

#[derive(Debug, Deserialize)]
pub(crate) struct IdlField {
    #[serde(default)]
    pub(crate) name: Option<String>,
    #[serde(rename = "type")]
    pub(crate) ty: String,
}

#[derive(Debug, Deserialize)]
pub(crate) struct IdlVariant {
    pub(crate) name: String,
    pub(crate) kind: String,
    #[serde(default)]
    pub(crate) fields: Vec<IdlField>,
}

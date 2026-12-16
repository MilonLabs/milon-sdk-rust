//! Defines the stable Milon invoke wire protocol types used by the SDK.

use serde::{Deserialize, Deserializer, Serialize, Serializer};

pub const MIME_POSTCARD: &str = "application/x-milon+postcard";

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
pub struct InvokeRequest {
    pub method: Method,
    pub request_id: u64,
    pub body: Vec<u8>,
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
pub struct InvokeResponse {
    pub request_id: u64,
    pub status: Status,
    pub body: Vec<u8>,
    #[serde(default)]
    pub error: Option<ApiFailure>,
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
pub struct ApiFailure {
    pub message: String,
    #[serde(default)]
    pub code: Option<u16>,
    #[serde(default)]
    pub data: Option<Vec<u8>>,
}

/// Backward-compatible name for an RPC API failure.
pub type ApiResp = ApiFailure;

#[repr(u16)]
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Method {
    ChainHead = 1,
    SubmitTx = 5,
    BatchSubmitTx = 6,
    SimulateTx = 10,
    BatchSimulateTx = 11,
    View = 15,
    BatchView = 16,
    GetAccount = 20,
    BatchGetAccount = 21,
    EventsByTxHash = 25,
    BatchEventsByTxHash = 26,
    NodeCapability = 30,
    GetEpochInfo = 35,
    GetBlockByHeight = 50,
    BatchGetBlockByHeight = 51,
    GetTxByHash = 55,
    BatchGetTxByHash = 56,
    GetTxHistoryProof = 60,
    BatchGetTxHistoryProof = 61,
    GetResource = 150,
    BatchGetResource = 151,
    GetResourcePathByHash = 155,
    BatchGetResourcePathByHash = 160,
    GetAccessValue = 165,
    BatchGetAccessValue = 166,
    ValidatorLocations = 300,
}

impl Method {
    pub const fn from_u16(value: u16) -> Option<Self> {
        Some(match value {
            1 => Self::ChainHead,
            5 => Self::SubmitTx,
            6 => Self::BatchSubmitTx,
            10 => Self::SimulateTx,
            11 => Self::BatchSimulateTx,
            15 => Self::View,
            16 => Self::BatchView,
            20 => Self::GetAccount,
            21 => Self::BatchGetAccount,
            25 => Self::EventsByTxHash,
            26 => Self::BatchEventsByTxHash,
            30 => Self::NodeCapability,
            35 => Self::GetEpochInfo,
            50 => Self::GetBlockByHeight,
            51 => Self::BatchGetBlockByHeight,
            55 => Self::GetTxByHash,
            56 => Self::BatchGetTxByHash,
            60 => Self::GetTxHistoryProof,
            61 => Self::BatchGetTxHistoryProof,
            150 => Self::GetResource,
            151 => Self::BatchGetResource,
            155 => Self::GetResourcePathByHash,
            160 => Self::BatchGetResourcePathByHash,
            165 => Self::GetAccessValue,
            166 => Self::BatchGetAccessValue,
            300 => Self::ValidatorLocations,
            _ => return None,
        })
    }
}

impl Serialize for Method {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        (*self as u16).serialize(serializer)
    }
}

impl<'de> Deserialize<'de> for Method {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        let value = u16::deserialize(deserializer)?;
        Self::from_u16(value)
            .ok_or_else(|| serde::de::Error::custom(format!("unknown method {value}")))
    }
}

#[repr(u8)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Status {
    Ok = 0,
    Invalid = 1,
    NotFound = 2,
    Disabled = 3,
    Unavailable = 4,
    Internal = 5,
    Failed = 6,
}

impl Status {
    pub const fn from_u8(value: u8) -> Option<Self> {
        Some(match value {
            0 => Self::Ok,
            1 => Self::Invalid,
            2 => Self::NotFound,
            3 => Self::Disabled,
            4 => Self::Unavailable,
            5 => Self::Internal,
            6 => Self::Failed,
            _ => return None,
        })
    }
}

impl Serialize for Status {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        (*self as u8).serialize(serializer)
    }
}

impl<'de> Deserialize<'de> for Status {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        let value = u8::deserialize(deserializer)?;
        Self::from_u8(value)
            .ok_or_else(|| serde::de::Error::custom(format!("unknown status {value}")))
    }
}

#[cfg(test)]
mod tests {
    use super::{ApiResp, InvokeRequest, InvokeResponse, MIME_POSTCARD, Method, Status};

    #[test]
    fn postcard_mime_matches_node_protocol() {
        assert_eq!(MIME_POSTCARD, "application/x-milon+postcard");
    }

    #[test]
    fn method_discriminants_match_node_protocol() {
        let methods = [
            (Method::ChainHead, 1),
            (Method::SubmitTx, 5),
            (Method::BatchSubmitTx, 6),
            (Method::SimulateTx, 10),
            (Method::BatchSimulateTx, 11),
            (Method::View, 15),
            (Method::BatchView, 16),
            (Method::GetAccount, 20),
            (Method::BatchGetAccount, 21),
            (Method::EventsByTxHash, 25),
            (Method::BatchEventsByTxHash, 26),
            (Method::NodeCapability, 30),
            (Method::GetEpochInfo, 35),
            (Method::GetBlockByHeight, 50),
            (Method::BatchGetBlockByHeight, 51),
            (Method::GetTxByHash, 55),
            (Method::BatchGetTxByHash, 56),
            (Method::GetTxHistoryProof, 60),
            (Method::BatchGetTxHistoryProof, 61),
            (Method::GetResource, 150),
            (Method::BatchGetResource, 151),
            (Method::GetResourcePathByHash, 155),
            (Method::BatchGetResourcePathByHash, 160),
            (Method::GetAccessValue, 165),
            (Method::BatchGetAccessValue, 166),
            (Method::ValidatorLocations, 300),
        ];

        for (method, expected) in methods {
            let wire = postcard::to_allocvec(&method).unwrap();
            let discriminant: u16 = postcard::from_bytes(&wire).unwrap();
            assert_eq!(discriminant, expected);
            assert_eq!(postcard::from_bytes::<Method>(&wire).unwrap(), method);
        }
    }

    #[test]
    fn status_discriminants_match_node_protocol() {
        let statuses = [
            Status::Ok,
            Status::Invalid,
            Status::NotFound,
            Status::Disabled,
            Status::Unavailable,
            Status::Internal,
            Status::Failed,
        ];

        for (discriminant, status) in statuses.into_iter().enumerate() {
            let wire = postcard::to_allocvec(&status).unwrap();
            let value: u8 = postcard::from_bytes(&wire).unwrap();
            assert_eq!(value, discriminant as u8);
        }
    }

    #[test]
    fn invoke_request_matches_node_golden_vector() {
        let request = InvokeRequest {
            method: Method::GetResource,
            request_id: 7,
            body: vec![1, 2, 3],
        };

        assert_eq!(postcard::to_allocvec(&request).unwrap(), vec![
            150, 1, 7, 3, 1, 2, 3
        ]);
    }

    #[test]
    fn invoke_envelopes_round_trip() {
        let request = InvokeRequest {
            method: Method::GetResource,
            request_id: 7,
            body: vec![1, 2, 3],
        };
        let request_wire = postcard::to_allocvec(&request).unwrap();
        assert_eq!(
            postcard::from_bytes::<InvokeRequest>(&request_wire).unwrap(),
            request
        );

        let response = InvokeResponse {
            request_id: 7,
            status: Status::NotFound,
            body: Vec::new(),
            error: Some(ApiResp {
                message: "missing".to_owned(),
                code: Some(9),
                data: None,
            }),
        };
        let response_wire = postcard::to_allocvec(&response).unwrap();
        assert_eq!(
            postcard::from_bytes::<InvokeResponse>(&response_wire).unwrap(),
            response
        );
    }
}

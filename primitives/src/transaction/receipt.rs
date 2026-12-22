use crate::{Address, B96, B144, B256, Bitmap64, PackedInstruction};
use serde::{Deserialize, Serialize, de::DeserializeOwned};
use std::{error::Error, fmt};

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Receipt<Resource, Event, E = TxFailure> {
    pub tx_id: B96,
    pub tx_hash: B256,
    pub state: u8,
    pub access: Vec<AccessRecord<Resource>>,
    pub events: Vec<Event>,
    pub error: Option<E>,
    pub gas_charged: u64,
}

impl<Resource: fmt::Debug, Event: fmt::Debug, E: fmt::Debug> fmt::Display
    for Receipt<Resource, Event, E>
{
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            formatter,
            "Receipt {{ tx_id: {}, tx_hash: {}, state: {}, access: {:?}, events: {:?}, error: {:?}, gas_charged: {} }}",
            self.tx_id,
            self.tx_hash,
            self.state,
            self.access,
            self.events,
            self.error,
            self.gas_charged
        )
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AccessRecord<Resource> {
    pub resource_id: B144,
    pub first_snapshot: Option<AccessValue<Resource>>,
    pub last_written: AccessValue<Resource>,
}

impl<Resource: fmt::Debug> fmt::Display for AccessRecord<Resource> {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            formatter,
            "AccessRecord {{ resource_id: {}, first_snapshot: {:?}, last_written: {:?} }}",
            self.resource_id, self.first_snapshot, self.last_written
        )
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum AccessValue<Resource> {
    Inline(Resource),
    External(B256),
}

pub type TxReceipt<Resource, Event, E = u16> = Receipt<Resource, Event, E>;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct TxSignature {
    pub signer: Address,
    pub auth_bit: Bitmap64,
    pub sig_bit: Bitmap64,
}

impl fmt::Display for TxSignature {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            formatter,
            "TxSignature {{ signer: {}, auth_bit: {:?}, sig_bit: {:?} }}",
            self.signer, self.auth_bit, self.sig_bit
        )
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TxHistory<Resource, Event, E = u16> {
    pub stamp: u64,
    pub payer: Option<u8>,
    pub signatures: Vec<TxSignature>,
    pub instructions: Vec<PackedInstruction>,
    pub receipt: Receipt<Resource, Event, E>,
}

impl<Resource: fmt::Debug, Event: fmt::Debug, E: fmt::Debug> fmt::Display
    for TxHistory<Resource, Event, E>
{
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            formatter,
            "TxHistory {{ stamp: {}, payer: {:?}, signatures: {:?}, instructions: {:?}, receipt: {} }}",
            self.stamp, self.payer, self.signatures, self.instructions, self.receipt
        )
    }
}

pub type TxHistoryView<Resource, Event, E = u16> = TxHistory<Resource, Event, E>;

pub type TxReceiptView<Resource, Event, E = u16> = TxReceipt<Resource, Event, E>;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TxFailure {
    pub code: u16,
    pub message: String,
    pub data: Vec<u8>,
}

impl fmt::Display for TxFailure {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            formatter,
            "TxFailure {{ code: {}, message: {}, data: {:?} }}",
            self.code, self.message, self.data
        )
    }
}

pub trait ResponseDecoder {
    type Resource;
    type Event;
    type Error;

    fn decode_resource<'a>(
        &self,
        type_tag: u64,
        bytes: &'a [u8],
    ) -> Result<(Self::Resource, &'a [u8]), Self::Error>;

    /// Decodes one complete, length-delimited resource body.
    fn decode_resource_complete(
        &self,
        type_tag: u64,
        bytes: &[u8],
    ) -> Result<Self::Resource, Self::Error> {
        self.decode_resource(type_tag, bytes)
            .map(|(resource, _)| resource)
    }

    fn decode_event<'a>(
        &self,
        type_tag: u64,
        bytes: &'a [u8],
    ) -> Result<(Self::Event, &'a [u8]), Self::Error>;

    /// Decodes one complete, length-delimited event body.
    fn decode_event_complete(
        &self,
        type_tag: u64,
        bytes: &[u8],
    ) -> Result<Self::Event, Self::Error> {
        self.decode_event(type_tag, bytes).map(|(event, _)| event)
    }
}

pub type DecodedResponse<Decoder> =
    SimulationReceipt<<Decoder as ResponseDecoder>::Resource, <Decoder as ResponseDecoder>::Event>;

pub type ResponseDecodeResult<Decoder> =
    Result<DecodedResponse<Decoder>, DecodeError<<Decoder as ResponseDecoder>::Error>>;

/// Magic prefix for the length-delimited dynamic-value wire format.
pub const FRAMED_DYNAMIC_WIRE_MAGIC: &[u8; 4] = b"MSDK";

#[derive(Debug)]
pub enum DecodeError<DecoderError> {
    Postcard(postcard::Error),
    Decoder(DecoderError),
    InvalidVariant { field: &'static str, variant: u8 },
    TrailingBytes { remaining: usize },
}

impl<DecoderError: fmt::Display> fmt::Display for DecodeError<DecoderError> {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Postcard(error) => {
                write!(formatter, "invalid simulate receipt postcard: {error}")
            },
            Self::Decoder(error) => {
                write!(formatter, "invalid simulate receipt dynamic value: {error}")
            },
            Self::InvalidVariant { field, variant } => {
                write!(
                    formatter,
                    "invalid simulate receipt variant {variant} for {field}"
                )
            },
            Self::TrailingBytes { remaining } => {
                write!(formatter, "simulate receipt has {remaining} trailing bytes")
            },
        }
    }
}

impl<DecoderError> Error for DecodeError<DecoderError> where DecoderError: Error + 'static {}

mod decode;
#[cfg(test)]
mod display_tests;
mod framed;
mod simulation;
mod stream;
#[cfg(test)]
mod tests;

pub use decode::{
    decode_simulate_transaction_response, decode_transaction_history,
    decode_transaction_history_prefix,
};
pub use simulation::{SignerRequirement, SimulationReceipt};

pub mod app_err;
mod historical_events;
mod history;

pub use app_err::{IdlError, get_app_err, parse_idl_err};
use idl_macro::idl;
use milon_idl_core as idl_core;
use milon_idl_macro as idl_macro;
use milon_primitives as primitives;
use primitives::{DecodeError, SimulationReceipt, TxHistory};

idl!("idls/account.idl.json");
// Supplemental binding for the bridge-enabled chain.
idl!("idls/bridge.idl.json");
idl!("idls/commission.idl.json");
idl!("idls/dex.idl.json");
idl!("idls/funds.idl.json");
idl!("idls/hongbao.idl.json");
idl!("idls/identity.idl.json");
idl!("idls/nft.idl.json");
idl!("idls/randomness.idl.json");
idl!("idls/randomness_demo.idl.json");
idl!("idls/lucky_box.idl.json");
idl!("idls/sftoken.idl.json");
idl!("idls/social.idl.json");
idl!("idls/staking.idl.json");
idl!("idls/system.idl.json");
idl!("idls/token.idl.json");
idl!("idls/demo.idl.json");
idl!("idls/validator.idl.json");

impl From<account::SignerIdentity> for primitives::SignerIdentity {
    fn from(identity: account::SignerIdentity) -> Self {
        match identity {
            account::SignerIdentity::Secp256k1(key) => Self::Secp256k1(key.into_array().into()),
            account::SignerIdentity::Ed25519(key) => Self::Ed25519(key.into_array()),
            account::SignerIdentity::Bls12381(key) => Self::Bls12381(key.into_array().into()),
            account::SignerIdentity::FnDsa512(key) => Self::FnDsa512(key.into_array().into()),
        }
    }
}

impl account::VoteProposal {
    /// Computes the on-chain proposal hash from the original packed instructions and authorization.
    pub fn proposal_hash(&self, chain_id: primitives::ChainId) -> primitives::TxHash {
        let ix_hashes: Vec<_> = self
            .instructions
            .iter()
            .map(|wire| primitives::PackedInstruction::hash_wire(wire, chain_id))
            .collect();
        primitives::vote_proposal_hash(self.auth_bit, &ix_hashes)
    }
}

pub(crate) fn instruction_gas_payment(wire: &[u8]) -> idl_core::GasPayment {
    let [app_id, low, high, ..] = wire else {
        return idl_core::GasPayment::Required;
    };
    let discriminator = u16::from_le_bytes([*low, *high]);
    match *app_id {
        account::APP_ID => account::gas_payment(discriminator),
        bridge::APP_ID => bridge::gas_payment(discriminator),
        commission::APP_ID => commission::gas_payment(discriminator),
        demo::APP_ID => demo::gas_payment(discriminator),
        dex::APP_ID => dex::gas_payment(discriminator),
        funds::APP_ID => funds::gas_payment(discriminator),
        hongbao::APP_ID => hongbao::gas_payment(discriminator),
        identity::APP_ID => identity::gas_payment(discriminator),
        sftoken::APP_ID => sftoken::gas_payment(discriminator),
        social::APP_ID => social::gas_payment(discriminator),
        staking::APP_ID => staking::gas_payment(discriminator),
        system::APP_ID => system::gas_payment(discriminator),
        token::APP_ID => token::gas_payment(discriminator),
        validator::APP_ID => validator::gas_payment(discriminator),
        _ => idl_core::GasPayment::Required,
    }
}

/// Decode an instruction for an official Milon application.
///
/// Official decoders are dispatched directly from the SDK-owned IDL modules,
/// avoiding consumer-local inventory registration requirements.
///
/// or `idl_core::decode_instruction(wire)`
pub fn decode_instruction(
    wire: impl AsRef<[u8]>,
) -> idl_core::Result<idl_core::DecodedInstruction> {
    let wire = wire.as_ref();
    match wire.first().copied() {
        Some(account::APP_ID) => account::decode_decoded_instruction(wire),
        Some(bridge::APP_ID) => bridge::decode_decoded_instruction(wire),
        Some(commission::APP_ID) => commission::decode_decoded_instruction(wire),
        Some(dex::APP_ID) => dex::decode_decoded_instruction(wire),
        Some(funds::APP_ID) => funds::decode_decoded_instruction(wire),
        Some(hongbao::APP_ID) => hongbao::decode_decoded_instruction(wire),
        Some(identity::APP_ID) => identity::decode_decoded_instruction(wire),
        Some(lucky_box::APP_ID) => lucky_box::decode_decoded_instruction(wire),
        Some(social::APP_ID) => social::decode_decoded_instruction(wire),
        Some(validator::APP_ID) => {
            // App id 7 belonged to the historical randomness app before Validator was registered.
            let decoded = validator::decode_decoded_instruction(wire)?;
            if matches!(&decoded.token, idl_core::Token::Unknown { .. }) {
                let legacy_decoded = randomness::decode_decoded_instruction(wire)?;
                if matches!(&legacy_decoded.token, idl_core::Token::Unknown { .. }) {
                    Ok(decoded)
                } else {
                    Ok(legacy_decoded)
                }
            } else {
                Ok(decoded)
            }
        },
        Some(sftoken::APP_ID) => {
            let decoded = sftoken::decode_decoded_instruction(wire)?;
            if matches!(&decoded.token, idl_core::Token::Unknown { .. }) {
                if let Some(historical) = history::sft_instruction(wire)? {
                    return Ok(historical);
                }
                let legacy_decoded = nft::decode_decoded_instruction(wire)?;
                if matches!(&legacy_decoded.token, idl_core::Token::Unknown { .. }) {
                    Ok(decoded)
                } else {
                    Ok(legacy_decoded)
                }
            } else {
                Ok(decoded)
            }
        },
        Some(staking::APP_ID) => staking::decode_decoded_instruction(wire),
        Some(system::APP_ID) => system::decode_decoded_instruction(wire),
        Some(token::APP_ID) => token::decode_decoded_instruction(wire),
        Some(demo::APP_ID) => {
            let decoded = demo::decode_decoded_instruction(wire)?;
            if matches!(&decoded.token, idl_core::Token::Unknown { .. }) {
                let legacy_decoded = randomness_demo::decode_decoded_instruction(wire)?;
                if matches!(&legacy_decoded.token, idl_core::Token::Unknown { .. }) {
                    Ok(decoded)
                } else {
                    Ok(legacy_decoded)
                }
            } else {
                Ok(decoded)
            }
        },
        Some(app_id) => Ok(idl_core::DecodedInstruction {
            app_id,
            app_name: "Unknown",
            instruction_name: "Unknown",
            token: idl_core::Token::Unknown {
                raw_bytes: wire.to_vec(),
                type_tag: u64::from(app_id),
            },
        }),
        None => Err(idl_core::Error::InvalidInstructionFormat),
    }
}

/// Decodes a complete resource payload, including layouts used in archived receipts.
pub fn decode_resource(
    type_tag: u64,
    resource_raw: impl AsRef<[u8]>,
) -> idl_core::Result<idl_core::DecodedResource> {
    history::complete(type_tag, resource_raw.as_ref())
}

struct TransactionResponseDecoder<'a>(&'a history::ResourceLayouts);

impl primitives::ResponseDecoder for TransactionResponseDecoder<'_> {
    type Error = idl_core::Error;
    type Event = idl_core::DecodedEvent;
    type Resource = idl_core::DecodedResource;

    fn decode_resource<'a>(
        &self,
        type_tag: u64,
        bytes: &'a [u8],
    ) -> Result<(Self::Resource, &'a [u8]), Self::Error> {
        self.0.prefix(type_tag, bytes)
    }

    fn decode_resource_complete(
        &self,
        type_tag: u64,
        bytes: &[u8],
    ) -> Result<Self::Resource, Self::Error> {
        decode_resource(type_tag, bytes)
    }

    fn decode_event<'a>(
        &self,
        type_tag: u64,
        bytes: &'a [u8],
    ) -> Result<(Self::Event, &'a [u8]), Self::Error> {
        idl_core::decode_event_prefix(type_tag, bytes)
    }

    fn decode_event_complete(
        &self,
        type_tag: u64,
        bytes: &[u8],
    ) -> Result<Self::Event, Self::Error> {
        self.decode_event(type_tag, bytes).map(|(event, _)| event)
    }
}

/// Decodes the response returned by transaction simulation.
pub fn decode_transaction_response(
    bytes: &[u8],
) -> Result<
    SimulationReceipt<idl_core::DecodedResource, idl_core::DecodedEvent>,
    DecodeError<idl_core::Error>,
> {
    history::ResourceLayouts::decode(|layouts| {
        primitives::decode_simulate_transaction_response(
            bytes,
            &TransactionResponseDecoder(layouts),
        )
    })
}

/// Decodes a transaction history response with resources and events.
pub fn decode_transaction_history(
    bytes: &[u8],
) -> Result<
    TxHistory<idl_core::DecodedResource, idl_core::DecodedEvent>,
    DecodeError<idl_core::Error>,
> {
    history::ResourceLayouts::decode(|layouts| {
        primitives::decode_transaction_history(bytes, &TransactionResponseDecoder(layouts))
    })
}

struct TransactionMetadataDecoder<'a>(&'a history::ResourceLayouts);

/// Metadata-only event representation that keeps the exact dynamic body.
///
/// Indexing callers do not need the typed event value, but dropping the body
/// would make a historical replay unable to reconstruct the original receipt.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TransactionMetadataEvent {
    pub type_tag: u64,
    pub raw_data: Vec<u8>,
}

/// Metadata-only resource representation that keeps the exact dynamic body.
///
/// Resource values are intentionally not converted into generated IDL types on the
/// indexing hot path, but their bytes are retained for historical replay and
/// deterministic cleaning.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TransactionMetadataResource {
    pub type_tag: u64,
    pub raw_data: Vec<u8>,
}

impl primitives::ResponseDecoder for TransactionMetadataDecoder<'_> {
    type Error = idl_core::Error;
    type Event = TransactionMetadataEvent;
    type Resource = TransactionMetadataResource;

    fn decode_resource<'a>(
        &self,
        type_tag: u64,
        bytes: &'a [u8],
    ) -> Result<(Self::Resource, &'a [u8]), Self::Error> {
        let (_, remaining) = self.0.prefix(type_tag, bytes)?;
        let consumed = bytes.len().saturating_sub(remaining.len());
        Ok((
            TransactionMetadataResource {
                type_tag,
                raw_data: bytes[..consumed].to_vec(),
            },
            remaining,
        ))
    }

    fn decode_resource_complete(
        &self,
        type_tag: u64,
        bytes: &[u8],
    ) -> Result<Self::Resource, Self::Error> {
        if type_tag == history::FOLLOW_SPONSOR_TAG {
            decode_resource(type_tag, bytes)?;
            Ok(TransactionMetadataResource {
                type_tag,
                raw_data: bytes.to_vec(),
            })
        } else {
            self.decode_resource(type_tag, bytes)
                .map(|(resource, _)| resource)
        }
    }

    fn decode_event<'a>(
        &self,
        type_tag: u64,
        bytes: &'a [u8],
    ) -> Result<(Self::Event, &'a [u8]), Self::Error> {
        let remaining = historical_events::event_suffix(type_tag, bytes)?;
        let consumed = bytes.len().saturating_sub(remaining.len());
        Ok((
            TransactionMetadataEvent {
                type_tag,
                raw_data: bytes[..consumed].to_vec(),
            },
            remaining,
        ))
    }

    fn decode_event_complete(
        &self,
        type_tag: u64,
        bytes: &[u8],
    ) -> Result<Self::Event, Self::Error> {
        self.decode_event(type_tag, bytes).map(|(event, _)| event)
    }
}

/// Decode transaction metadata while retaining raw resource and event values.
pub fn decode_transaction_history_metadata(
    bytes: &[u8],
) -> Result<
    TxHistory<TransactionMetadataResource, TransactionMetadataEvent>,
    DecodeError<idl_core::Error>,
> {
    history::ResourceLayouts::decode(|layouts| {
        primitives::decode_transaction_history(bytes, &TransactionMetadataDecoder(layouts))
    })
}

pub(crate) fn decode_metadata_prefix(
    bytes: &[u8],
) -> Result<(crate::evidence::MetadataHistory, &[u8]), DecodeError<idl_core::Error>> {
    history::ResourceLayouts::decode(|layouts| {
        primitives::decode_transaction_history_prefix(bytes, &TransactionMetadataDecoder(layouts))
    })
}

pub(crate) fn validate_metadata_resource(type_tag: u64, bytes: &[u8]) -> idl_core::Result<()> {
    history::ResourceLayouts::decode(|layouts| {
        let (_, remaining) = layouts.prefix(type_tag, bytes)?;
        if !remaining.is_empty() {
            return Err(postcard::Error::DeserializeBadEncoding.into());
        }
        Ok(())
    })
}

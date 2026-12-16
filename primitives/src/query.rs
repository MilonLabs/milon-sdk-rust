//! Defines SDK chain query payloads with node-compatible wire layouts.

use crate::{ChainId, SignerIdentity, TxHash};
use milon_crypto::Address;
use serde::{Deserialize, Serialize};
use std::fmt::{self, Display, Formatter};

#[derive(Clone, Debug, Default, Serialize, Deserialize, PartialEq, Eq)]
pub struct ChainHead {
    pub chain_id: ChainId,
    pub block_height: u64,
    pub block_hash: TxHash,
    pub timestamp_msecs: u64,
    pub genesis_hash: TxHash,
}

/// A committed epoch and its validator set.
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
pub struct EpochInfoView {
    pub epoch: u64,
    pub start_block: u64,
    pub start_timestamp_ms: u64,
    pub min_duration_ms: u64,
    pub boundary_block: u64,
    pub validator_set_hash: [u8; 32],
    /// Validators in consensus index order.
    pub validators: Vec<EpochValidatorView>,
}

/// One validator in the committed validator set.
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
pub struct EpochValidatorView {
    /// Validator registration ID.
    pub validator: [u8; 32],
    pub consensus_account: Address,
    pub consensus_pubkey: Vec<u8>,
    pub bls_pubkey: Vec<u8>,
    pub ed25519_pubkey: Vec<u8>,
}

/// The queried node's protocol upgrade capabilities and diagnostics.
#[derive(Clone, Debug, Default, Serialize, Deserialize, PartialEq, Eq)]
pub struct NodeCapabilityView {
    pub features: Vec<u32>,
    pub binary_digest: Option<[u8; 32]>,
    pub height: u64,
    pub missing_active: Vec<u32>,
    pub missing_voting: Vec<u32>,
    pub supports_all: bool,
    pub tx_unknown: Vec<TxUnknownCount>,
}

/// Count of locally rejected transactions with an unknown protocol value.
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
pub struct TxUnknownCount {
    pub kind: String,
    pub value: String,
    pub count: u64,
}

/// Public GeoIP information for a validator known to the queried node.
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
pub struct ValidatorLocationView {
    pub account_address: Address,
    pub country: Option<String>,
    pub city: Option<String>,
    /// Latitude in decimal degrees, when available.
    pub latitude: Option<f64>,
    /// Longitude in decimal degrees, when available.
    pub longitude: Option<f64>,
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
pub struct AccountView {
    pub address: Address,
    pub threshold: u8,
    pub signers: Vec<AccountSignerView>,
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
pub struct AccountSignerView {
    pub index: u8,
    pub weight: u8,
    pub identity: SignerIdentity,
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
pub struct EventEntry {
    pub block_height: u64,
    pub tx_hash: TxHash,
    pub tx_index: u32,
    pub event_index: u32,
    pub type_tag: u64,
    pub data: Vec<u8>,
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
pub struct EventsByTxHashRequest {
    pub tx_hash: TxHash,
    #[serde(default)]
    pub type_tag_filter: Option<u64>,
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
pub struct EventsByTxHashResponse {
    pub events: Vec<EventEntry>,
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
pub struct TxHistoryInclusionProof {
    pub block: crate::Block,
    pub index: u32,
    pub siblings: Vec<TxHash>,
    pub history: Vec<u8>,
}

impl Display for ChainHead {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> fmt::Result {
        write!(
            formatter,
            "ChainHead {{ chain_id: {}, block_height: {}, block_hash: {}, timestamp_msecs: {} }}",
            self.chain_id, self.block_height, self.block_hash, self.timestamp_msecs
        )
    }
}

impl Display for AccountView {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> fmt::Result {
        write!(
            formatter,
            "AccountView {{ address: {}, threshold: {}, signers: {:?} }}",
            self.address, self.threshold, self.signers
        )
    }
}

impl Display for EventEntry {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> fmt::Result {
        write!(
            formatter,
            "EventEntry {{ block_height: {}, tx_hash: {}, tx_index: {}, event_index: {}, type_tag: {}, data: {:?} }}",
            self.block_height,
            self.tx_hash,
            self.tx_index,
            self.event_index,
            self.type_tag,
            self.data
        )
    }
}

impl Display for EventsByTxHashRequest {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> fmt::Result {
        write!(
            formatter,
            "EventsByTxHashRequest {{ tx_hash: {}, type_tag_filter: {:?} }}",
            self.tx_hash, self.type_tag_filter
        )
    }
}

impl Display for EventsByTxHashResponse {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> fmt::Result {
        write!(
            formatter,
            "EventsByTxHashResponse {{ events: {:?} }}",
            self.events
        )
    }
}

impl Display for TxHistoryInclusionProof {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> fmt::Result {
        write!(
            formatter,
            "TxHistoryInclusionProof {{ block: {}, index: {}, siblings: {:?}, history: {:?} }}",
            self.block, self.index, self.siblings, self.history
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{B256, TxHash};
    use milon_crypto::Address;
    use std::fmt::{Debug, Display};

    fn assert_display_matches<T: Debug + Display>(value: &T, expected: String) {
        assert_eq!(value.to_string(), expected);
    }

    #[test]
    fn query_structs_implement_display() {
        let chain_head = ChainHead {
            chain_id: ChainId::new(900_000_001),
            block_height: 8,
            block_hash: TxHash::new([7_u8; 32]),
            timestamp_msecs: 456,
            genesis_hash: [9; 32].into(),
        };
        assert_display_matches(
            &chain_head,
            format!(
                "ChainHead {{ chain_id: {}, block_height: {}, block_hash: {}, timestamp_msecs: {} }}",
                chain_head.chain_id,
                chain_head.block_height,
                chain_head.block_hash,
                chain_head.timestamp_msecs
            ),
        );

        let account_view = AccountView {
            address: Address::default(),
            threshold: 1,
            signers: vec![AccountSignerView {
                index: 0,
                weight: 1,
                identity: SignerIdentity::Ed25519([1; 32]),
            }],
        };
        assert_display_matches(
            &account_view,
            format!(
                "AccountView {{ address: {}, threshold: {}, signers: {:?} }}",
                account_view.address, account_view.threshold, account_view.signers
            ),
        );

        let event_entry = EventEntry {
            block_height: 8,
            tx_hash: TxHash::new([7_u8; 32]),
            tx_index: 1,
            event_index: 2,
            type_tag: 9,
            data: vec![4, 5],
        };
        assert_display_matches(
            &event_entry,
            format!(
                "EventEntry {{ block_height: {}, tx_hash: {}, tx_index: {}, event_index: {}, type_tag: {}, data: {:?} }}",
                event_entry.block_height,
                event_entry.tx_hash,
                event_entry.tx_index,
                event_entry.event_index,
                event_entry.type_tag,
                event_entry.data
            ),
        );

        let request = EventsByTxHashRequest {
            tx_hash: TxHash::new([7_u8; 32]),
            type_tag_filter: Some(9),
        };
        assert_display_matches(
            &request,
            format!(
                "EventsByTxHashRequest {{ tx_hash: {}, type_tag_filter: {:?} }}",
                request.tx_hash, request.type_tag_filter
            ),
        );

        let response = EventsByTxHashResponse { events: Vec::new() };
        assert_display_matches(
            &response,
            format!("EventsByTxHashResponse {{ events: {:?} }}", response.events),
        );

        let proof = TxHistoryInclusionProof {
            block: crate::Block {
                number: 8,
                epoch: 9,
                slot: 10,
                hash: TxHash::new([8_u8; 32]),
                prev_hash: TxHash::new([7_u8; 32]),
                state_hash: B256::new([3_u8; 32]),
                tx_root: TxHash::new([6_u8; 32]),
                tx_count: 1,
                timestamp: 456,
            },
            index: 1,
            siblings: vec![TxHash::new([5_u8; 32])],
            history: vec![1, 2, 3],
        };
        assert_display_matches(
            &proof,
            format!(
                "TxHistoryInclusionProof {{ block: {}, index: {}, siblings: {:?}, history: {:?} }}",
                proof.block, proof.index, proof.siblings, proof.history
            ),
        );
    }
}

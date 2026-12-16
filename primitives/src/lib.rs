//! Common wire types for the Milon SDK.

mod bitmap64;
mod block;
mod bytes;
mod chain_id;
mod instruction;
mod query;
pub mod signer;
mod signer_identity;
mod signing_plan;
mod transaction;

pub use bitmap64::Bitmap64;
pub use block::Block;
pub use bytes::{B96, B144, B160, B256, Bytes, FixedBytes};
pub use chain_id::ChainId;
pub use instruction::{MAX_PACKED_INSTRUCTION_LEN, MIN_PACKED_INSTRUCTION_LEN, PackedInstruction};
pub use milon_crypto::{Address, PublicKey, hash32, hash32_hasher, hash64};
pub use query::{
    AccountSignerView, AccountView, ChainHead, EpochInfoView, EpochValidatorView, EventEntry,
    EventsByTxHashRequest, EventsByTxHashResponse, NodeCapabilityView, TxHistoryInclusionProof,
    TxUnknownCount, ValidatorLocationView,
};
pub use signer::{AnySigner, Signer};
pub use signer_identity::SignerIdentity;
pub use signing_plan::{AccountAuthorization, SigningPlan};
pub use transaction::{
    AUTH_PAYER_BIT, AUTH_VOTE_BIT, AccessRecord, AccessValue, AccountSigMode, AccountSignature,
    DecodeError, DecodedResponse, EventData, FRAMED_DYNAMIC_WIRE_MAGIC, IX_HASH_DOMAIN,
    MAX_IX_COUNT, Receipt, ResponseDecodeResult, ResponseDecoder, SignerRequirement,
    SimulationReceipt, TX_AUTH_DOMAIN, TX_HASH_DOMAIN, Transaction, TransactionHistory,
    TransactionReceipt, TxErrorResp, TxFailure, TxHistory, TxHistoryView, TxReceipt, TxReceiptView,
    TxSignature, VOTE_PROPOSAL_HASH_DOMAIN, decode_simulate_transaction_response,
    decode_transaction_history, decode_transaction_history_prefix, vote_proposal_hash,
};

pub type TxHash = B256;
pub type ResourceHash = B144;

#[cfg(test)]
mod tests {
    use super::{
        AccountView, B256, Block, ChainHead, ChainId, EventData, EventEntry, EventsByTxHashRequest,
        EventsByTxHashResponse, MAX_PACKED_INSTRUCTION_LEN, MIN_PACKED_INSTRUCTION_LEN,
        ResourceHash, TransactionHistory, TransactionReceipt, TxHash,
    };
    use crate::transaction::TxErrorResp;
    use milon_crypto::Address;
    use serde::Deserialize;

    #[derive(Debug, Deserialize)]
    struct NodeTransactionHistory {
        stamp: u64,
        instructions: Vec<Vec<u8>>,
        receipt: NodeTransactionReceipt,
    }

    #[derive(Debug, Deserialize)]
    struct NodeTransactionReceipt {
        tx_id: [u8; 12],
        tx_hash: [u8; 32],
        state: u8,
        access_resource_changes: Vec<([u8; 18], Vec<u8>, Vec<u8>)>,
        events: Vec<NodeEventTypeData>,
        error: Option<u16>,
        gas_charged: u64,
    }

    #[derive(Debug, Deserialize)]
    struct NodeEventTypeData {
        event_index: u32,
        type_tag: u64,
        data: Vec<u8>,
    }

    #[derive(Debug, Deserialize)]
    struct NodeViewFailurePayload {
        code: u16,
        message: String,
        data: Vec<u8>,
    }

    #[derive(Debug, Deserialize)]
    struct NodeChainHead {
        chain_id: u64,
        block_height: u64,
        block_hash: [u8; 32],
        timestamp_msecs: u64,
        genesis_hash: [u8; 32],
    }

    #[derive(Debug, Deserialize)]
    struct NodeBlock {
        number: u64,
        epoch: u64,
        slot: u64,
        hash: [u8; 32],
        prev_hash: [u8; 32],
        state_hash: [u8; 32],
        tx_root: [u8; 32],
        tx_count: u32,
        timestamp: u64,
    }

    #[test]
    fn reexports_packed_instruction_length_constants() {
        assert_eq!(MIN_PACKED_INSTRUCTION_LEN, 3);
        assert_eq!(MAX_PACKED_INSTRUCTION_LEN, 64 * 1024);
    }

    #[test]
    fn query_wire_types_match_node_layout() {
        let resource_hash = ResourceHash::new([3_u8; 18]);
        let resource_wire = postcard::to_allocvec(&resource_hash).unwrap();
        let node_resource_hash: [u8; 18] = postcard::from_bytes(&resource_wire).unwrap();
        assert_eq!(node_resource_hash, [3_u8; 18]);

        let block = Block {
            number: 8,
            epoch: 9,
            slot: 10,
            hash: TxHash::new([8_u8; 32]),
            prev_hash: TxHash::new([7_u8; 32]),
            timestamp: 456,
            state_hash: B256::new([3_u8; 32]),
            tx_root: TxHash::new([6_u8; 32]),
            tx_count: 1,
        };
        let block_wire = postcard::to_allocvec(&block).unwrap();
        let node_block: NodeBlock = postcard::from_bytes(&block_wire).unwrap();
        assert_eq!(node_block.number, 8);
        assert_eq!(node_block.epoch, 9);
        assert_eq!(node_block.slot, 10);
        assert_eq!(node_block.hash, [8_u8; 32]);
        assert_eq!(node_block.prev_hash, [7_u8; 32]);
        assert_eq!(node_block.timestamp, 456);
        assert_eq!(node_block.state_hash, [3_u8; 32]);
        assert_eq!(node_block.tx_root, *block.tx_root.as_array());
        assert_eq!(node_block.tx_count, 1);

        let history = TransactionHistory {
            stamp: 42,
            instructions: Vec::new(),
            receipt: TransactionReceipt {
                tx_id: [6_u8; 12],
                tx_hash: TxHash::new([7_u8; 32]),
                state: 1,
                access_resource_changes: vec![(resource_hash, vec![1], vec![2])],
                events: vec![EventData {
                    event_index: 0,
                    type_tag: 9,
                    data: vec![1, 2, 3],
                }],
                error: None,
                gas_charged: 73,
            },
        };
        let history_wire = postcard::to_allocvec(&history).unwrap();
        let node_history: NodeTransactionHistory = postcard::from_bytes(&history_wire).unwrap();
        assert_eq!(node_history.stamp, 42);
        assert!(node_history.instructions.is_empty());
        assert_eq!(node_history.receipt.tx_id, [6_u8; 12]);
        assert_eq!(node_history.receipt.tx_hash, [7_u8; 32]);
        assert_eq!(node_history.receipt.state, 1);
        assert_eq!(node_history.receipt.access_resource_changes, vec![(
            [3_u8; 18],
            vec![1],
            vec![2]
        )]);
        assert_eq!(node_history.receipt.events.len(), 1);
        assert_eq!(node_history.receipt.events[0].event_index, 0);
        assert_eq!(node_history.receipt.events[0].type_tag, 9);
        assert_eq!(node_history.receipt.events[0].data, vec![1, 2, 3]);
        assert_eq!(node_history.receipt.error, None);
        assert_eq!(node_history.receipt.gas_charged, 73);
    }

    #[test]
    fn view_failure_payload_matches_node_layout() {
        let failure = TxErrorResp {
            code: 7,
            message: "rejected".to_string(),
            data: vec![1, 2, 3],
        };

        let wire = postcard::to_allocvec(&failure).unwrap();
        let node_failure: NodeViewFailurePayload = postcard::from_bytes(&wire).unwrap();

        assert_eq!(node_failure.code, 7);
        assert_eq!(node_failure.message, "rejected");
        assert_eq!(node_failure.data, vec![1, 2, 3]);
    }

    #[test]
    fn query_payloads_match_node_layout() {
        let chain_head = ChainHead {
            chain_id: ChainId::new(900_000_001),
            block_height: 8,
            block_hash: TxHash::new([7_u8; 32]),
            timestamp_msecs: 456,
            genesis_hash: [9; 32].into(),
        };
        let chain_head_wire = postcard::to_allocvec(&chain_head).unwrap();
        let node_chain_head: NodeChainHead = postcard::from_bytes(&chain_head_wire).unwrap();
        assert_eq!(node_chain_head.chain_id, 900_000_001);
        assert_eq!(node_chain_head.block_height, 8);
        assert_eq!(node_chain_head.block_hash, [7_u8; 32]);
        assert_eq!(node_chain_head.timestamp_msecs, 456);
        assert_eq!(node_chain_head.genesis_hash, [9; 32]);

        let address = Address::from_bytes(&[3_u8; 20]).unwrap();
        let account = AccountView {
            address,
            threshold: 1,
            signers: vec![crate::AccountSignerView {
                index: 7,
                weight: 1,
                identity: crate::SignerIdentity::Ed25519([5; 32]),
            }],
        };
        let mut account_wire = postcard::to_allocvec(&address).unwrap();
        account_wire.extend_from_slice(&[1, 1, 7, 1, 1]); // Threshold, count, index, weight, identity tag.
        account_wire.extend_from_slice(&[5; 32]);
        assert_eq!(
            postcard::from_bytes::<AccountView>(&account_wire).unwrap(),
            account
        );

        let request = EventsByTxHashRequest {
            tx_hash: TxHash::new([7_u8; 32]),
            type_tag_filter: Some(9),
        };
        let request_wire = postcard::to_allocvec(&request).unwrap();
        assert_eq!(
            postcard::from_bytes::<EventsByTxHashRequest>(&request_wire).unwrap(),
            request
        );

        let response = EventsByTxHashResponse {
            events: vec![EventEntry {
                block_height: 8,
                tx_hash: TxHash::new([7_u8; 32]),
                tx_index: 1,
                event_index: 2,
                type_tag: 9,
                data: vec![4, 5],
            }],
        };
        let response_wire = postcard::to_allocvec(&response).unwrap();
        assert_eq!(
            postcard::from_bytes::<EventsByTxHashResponse>(&response_wire).unwrap(),
            response
        );
    }
}

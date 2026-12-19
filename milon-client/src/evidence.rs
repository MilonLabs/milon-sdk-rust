//! Canonical committed block evidence shared by HTTP and gRPC invoke clients.

use crate::{
    TransactionMetadataEvent, TransactionMetadataResource, TxHistory,
    client::SdkMethod,
    provider::{Provider, RawBytes, TxIdentifierParam},
    types::ApiFailure,
};
use bytes::Bytes;
use serde::{Deserialize, Serialize, de::DeserializeOwned};

const BATCH_SIZE: u32 = 16;

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct CommittedBlock {
    pub number: u64,
    pub epoch: u64,
    pub slot: u64,
    pub hash: [u8; 32],
    pub prev_hash: [u8; 32],
    pub state_hash: [u8; 32],
    pub membership_hash: [u8; 32],
    pub tx_root: [u8; 32],
    pub tx_count: u32,
    pub timestamp: u64,
}

#[derive(Debug, thiserror::Error)]
pub enum BlockEvidenceError {
    #[error("committed block has an unexpected height")]
    Height,
    #[error("committed block header hash mismatch")]
    BlockHash,
    #[error("complete ordered transaction history is unavailable")]
    HistoryCount,
    #[error("transaction history position mismatch")]
    Position,
    #[error("transaction history root mismatch")]
    TransactionRoot,
    #[error("invalid chain evidence encoding: {0}")]
    Wire(#[from] postcard::Error),
    #[error("unsupported transaction history: {0}")]
    History(String),
    #[error("chain evidence RPC failed: {0}")]
    Rpc(#[from] crate::client::RpcClientError),
    #[error("resource evidence hash or path mismatch")]
    Resource,
}

pub type MetadataHistory = TxHistory<TransactionMetadataResource, TransactionMetadataEvent>;

#[derive(Debug)]
pub struct CanonicalHistory {
    /// Exact node Postcard bytes covered by the block's transaction root.
    pub bytes: Bytes,
    pub transaction: MetadataHistory,
}

impl CommittedBlock {
    /// Computes the canonical node header hash for an explicitly selected chain.
    pub fn header_hash(&self, chain_id: u64) -> [u8; 32] {
        let fields: [&[u8]; 9] = [
            &chain_id.to_be_bytes(),
            &self.number.to_be_bytes(),
            &self.epoch.to_be_bytes(),
            &self.slot.to_be_bytes(),
            &self.prev_hash,
            &self.tx_root,
            &self.tx_count.to_be_bytes(),
            &self.state_hash,
            &self.membership_hash,
        ];
        milon_crypto::hash32(b"milon.block.header.v2", fields)
    }

    pub fn verify(&self, chain_id: u64, height: u64) -> Result<(), BlockEvidenceError> {
        if self.number != height {
            return Err(BlockEvidenceError::Height);
        }
        if self.hash != self.header_hash(chain_id) {
            return Err(BlockEvidenceError::BlockHash);
        }
        Ok(())
    }

    pub fn verify_transactions<'a>(
        &self,
        histories: impl IntoIterator<Item = &'a [u8]>,
    ) -> Result<(), BlockEvidenceError> {
        let leaves: Vec<_> = histories.into_iter().map(history_leaf).collect();
        if leaves.len() != self.tx_count as usize {
            return Err(BlockEvidenceError::HistoryCount);
        }
        if merkle(leaves) != self.tx_root {
            return Err(BlockEvidenceError::TransactionRoot);
        }
        Ok(())
    }
}

fn history_leaf(raw: &[u8]) -> [u8; 32] {
    milon_crypto::hash32_one_part(b"milon.tx-history.leaf.v1", raw)
}

pub fn transaction_root<'a>(histories: impl IntoIterator<Item = &'a [u8]>) -> [u8; 32] {
    merkle(histories.into_iter().map(history_leaf).collect())
}

fn merkle(mut leaves: Vec<[u8; 32]>) -> [u8; 32] {
    if leaves.is_empty() {
        return *milon_crypto::hash32_hasher(b"milon.tx-merkle.empty.v1")
            .finalize()
            .as_bytes();
    }
    let padding = *milon_crypto::hash32_hasher(b"milon.tx-merkle.pad.v1")
        .finalize()
        .as_bytes();
    while leaves.len() > 1 {
        for index in 0..leaves.len().div_ceil(2) {
            let left = &leaves[2 * index];
            let right = leaves.get(2 * index + 1).unwrap_or(&padding);
            leaves[index] = milon_crypto::hash32(b"milon.tx-merkle.node.v1", [left, right]);
        }
        leaves.truncate(leaves.len().div_ceil(2));
    }
    leaves[0]
}

/// Fetches a complete header from a pinned provider.
pub async fn committed_header(
    node: &impl Provider,
    chain_id: u64,
    height: u64,
) -> Result<CommittedBlock, BlockEvidenceError> {
    let raw: RawBytes = node
        .root()
        .client()
        .request(SdkMethod::GetBlockByHeight, height)
        .await?;
    let (header, trailing) = postcard::take_from_bytes::<CommittedBlock>(&raw.0)?;
    if !trailing.is_empty() {
        return Err(BlockEvidenceError::Wire(
            postcard::Error::DeserializeBadEncoding,
        ));
    }
    header.verify(chain_id, height)?;
    Ok(header)
}

/// Fetches complete block histories from one pinned provider, preserving exact
/// bytes and checking each transaction position and the commitment before return.
pub async fn committed_histories(
    node: &impl Provider,
    header: &CommittedBlock,
) -> Result<Vec<CanonicalHistory>, BlockEvidenceError> {
    let mut histories = Vec::new();
    let mut start = 0;
    while start < header.tx_count {
        let end = start.saturating_add(BATCH_SIZE).min(header.tx_count);
        let ids: Vec<_> = (start..end)
            .map(|index| TxIdentifierParam::from_id(transaction_position(header.number, index)))
            .collect();
        let result: RawBytes = node
            .root()
            .client()
            .request(SdkMethod::BatchGetTransactionByHash, ids)
            .await?;
        let batch = decode_batch(Bytes::from(result.0), (end - start) as usize)?;
        for (index, record) in (start..end).zip(batch) {
            if record.transaction.receipt.tx_id.to_bytes()
                != transaction_position(header.number, index)
            {
                return Err(BlockEvidenceError::Position);
            }
            histories.push(record);
        }
        start = end;
    }
    header.verify_transactions(histories.iter().map(|record| record.bytes.as_ref()))?;
    Ok(histories)
}

fn transaction_position(height: u64, index: u32) -> [u8; 12] {
    let mut id = [0; 12];
    id[..8].copy_from_slice(&height.to_be_bytes());
    id[8..].copy_from_slice(&index.to_be_bytes());
    id
}

fn decode_batch(
    bytes: Bytes,
    expected: usize,
) -> Result<Vec<CanonicalHistory>, BlockEvidenceError> {
    let mut input = bytes.as_ref();
    if take::<usize>(&mut input)? != expected {
        return Err(BlockEvidenceError::HistoryCount);
    }
    let mut results = Vec::with_capacity(expected);
    for _ in 0..expected {
        match take::<u32>(&mut input)? {
            0 => {
                let start = bytes.len() - input.len();
                let (transaction, remaining) = crate::idls::decode_metadata_prefix(input)
                    .map_err(|error| BlockEvidenceError::History(error.to_string()))?;
                input = remaining;
                results.push(CanonicalHistory {
                    bytes: bytes.slice(start..bytes.len() - input.len()),
                    transaction,
                });
            },
            1 => {
                let _: ApiFailure = take(&mut input)?;
                return Err(BlockEvidenceError::HistoryCount);
            },
            _ => {
                return Err(BlockEvidenceError::Wire(
                    postcard::Error::DeserializeBadEncoding,
                ));
            },
        }
    }
    if !input.is_empty() {
        return Err(BlockEvidenceError::Wire(
            postcard::Error::DeserializeBadEncoding,
        ));
    }
    Ok(results)
}

fn take<T: DeserializeOwned>(bytes: &mut &[u8]) -> Result<T, postcard::Error> {
    let (value, remaining) = postcard::take_from_bytes(bytes)?;
    *bytes = remaining;
    Ok(value)
}

/// Checks an external access value against its hash and validates the resource layout.
pub fn verified_access_value(
    expected: [u8; 32],
    returned: [u8; 32],
    bytes: &[u8],
) -> Result<(u64, &[u8]), BlockEvidenceError> {
    if expected != returned || blake3::hash(bytes).as_bytes() != &expected {
        return Err(BlockEvidenceError::Resource);
    }
    let (type_tag, body) = postcard::take_from_bytes(bytes)?;
    crate::idls::validate_metadata_resource(type_tag, body)
        .map_err(|error| BlockEvidenceError::History(error.to_string()))?;
    Ok((type_tag, body))
}

/// Node-compatible resource key for a path consisting entirely of Bytes32 segments.
pub fn resource_key(resource_type: [u8; 2], components: &[[u8; 32]]) -> [u8; 18] {
    let mut hasher = milon_crypto::hash32_hasher(b"milon.resource-id.v1");
    hasher.update(&resource_type);
    for component in components {
        hasher.update(&[5]);
        hasher.update(component);
    }
    let mut key = [0; 18];
    key[..2].copy_from_slice(&resource_type);
    key[2..].copy_from_slice(&hasher.finalize().as_bytes()[..16]);
    key
}

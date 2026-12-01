//! Decodes the node's Postcard block response into the SDK block summary.

use crate::{ApiFailure, Block, ProviderError, TxHistoryInclusionProof};
use milon_primitives::TxHash;
use serde::{Deserialize, de::DeserializeOwned};

#[derive(Deserialize)]
struct NodeBlock {
    number: u64,
    epoch: u64,
    slot: u64,
    hash: TxHash,
    prev_hash: TxHash,
    state_hash: TxHash,
    _membership_hash: TxHash,
    tx_root: TxHash,
    tx_count: u32,
    timestamp: u64,
}

impl From<NodeBlock> for Block {
    fn from(block: NodeBlock) -> Self {
        Self {
            number: block.number,
            epoch: block.epoch,
            slot: block.slot,
            hash: block.hash,
            prev_hash: block.prev_hash,
            state_hash: block.state_hash,
            tx_root: block.tx_root,
            tx_count: block.tx_count,
            timestamp: block.timestamp,
        }
    }
}

#[derive(Deserialize)]
struct NodeTransactionProof {
    block: NodeBlock,
    index: u32,
    siblings: Vec<TxHash>,
    history: Vec<u8>,
}

impl From<NodeTransactionProof> for TxHistoryInclusionProof {
    fn from(proof: NodeTransactionProof) -> Self {
        Self {
            block: proof.block.into(),
            index: proof.index,
            siblings: proof.siblings,
            history: proof.history,
        }
    }
}

fn decode_with_legacy<Current: DeserializeOwned, Legacy: DeserializeOwned>(
    body: &[u8],
    convert: impl FnOnce(Current) -> Legacy,
) -> Result<Legacy, postcard::Error> {
    let current_error = match postcard::take_from_bytes::<Current>(body) {
        Ok((value, [])) => return Ok(convert(value)),
        Ok(_) => postcard::Error::DeserializeBadEncoding,
        Err(error) => error,
    };

    // Legacy node headers use the SDK summary layout.
    match postcard::take_from_bytes(body) {
        Ok((block, [])) => Ok(block),
        _ => Err(current_error),
    }
}

pub(crate) fn decode(body: &[u8]) -> Result<Block, postcard::Error> {
    decode_with_legacy(body, |block: NodeBlock| block.into())
}

pub(crate) fn decode_proof(body: &[u8]) -> Result<TxHistoryInclusionProof, postcard::Error> {
    decode_with_legacy(body, |proof: NodeTransactionProof| proof.into())
}

pub(crate) fn decode_batch_proofs(
    body: &[u8],
) -> Result<Vec<Result<TxHistoryInclusionProof, ApiFailure>>, postcard::Error> {
    decode_with_legacy(
        body,
        |proofs: Vec<Result<NodeTransactionProof, ApiFailure>>| {
            proofs
                .into_iter()
                .map(|proof| proof.map(Into::into))
                .collect()
        },
    )
}

pub(crate) fn decode_batch(
    results: Vec<Result<Vec<u8>, ApiFailure>>,
) -> Result<Vec<Result<Block, ApiFailure>>, ProviderError> {
    results
        .into_iter()
        .map(|result| match result {
            Ok(bytes) => decode(&bytes).map(Ok).map_err(ProviderError::Decode),
            Err(error) => Ok(Err(error)),
        })
        .collect()
}

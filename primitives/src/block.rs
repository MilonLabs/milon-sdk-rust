//! Defines the SDK block summary used by providers and local storage.

use crate::{B256, TxHash};
use serde::{Deserialize, Serialize};
use std::fmt::{Display, Formatter};

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Block {
    pub number: u64,
    pub epoch: u64,
    pub slot: u64,
    pub hash: TxHash,
    pub prev_hash: TxHash,
    pub state_hash: B256,
    pub tx_root: TxHash,
    pub tx_count: u32,
    pub timestamp: u64,
}

impl Display for Block {
    fn fmt(&self, f: &mut Formatter<'_>) -> std::fmt::Result {
        write!(
            f,
            "Block {{ number: {}, epoch: {}, slot: {}, hash: {}, prev_hash: {}, state_hash: {}, tx_root: {}, tx_count: {}, timestamp: {} }}",
            self.number,
            self.epoch,
            self.slot,
            self.hash,
            self.prev_hash,
            self.state_hash,
            self.tx_root,
            self.tx_count,
            self.timestamp
        )
    }
}

#[cfg(test)]
mod tests {
    use super::Block;
    use crate::{B256, TxHash};

    #[test]
    fn state_hash_is_a_b256() {
        let block = Block {
            number: 8,
            epoch: 9,
            slot: 10,
            hash: TxHash::new([8_u8; 32]),
            prev_hash: TxHash::new([7_u8; 32]),
            state_hash: B256::new([3_u8; 32]),
            tx_root: TxHash::new([6_u8; 32]),
            tx_count: 1,
            timestamp: 456,
        };

        assert_eq!(block.state_hash, B256::new([3_u8; 32]));
    }

    #[test]
    fn display_contains_all_block_fields() {
        let block = Block {
            number: 8,
            epoch: 9,
            slot: 10,
            hash: TxHash::new([8_u8; 32]),
            prev_hash: TxHash::new([7_u8; 32]),
            state_hash: B256::new([3_u8; 32]),
            tx_root: TxHash::new([6_u8; 32]),
            tx_count: 1,
            timestamp: 456,
        };

        assert_eq!(
            block.to_string(),
            format!(
                "Block {{ number: 8, epoch: 9, slot: 10, hash: {}, prev_hash: {}, state_hash: {}, tx_root: {}, tx_count: 1, timestamp: 456 }}",
                block.hash, block.prev_hash, block.state_hash, block.tx_root
            )
        );
    }
}

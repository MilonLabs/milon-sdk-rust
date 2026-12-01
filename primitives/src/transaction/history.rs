//! Defines SDK transaction history responses with node-compatible wire layout.

use crate::{PackedInstruction, ResourceHash, TxHash};
use serde::{Deserialize, Serialize};
use std::fmt::{self, Display, Formatter};

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct TransactionHistory {
    pub stamp: u64,
    pub instructions: Vec<PackedInstruction>,
    pub receipt: TransactionReceipt,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct TransactionReceipt {
    pub tx_id: [u8; 12],
    pub tx_hash: TxHash,
    pub state: u8,
    pub access_resource_changes: Vec<(ResourceHash, Vec<u8>, Vec<u8>)>,
    pub events: Vec<EventData>,
    pub error: Option<u16>,
    pub gas_charged: u64,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct EventData {
    pub event_index: u32,
    pub type_tag: u64,
    pub data: Vec<u8>,
}

impl Display for TransactionHistory {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> fmt::Result {
        write!(
            formatter,
            "TransactionHistory {{ stamp: {}, instructions: {:?}, receipt: {} }}",
            self.stamp, self.instructions, self.receipt
        )
    }
}

impl Display for TransactionReceipt {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> fmt::Result {
        write!(
            formatter,
            "TransactionReceipt {{ tx_id: {:?}, tx_hash: {}, state: {}, access_resource_changes: {:?}, events: {:?}, error: {:?}, gas_charged: {} }}",
            self.tx_id,
            self.tx_hash,
            self.state,
            self.access_resource_changes,
            self.events,
            self.error,
            self.gas_charged
        )
    }
}

impl Display for EventData {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> fmt::Result {
        write!(
            formatter,
            "EventData {{ event_index: {}, type_tag: {}, data: {:?} }}",
            self.event_index, self.type_tag, self.data
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{ResourceHash, TxHash};
    use std::fmt::{Debug, Display};

    fn assert_display_matches<T: Debug + Display>(value: &T, expected: String) {
        assert_eq!(value.to_string(), expected);
    }

    #[test]
    fn transaction_history_structs_implement_display() {
        let history = TransactionHistory {
            stamp: 42,
            instructions: Vec::new(),
            receipt: TransactionReceipt {
                tx_id: [6_u8; 12],
                tx_hash: TxHash::new([7_u8; 32]),
                state: 1,
                access_resource_changes: vec![(ResourceHash::new([3_u8; 18]), vec![1], vec![2])],
                events: vec![EventData {
                    event_index: 0,
                    type_tag: 9,
                    data: vec![1, 2, 3],
                }],
                error: None,
                gas_charged: 73,
            },
        };
        assert_display_matches(
            &history,
            format!(
                "TransactionHistory {{ stamp: {}, instructions: {:?}, receipt: {} }}",
                history.stamp, history.instructions, history.receipt
            ),
        );

        let receipt = TransactionReceipt {
            tx_id: [6_u8; 12],
            tx_hash: TxHash::new([7_u8; 32]),
            state: 1,
            access_resource_changes: vec![(ResourceHash::new([3_u8; 18]), vec![1], vec![2])],
            events: Vec::new(),
            error: Some(7),
            gas_charged: 73,
        };
        assert_display_matches(
            &receipt,
            format!(
                "TransactionReceipt {{ tx_id: {:?}, tx_hash: {}, state: {}, access_resource_changes: {:?}, events: {:?}, error: {:?}, gas_charged: {} }}",
                receipt.tx_id,
                receipt.tx_hash,
                receipt.state,
                receipt.access_resource_changes,
                receipt.events,
                receipt.error,
                receipt.gas_charged
            ),
        );

        let event = EventData {
            event_index: 0,
            type_tag: 9,
            data: vec![1, 2, 3],
        };
        assert_display_matches(
            &event,
            format!(
                "EventData {{ event_index: {}, type_tag: {}, data: {:?} }}",
                event.event_index, event.type_tag, event.data
            ),
        );
    }
}

use super::{AccessRecord, Address, B96, B256, TxFailure};
use serde::{Deserialize, Serialize};

/// An account authorization requirement reported by transaction simulation.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SignerRequirement {
    pub address: Address,
    /// The account must provide current FN-DSA signatures meeting its required weight.
    pub requires_pq_signature: bool,
}

/// Flat execution receipt together with simulation-only signing requirements.
/// Legacy responses have no signing metadata and return an empty `signers` list.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SimulationReceipt<Resource, Event> {
    pub tx_id: B96,
    pub tx_hash: B256,
    pub state: u8,
    pub access: Vec<AccessRecord<Resource>>,
    pub events: Vec<Event>,
    pub error: Option<TxFailure>,
    pub gas_charged: u64,
    pub signers: Vec<SignerRequirement>,
}

impl<Resource: std::fmt::Debug, Event: std::fmt::Debug> std::fmt::Display
    for SimulationReceipt<Resource, Event>
{
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(
            formatter,
            "SimulationReceipt {{ tx_id: {}, tx_hash: {}, state: {}, access: {:?}, events: {:?}, error: {:?}, gas_charged: {}, signers: {:?} }}",
            self.tx_id,
            self.tx_hash,
            self.state,
            self.access,
            self.events,
            self.error,
            self.gas_charged,
            self.signers
        )
    }
}

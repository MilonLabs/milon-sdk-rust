//! Mutable, wallet-independent transaction requests.

use crate::ProviderError;
use milon_idl_core::{GasPayment, SigningMode, WriteMethod};
use milon_primitives::{
    Address, ChainId, MAX_IX_COUNT, PackedInstruction, SigningPlan, Transaction,
};

/// A transaction before remote metadata and optional signing have been applied.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TransactionRequest {
    chain_id: Option<ChainId>,
    stamp: Option<u64>,
    payer: Option<Address>,
    instructions: Vec<PackedInstruction>,
    signing_plan: Option<SigningPlan>,
    signing_mode: SigningMode,
    gas_payment: Option<GasPayment>,
    signer_addresses: Option<Vec<Address>>,
    voted: bool,
}

impl Default for TransactionRequest {
    fn default() -> Self {
        Self {
            chain_id: None,
            stamp: None,
            payer: None,
            instructions: Vec::new(),
            signing_plan: None,
            signing_mode: SigningMode::PayerAndInstructions,
            gas_payment: None,
            signer_addresses: None,
            voted: false,
        }
    }
}

impl TransactionRequest {
    /// Creates a request containing the supplied instructions.
    ///
    /// The instruction count must be within the protocol limits.
    pub fn new(instructions: Vec<PackedInstruction>) -> Result<Self, ProviderError> {
        validate_instruction_count(&instructions)?;
        Ok(Self {
            instructions,
            ..Self::default()
        })
    }

    /// Creates a request from an IDL write method and applies its signing mode.
    pub fn from_method<M>(method: M) -> Result<Self, ProviderError>
    where
        M: WriteMethod,
    {
        let signer_addresses = method.signer_addresses();
        let mut request = Self::new(vec![method.pack()?])?;
        request.signer_addresses = signer_addresses;
        request.gas_payment = Some(M::GAS_PAYMENT);
        request.signing_mode = M::SIGNING_MODE;
        Ok(request)
    }

    /// Sets the chain ID.
    #[must_use]
    pub fn with_chain_id(mut self, chain_id: ChainId) -> Self {
        self.chain_id = Some(chain_id);
        self
    }

    /// Sets the transaction stamp.
    #[must_use]
    pub fn with_stamp(mut self, stamp: u64) -> Self {
        self.stamp = Some(stamp);
        self
    }

    /// Sets the payer address.
    #[must_use]
    pub fn with_payer(mut self, payer: Address) -> Self {
        self.payer = Some(payer);
        self
    }

    /// Sets the signing plan.
    #[must_use]
    pub fn with_signing_plan(mut self, signing_plan: SigningPlan) -> Self {
        self.signing_plan = Some(signing_plan);
        self
    }

    /// Returns the configured chain ID, if any.
    pub const fn chain_id(&self) -> Option<ChainId> {
        self.chain_id
    }

    /// Returns the configured transaction stamp, if any.
    pub const fn stamp(&self) -> Option<u64> {
        self.stamp
    }

    /// Returns the configured payer address, if any.
    pub const fn payer(&self) -> Option<Address> {
        self.payer
    }

    /// Returns the packed instructions in this request.
    pub fn instructions(&self) -> &[PackedInstruction] {
        &self.instructions
    }

    /// Returns the signing plan, if one has been configured.
    pub fn signing_plan(&self) -> Option<&SigningPlan> {
        self.signing_plan.as_ref()
    }

    /// Returns the signing mode associated with this request.
    pub const fn signing_mode(&self) -> SigningMode {
        self.signing_mode
    }

    /// Returns the gas payment policy for a request created from a typed method.
    pub const fn gas_payment(&self) -> Option<GasPayment> {
        self.gas_payment
    }

    /// Returns the business signer addresses for a method with explicit roles.
    pub fn signer_addresses(&self) -> Option<&[Address]> {
        self.signer_addresses.as_deref()
    }

    /// Marks this request as a voted transaction.
    pub fn set_voted(&mut self) {
        self.voted = true;
    }

    /// Returns whether this request is marked as voted.
    pub const fn is_voted(&self) -> bool {
        self.voted
    }

    /// Sets the chain ID only when the request does not already contain one.
    pub fn set_chain_id(&mut self, chain_id: ChainId) {
        if self.chain_id.is_none() {
            self.chain_id = Some(chain_id);
        }
    }

    /// Sets the transaction stamp only when the request does not already contain one.
    pub fn set_stamp(&mut self, stamp: u64) {
        if self.stamp.is_none() {
            self.stamp = Some(stamp);
        }
    }

    /// Sets the payer only when the request does not already contain one.
    pub fn set_payer(&mut self, payer: Address) {
        if self.payer.is_none() {
            self.payer = Some(payer);
        }
    }

    /// Removes and returns the signing plan, if present.
    pub fn take_signing_plan(&mut self) -> Option<SigningPlan> {
        self.signing_plan.take()
    }

    /// Converts this request into a transaction after validating required metadata.
    ///
    /// Fails when the chain ID or stamp is missing, the instruction count is
    /// invalid, or the payer conflicts with the signing plan.
    pub fn into_transaction(self) -> Result<Transaction, ProviderError> {
        let chain_id = self.chain_id.ok_or(ProviderError::IncompleteTransaction)?;
        let stamp = self.stamp.ok_or(ProviderError::IncompleteTransaction)?;
        validate_instruction_count(&self.instructions)?;
        if let Some(plan) = &self.signing_plan
            && self.payer.is_some_and(|payer| Some(payer) != plan.payer())
        {
            return Err(ProviderError::InvalidTransactionRequest {
                reason: "payer does not match signing plan payer".to_owned(),
            });
        }
        Ok(Transaction::new_with_stamp(
            chain_id,
            stamp,
            self.payer,
            self.instructions,
        ))
    }
}

fn validate_instruction_count(instructions: &[PackedInstruction]) -> Result<(), ProviderError> {
    if instructions.is_empty() {
        return Err(ProviderError::InvalidTransactionRequest {
            reason: "transaction must contain at least one instruction".to_owned(),
        });
    }
    if instructions.len() > MAX_IX_COUNT {
        return Err(ProviderError::InvalidTransactionRequest {
            reason: format!(
                "too many instructions: {} > {MAX_IX_COUNT}",
                instructions.len()
            ),
        });
    }
    Ok(())
}

/// A request either still needs filling or has become a concrete transaction.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum SendableTransaction {
    Request(TransactionRequest),
    Transaction(Transaction),
}

impl SendableTransaction {
    /// Returns the request variant, or `None` for a completed transaction.
    pub const fn as_request(&self) -> Option<&TransactionRequest> {
        match self {
            Self::Request(request) => Some(request),
            Self::Transaction(_) => None,
        }
    }

    /// Returns the completed transaction variant, or `None` for an incomplete request.
    pub const fn as_transaction(&self) -> Option<&Transaction> {
        match self {
            Self::Request(_) => None,
            Self::Transaction(transaction) => Some(transaction),
        }
    }
}

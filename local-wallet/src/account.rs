//! Defines locally managed single-signature and multisignature wallet accounts.

use crate::{LocalSigner, Result, Signer, WalletError};
use milon_crypto::{Address, PublicKey};
use std::sync::Arc;

const MAX_TOTAL_WEIGHT: u16 = 255;

/// A local signer assigned to one multisignature bitmap slot.
#[derive(Clone)]
pub struct MultisigSlot {
    index: u8,
    weight: u8,
    signer: Arc<LocalSigner>,
}

impl MultisigSlot {
    /// Assigns a local signer to a multisignature bitmap slot with weight `1`.
    pub fn new(index: u8, signer: impl Into<Arc<LocalSigner>>) -> Self {
        Self {
            index,
            weight: 1,
            signer: signer.into(),
        }
    }

    /// Assigns a local signer with an explicit voting weight.
    pub fn with_weight(index: u8, weight: u8, signer: impl Into<Arc<LocalSigner>>) -> Self {
        Self {
            index,
            weight,
            signer: signer.into(),
        }
    }

    /// Returns the multisignature bitmap slot index.
    pub const fn index(&self) -> u8 {
        self.index
    }

    /// Returns the slot voting weight.
    pub const fn weight(&self) -> u8 {
        self.weight
    }

    /// Returns the signer assigned to this slot.
    pub fn signer(&self) -> &LocalSigner {
        &self.signer
    }
}

/// A locally managed on-chain multisignature account.
#[derive(Clone)]
pub struct MultisigAccount {
    owner: Address,
    threshold: u8,
    slots: Vec<MultisigSlot>,
}

impl MultisigAccount {
    /// Creates and validates a multisignature account definition.
    pub fn new(owner: Address, threshold: u8, mut slots: Vec<MultisigSlot>) -> Result<Self> {
        if owner.is_app_reserved() {
            return Err(WalletError::AppReservedAddress(owner));
        }

        slots.sort_unstable_by_key(MultisigSlot::index);
        let mut total_weight = 0u16;
        for (position, slot) in slots.iter().enumerate() {
            if slot.weight == 0 {
                return Err(WalletError::InvalidSlotWeight(slot.weight));
            }
            if slot.index >= 64 {
                return Err(WalletError::InvalidSlot(slot.index));
            }
            if position > 0 && slots[position - 1].index == slot.index {
                return Err(WalletError::DuplicateSlot(slot.index));
            }
            total_weight += u16::from(slot.weight);
        }
        if total_weight > MAX_TOTAL_WEIGHT {
            return Err(WalletError::WeightSumExceeded(total_weight));
        }
        if threshold == 0 || u16::from(threshold) > total_weight {
            return Err(WalletError::InvalidThreshold {
                threshold,
                total_weight,
            });
        }

        Ok(Self {
            owner,
            threshold,
            slots,
        })
    }

    /// Returns the on-chain account owner address.
    pub const fn owner(&self) -> Address {
        self.owner
    }

    /// Returns the minimum required signing weight.
    pub const fn threshold(&self) -> u8 {
        self.threshold
    }

    /// Returns signer slots in ascending bitmap index order.
    pub fn slots(&self) -> &[MultisigSlot] {
        &self.slots
    }

    /// Selects the minimal slot set whose weights sum to at least [`Self::threshold`].
    ///
    /// Higher-weight slots are preferred; ties break by lower index. Returned slots are
    /// sorted by index for stable `sig_bit` encoding.
    pub fn slots_for_signing(&self) -> Vec<&MultisigSlot> {
        let mut ordered: Vec<_> = self.slots.iter().collect();
        ordered.sort_by(|a, b| {
            b.weight()
                .cmp(&a.weight())
                .then_with(|| a.index().cmp(&b.index()))
        });
        let mut picked = Vec::new();
        let mut sum = 0u8;
        for slot in ordered {
            picked.push(slot);
            sum = sum.saturating_add(slot.weight());
            if sum >= self.threshold {
                break;
            }
        }
        picked.sort_by_key(|slot| slot.index());
        picked
    }
}

#[derive(Clone)]
#[allow(dead_code)] // Variants are consumed through the crate-internal lookup by the signing layer.
pub(crate) enum WalletAccount {
    Single(Arc<LocalSigner>),
    Multisig(MultisigAccount),
}

impl WalletAccount {
    pub(crate) fn signer_by_public_key(&self, public_key: &PublicKey) -> Option<&LocalSigner> {
        match self {
            Self::Single(signer) => (signer.public_key() == public_key).then_some(signer),
            Self::Multisig(multisig) => multisig
                .slots()
                .iter()
                .map(MultisigSlot::signer)
                .find(|signer| signer.public_key() == public_key),
        }
    }

    pub(crate) const fn is_multisig(&self) -> bool {
        matches!(self, Self::Multisig(_))
    }
}

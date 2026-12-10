//! Defines explicit account authorization plans for transaction signing.

use crate::{Result, Signer, WalletError, account::WalletAccount};
use milon_crypto::{Address, PublicKey};
use milon_primitives::{Bitmap64, SignerIdentity};
use std::collections::BTreeSet;

/// One signer returned by the on-chain account signer query.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct AccountSigner {
    identity: SignerIdentity,
    index: u8,
    weight: u8,
}

impl AccountSigner {
    /// Creates a signer snapshot using its current chain slot and weight.
    pub fn new(identity: impl Into<SignerIdentity>, index: u8, weight: u8) -> Self {
        Self {
            identity: identity.into(),
            index,
            weight,
        }
    }

    /// Returns the on-chain signer identity.
    pub const fn identity(&self) -> &SignerIdentity {
        &self.identity
    }

    /// Returns the current on-chain bitmap index.
    pub const fn index(&self) -> u8 {
        self.index
    }

    /// Returns the current on-chain signer weight.
    pub const fn weight(&self) -> u8 {
        self.weight
    }
}

/// Current account metadata returned by the on-chain signer query.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct AccountSigners {
    bitmap: Bitmap64,
    threshold: u8,
    signers: Vec<AccountSigner>,
}

impl AccountSigners {
    /// Creates an account snapshot from the account and signer view outputs.
    pub const fn new(bitmap: Bitmap64, threshold: u8, signers: Vec<AccountSigner>) -> Self {
        Self {
            bitmap,
            threshold,
            signers,
        }
    }

    /// Returns the on-chain signer occupancy bitmap.
    pub const fn bitmap(&self) -> Bitmap64 {
        self.bitmap
    }

    /// Returns the required signer weight.
    pub const fn threshold(&self) -> u8 {
        self.threshold
    }

    /// Returns the current signer entries.
    pub fn signers(&self) -> &[AccountSigner] {
        &self.signers
    }
}

/// A signer selected from a resolved on-chain account snapshot.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PreparedSigner {
    /// Public key of the selected signer.
    pub public_key: PublicKey,
    /// On-chain bitmap index of the selected signer.
    pub index: u8,
}

/// Result of resolving one signing-plan authorization.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub enum AuthorizationResolution {
    /// The authorization has not been resolved yet.
    #[default]
    Unresolved,
    /// The authorized account does not exist on chain.
    Missing,
    /// The local signer keys selected for this authorization.
    Present(Vec<PreparedSigner>),
}

/// A signing plan after account signer positions have been resolved.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PreparedSigningPlan {
    intent: milon_primitives::SigningPlan,
    resolutions: Vec<AuthorizationResolution>,
}

/// Supplies an intent and its optional account-resolution results to the wallet.
pub trait SigningPlanInput {
    /// Returns the transaction intent being signed.
    fn intent(&self) -> &milon_primitives::SigningPlan;
    /// Returns account-resolution results aligned with the intent authorizations.
    fn resolutions(&self) -> &[AuthorizationResolution];
}

impl PreparedSigningPlan {
    pub(crate) fn new(
        intent: milon_primitives::SigningPlan,
        resolutions: Vec<AuthorizationResolution>,
    ) -> Self {
        Self {
            intent,
            resolutions,
        }
    }

    pub(crate) fn intent(&self) -> &milon_primitives::SigningPlan {
        &self.intent
    }

    /// Returns the default payer declared by the prepared intent.
    pub fn payer(&self) -> Option<Address> {
        self.intent.payer()
    }

    pub(crate) fn resolutions(&self) -> &[AuthorizationResolution] {
        &self.resolutions
    }
}

impl SigningPlanInput for PreparedSigningPlan {
    fn intent(&self) -> &milon_primitives::SigningPlan {
        self.intent()
    }

    fn resolutions(&self) -> &[AuthorizationResolution] {
        self.resolutions()
    }
}

impl SigningPlanInput for milon_primitives::SigningPlan {
    fn intent(&self) -> &milon_primitives::SigningPlan {
        self
    }

    fn resolutions(&self) -> &[AuthorizationResolution] {
        const EMPTY: &[AuthorizationResolution] = &[];
        EMPTY
    }
}

#[derive(Clone, Copy)]
pub(crate) enum SignerSelection {
    FullThreshold,
    AvailableWeight,
    SingleMember,
}

pub(crate) fn select_chain_signers(
    owner: Address,
    account: &WalletAccount,
    snapshot: &AccountSigners,
    selection: SignerSelection,
) -> Result<Vec<PreparedSigner>> {
    if snapshot.threshold() == 0 {
        return Err(WalletError::InvalidAccountSnapshot(owner));
    }
    let mut indices = BTreeSet::new();
    let mut rebuilt_bitmap = Bitmap64::default();
    for signer in snapshot.signers() {
        if signer.weight() == 0
            || signer.index() >= Bitmap64::BITS
            || !indices.insert(signer.index())
        {
            return Err(WalletError::InvalidAccountSnapshot(owner));
        }
        rebuilt_bitmap = rebuilt_bitmap.set(signer.index());
    }
    if rebuilt_bitmap != snapshot.bitmap() {
        return Err(WalletError::InvalidAccountSnapshot(owner));
    }

    let mut candidates = snapshot
        .signers()
        .iter()
        .filter_map(|signer| {
            let public_key = signer.identity().public_key();
            let local = account.signer_by_public_key(&public_key)?;
            Some((signer, local.public_key()))
        })
        .collect::<Vec<_>>();
    candidates.sort_unstable_by(|(left, _), (right, _)| {
        right
            .weight()
            .cmp(&left.weight())
            .then_with(|| left.index().cmp(&right.index()))
    });

    let mut selected = Vec::new();
    let mut available = 0u16;
    for (signer, public_key) in candidates {
        available += u16::from(signer.weight());
        selected.push(PreparedSigner {
            public_key: *public_key,
            index: signer.index(),
        });
        if matches!(selection, SignerSelection::SingleMember)
            || available >= u16::from(snapshot.threshold())
        {
            break;
        }
    }
    if available == 0
        || (matches!(selection, SignerSelection::FullThreshold)
            && available < u16::from(snapshot.threshold()))
    {
        return Err(WalletError::InsufficientSignerWeight {
            owner,
            available,
            threshold: snapshot.threshold(),
        });
    }
    selected.sort_unstable_by_key(|signer| signer.index);
    Ok(selected)
}

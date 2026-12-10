//! Wallet-independent signing intent for Milon transactions.

use milon_crypto::Address;

/// The instruction and optional payer authority assigned to one account.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct AccountAuthorization {
    pub owner: Address,
    pub instruction_indices: Vec<u8>,
    pub authorize_payer: bool,
}

impl AccountAuthorization {
    /// Creates authorization for an account and instruction bitmap.
    /// Creates an instruction-only authorization for an account owner.
    pub const fn new(owner: Address, instruction_indices: Vec<u8>) -> Self {
        Self {
            owner,
            instruction_indices,
            authorize_payer: false,
        }
    }

    /// Sets bit 63 for this account. If the account is not the default payer,
    /// it claims gas for every chargeable instruction it authorizes.
    #[must_use]
    pub const fn with_payer(mut self) -> Self {
        self.authorize_payer = true;
        self
    }
}

/// The complete set of account authorizations needed to sign a transaction.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SigningPlan {
    payer: Option<Address>,
    authorizations: Vec<AccountAuthorization>,
}

impl SigningPlan {
    /// Creates an empty signing plan for the payer.
    /// Creates an empty signing plan for the declared payer.
    pub const fn new(payer: Address) -> Self {
        Self {
            payer: Some(payer),
            authorizations: Vec::new(),
        }
    }

    /// Creates a plan with no default payer. Accounts can pay for their own
    /// instructions by combining instruction authorization with the payer bit.
    pub const fn without_default_payer() -> Self {
        Self {
            payer: None,
            authorizations: Vec::new(),
        }
    }

    /// Appends one account authorization to the plan.
    #[must_use]
    pub fn authorize(mut self, authorization: AccountAuthorization) -> Self {
        self.authorizations.push(authorization);
        self
    }

    /// Ensures that the declared payer authorization carries payer authority.
    #[must_use]
    pub fn ensure_payer_authorization(mut self) -> Self {
        let Some(payer) = self.payer else { return self };
        if let Some(authorization) = self
            .authorizations
            .iter_mut()
            .find(|authorization| authorization.owner == payer)
        {
            authorization.authorize_payer = true;
        } else {
            self.authorizations
                .push(AccountAuthorization::new(payer, Vec::new()).with_payer());
        }
        self
    }

    /// Returns the default transaction payer, if configured.
    pub const fn payer(&self) -> Option<Address> {
        self.payer
    }

    /// Returns account authorizations in signing order.
    pub fn authorizations(&self) -> &[AccountAuthorization] {
        &self.authorizations
    }

    /// Returns authorization owners in signing order.
    pub fn authorization_owners(&self) -> impl Iterator<Item = Address> + '_ {
        self.authorizations
            .iter()
            .map(|authorization| authorization.owner)
    }
}

#[cfg(test)]
mod tests {
    use super::{AccountAuthorization, SigningPlan};
    use milon_crypto::Address;

    #[test]
    fn ensure_payer_authorization_adds_payer_bit_to_existing_owner() {
        let payer = Address::from_bytes(&[1; 20]).expect("address");
        let plan = SigningPlan::new(payer)
            .authorize(AccountAuthorization::new(payer, vec![0]))
            .ensure_payer_authorization();

        assert!(plan.authorizations()[0].authorize_payer);
    }

    #[test]
    fn ensure_payer_authorization_adds_empty_payer_entry_when_missing() {
        let payer = Address::from_bytes(&[1; 20]).expect("address");
        let owner = Address::from_bytes(&[2; 20]).expect("address");
        let plan = SigningPlan::new(payer)
            .authorize(AccountAuthorization::new(owner, vec![0]))
            .ensure_payer_authorization();

        assert_eq!(plan.authorizations().len(), 2);
        assert_eq!(plan.authorizations()[1].owner, payer);
        assert!(plan.authorizations()[1].authorize_payer);
    }
}

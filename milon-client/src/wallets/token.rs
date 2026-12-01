//! Wallet-bound token provider conveniences.

use crate::{ClientResult, idls::token, wallets::WalletProvider};
use milon_crypto::Address;
use milon_primitives::{Signer, TxHash};
use milon_provider::Provider;

impl<P> WalletProvider<P>
where
    P: Provider,
{
    pub async fn create_token(
        &self,
        token: Signer,
        metadata: token::Metadata,
    ) -> ClientResult<TxHash> {
        let owner = self.wallet.default_account();
        self.submit(token::Create {
            token,
            owner,
            metadata,
        })
        .await
    }

    pub async fn abandon_owner(&self, token: Address) -> ClientResult<TxHash> {
        self.submit(token::AbandonOwner { token }).await
    }

    pub async fn transfer_owner(&self, token: Address, to: Address) -> ClientResult<TxHash> {
        self.submit(token::TransferOwner { token, to }).await
    }

    pub async fn abandon_freezer(&self, token: Address) -> ClientResult<TxHash> {
        self.submit(token::AbandonFreezer { token }).await
    }

    pub async fn transfer_freezer(&self, token: Address, to: Address) -> ClientResult<TxHash> {
        self.submit(token::TransferFreezer { token, to }).await
    }

    pub async fn mint(&self, token: Address, to: Address, amount: u64) -> ClientResult<TxHash> {
        self.submit(token::Mint { token, to, amount }).await
    }

    pub async fn mint_batch(
        &self,
        token: Address,
        to: Vec<Address>,
        amount: Vec<u64>,
    ) -> ClientResult<TxHash> {
        self.submit(token::MintBatch { token, to, amount }).await
    }

    pub async fn burn(&self, token: Address, amount: u64) -> ClientResult<TxHash> {
        let holder = Signer::new(self.wallet.default_account());
        self.submit(token::Burn {
            holder,
            token,
            amount,
        })
        .await
    }

    pub async fn transfer(&self, token: Address, to: Address, amount: u64) -> ClientResult<TxHash> {
        let from = Signer::new(self.wallet.default_account());
        self.submit(token::Transfer {
            from,
            token,
            to,
            amount,
        })
        .await
    }

    pub async fn transfer_with_tag(
        &self,
        token: Address,
        to: Address,
        amount: u64,
        tag: u32,
    ) -> ClientResult<TxHash> {
        let from = Signer::new(self.wallet.default_account());
        self.submit(token::TransferWithTag {
            from,
            token,
            to,
            amount,
            tag,
        })
        .await
    }

    pub async fn transfer_batch(
        &self,
        token: Address,
        to: Vec<Address>,
        amount: Vec<u64>,
    ) -> ClientResult<TxHash> {
        let from = Signer::new(self.wallet.default_account());
        self.submit(token::TransferBatch {
            from,
            token,
            to,
            amount,
        })
        .await
    }

    pub async fn freeze(
        &self,
        token: Address,
        holder: Address,
        amount: u64,
    ) -> ClientResult<TxHash> {
        self.submit(token::Freeze {
            token,
            holder,
            amount,
        })
        .await
    }

    pub async fn unfreeze(
        &self,
        token: Address,
        holder: Address,
        amount: u64,
    ) -> ClientResult<TxHash> {
        self.submit(token::Unfreeze {
            token,
            holder,
            amount,
        })
        .await
    }

    pub async fn approve(
        &self,
        token: Address,
        spender: Address,
        amount: u64,
    ) -> ClientResult<TxHash> {
        let owner = Signer::new(self.wallet.default_account());
        self.submit(token::Approve {
            owner,
            token,
            spender,
            amount,
        })
        .await
    }

    pub async fn revoke(&self, token: Address, spender: Address) -> ClientResult<TxHash> {
        let owner = Signer::new(self.wallet.default_account());
        self.submit(token::Revoke {
            owner,
            token,
            spender,
        })
        .await
    }

    pub async fn transfer_from(
        &self,
        token: Address,
        from: Address,
        amount: u64,
    ) -> ClientResult<TxHash> {
        let spender = Signer::new(self.wallet.default_account());
        self.submit(token::TransferFrom {
            spender,
            token,
            from,
            amount,
        })
        .await
    }

    pub async fn set_icon(&self, token: Address, icon_url: String) -> ClientResult<TxHash> {
        self.submit(token::SetIcon { token, icon_url }).await
    }

    // pub async fn create_token_with_compliance(
    //     &self,
    //     token: Signer,
    //     owner: Address,
    //     metadata: token::Metadata,
    //     required_credential_issuer: Address,
    //     required_credential_schema: String,
    // ) -> ClientResult<TxHash> {
    //     self.submit(token::CreateWithCompliance {
    //         token,
    //         owner,
    //         metadata,
    //         required_credential_issuer,
    //         required_credential_schema,
    //     })
    //     .await
    // }

    pub async fn set_compliance_mode(
        &self,
        token: Address,
        mode: token::ComplianceMode,
    ) -> ClientResult<TxHash> {
        self.submit(token::SetComplianceMode { token, mode }).await
    }

	pub async fn add_compliance_requirement(
		&self,
		token: Address,
		credential_ids: Vec<String>,
	) -> ClientResult<TxHash> {
		self.submit(token::AddComplianceRequirement {
			token,
			credential_ids,
        })
        .await
    }

	pub async fn remove_compliance_requirement(
		&self,
		token: Address,
		credential_ids: Vec<String>,
	) -> ClientResult<TxHash> {
		self.submit(token::RemoveComplianceRequirement {
			token,
			credential_ids,
        })
        .await
    }

    pub async fn clear_compliance_requirements(&self, token: Address) -> ClientResult<TxHash> {
        self.submit(token::ClearComplianceRequirements { token })
            .await
    }

    pub async fn claim_faucet(&self) -> ClientResult<TxHash> {
        let claimer = Signer::new(self.wallet().default_account());
        self.submit(token::ClaimFaucet { claimer }).await
    }

    pub async fn balance_of(&self, token: Address, account: Address) -> ClientResult<u64> {
        self.view(token::BalanceOf { token, account }).await
    }

    pub async fn frozen_of(&self, token: Address, account: Address) -> ClientResult<u64> {
        self.view(token::FrozenOf { token, account }).await
    }

    pub async fn approval_of(
        &self,
        token: Address,
        owner: Address,
        spender: Address,
    ) -> ClientResult<u64> {
        self.view(token::ApprovalOf {
            token,
            owner,
            spender,
        })
        .await
    }

    pub async fn total_supply(&self, token: Address) -> ClientResult<u64> {
        self.view(token::TotalSupply { token }).await
    }

    pub async fn metadata(&self, token: Address) -> ClientResult<token::Metadata> {
        self.view(token::GetMetadata { token }).await
    }

	pub async fn compliance_config(&self, token: Address) -> ClientResult<token::Compliance> {
		self.view(token::GetCompliance { token }).await
    }

    pub async fn faucet_cooldown_remaining(&self, account: Address) -> ClientResult<u64> {
        self.view(token::FaucetCooldownRemaining { account }).await
    }
}

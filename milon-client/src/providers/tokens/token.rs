//! Token application provider extension.

use crate::{AppProviderError, ClientResult, idls::token, providers::MethodProvider};
use milon_crypto::Address;
use milon_primitives::{FixedBytes, Signer, TxHash};
use std::future::Future;

/// Adds fungible-token operations to a provider.
#[allow(
    clippy::too_many_lines,
    reason = "Keep the established token methods in one extension trait so callers need only one trait import"
)]
pub trait TokenProviderExt: MethodProvider {
    /// Creates a token with the supplied owner and metadata.
    fn create_token<'a>(
        &'a self,
        owner: Address,
        metadata: token::Metadata,
    ) -> impl Future<Output = ClientResult<TxHash>> + Send + 'a
    where
        Self: Sized + crate::providers::WalletEnabledProvider,
    {
        let token = Signer::new(self.wallet().default_account());
        async move {
            self.send_wallet_method(token::Create {
                token,
                owner,
                metadata,
            })
            .await
        }
    }

    /// Permanently renounces token ownership.
    fn abandon_owner<'a>(
        &'a self,
        token: Address,
    ) -> impl Future<Output = ClientResult<TxHash>> + Send + 'a
    where
        Self: Sized + crate::providers::WalletEnabledProvider,
    {
        async move { self.send_wallet_method(token::AbandonOwner { token }).await }
    }

    /// Transfers token ownership to an address.
    fn transfer_owner<'a>(
        &'a self,
        token: Address,
        to: Address,
    ) -> impl Future<Output = ClientResult<TxHash>> + Send + 'a
    where
        Self: Sized + crate::providers::WalletEnabledProvider,
    {
        async move {
            self.send_wallet_method(token::TransferOwner { token, to })
                .await
        }
    }

    /// Permanently renounces the token freezer role.
    fn abandon_freezer<'a>(
        &'a self,
        token: Address,
    ) -> impl Future<Output = ClientResult<TxHash>> + Send + 'a
    where
        Self: Sized + crate::providers::WalletEnabledProvider,
    {
        async move {
            self.send_wallet_method(token::AbandonFreezer { token })
                .await
        }
    }

    /// Transfers the token freezer role to an address.
    fn transfer_freezer<'a>(
        &'a self,
        token: Address,
        to: Address,
    ) -> impl Future<Output = ClientResult<TxHash>> + Send + 'a
    where
        Self: Sized + crate::providers::WalletEnabledProvider,
    {
        async move {
            self.send_wallet_method(token::TransferFreezer { token, to })
                .await
        }
    }

    /// Mints tokens to an address.
    fn mint<'a>(
        &'a self,
        token: Address,
        to: Address,
        amount: u64,
    ) -> impl Future<Output = ClientResult<TxHash>> + Send + 'a
    where
        Self: Sized + crate::providers::WalletEnabledProvider,
    {
        async move {
            self.send_wallet_method(token::Mint { token, to, amount })
                .await
        }
    }

    /// Mints tokens to multiple recipients.
    fn mint_batch<'a>(
        &'a self,
        token: Address,
        to: Vec<Address>,
        amount: Vec<u64>,
    ) -> impl Future<Output = ClientResult<TxHash>> + Send + 'a
    where
        Self: Sized + crate::providers::WalletEnabledProvider,
    {
        async move {
            self.send_wallet_method(token::MintBatch { token, to, amount })
                .await
        }
    }

    /// Burns tokens held by the wallet account.
    fn burn<'a>(
        &'a self,
        token: Address,
        amount: u64,
    ) -> impl Future<Output = ClientResult<TxHash>> + Send + 'a
    where
        Self: Sized + crate::providers::WalletEnabledProvider,
    {
        let holder = Signer::new(self.wallet().default_account());
        async move {
            self.send_wallet_method(token::Burn {
                holder,
                token,
                amount,
            })
            .await
        }
    }

    /// Transfers tokens from the wallet account.
    fn transfer<'a>(
        &'a self,
        token: Address,
        to: Address,
        amount: u64,
    ) -> impl Future<Output = ClientResult<TxHash>> + Send + 'a
    where
        Self: Sized + crate::providers::WalletEnabledProvider,
    {
        let from = Signer::new(self.wallet().default_account());
        async move {
            self.send_wallet_method(token::Transfer {
                from,
                token,
                to,
                amount,
            })
            .await
        }
    }

    // /// Transfers tokens from the wallet account with an application tag.
    // fn transfer_with_tag<'a>(
    //     &'a self,
    //     token: Address,
    //     to: Address,
    //     amount: u64,
    //     tag: u32,
    // ) -> impl Future<Output = ClientResult<TxHash>> + Send + 'a
    // where
    //     Self: Sized + crate::providers::WalletEnabledProvider,
    // {
    //     let from = Signer::new(self.wallet().default_account());
    //     async move {
    //         self.send_wallet_method(token::TransferWithTag {
    //             from,
    //             token,
    //             to,
    //             amount,
    //             tag,
    //         })
    //         .await
    //     }
    // }

    /// Transfers tokens from the wallet account to multiple recipients.
    fn transfer_batch<'a>(
        &'a self,
        token: Address,
        to: Vec<Address>,
        amount: Vec<u64>,
    ) -> impl Future<Output = ClientResult<TxHash>> + Send + 'a
    where
        Self: Sized + crate::providers::WalletEnabledProvider,
    {
        let from = Signer::new(self.wallet().default_account());
        async move {
            self.send_wallet_method(token::TransferBatch {
                from,
                token,
                to,
                amount,
            })
            .await
        }
    }

    /// Freezes a holder's tokens; the token freezer is selected by the transaction signer.
    fn freeze<'a>(
        &'a self,
        token: Address,
        holder: Address,
        amount: u64,
    ) -> impl Future<Output = ClientResult<TxHash>> + Send + 'a
    where
        Self: Sized + crate::providers::WalletEnabledProvider,
    {
        async move {
            self.send_wallet_method(token::Freeze {
                token,
                holder,
                amount,
            })
            .await
        }
    }

    /// Unfreezes a holder's tokens; the token freezer is selected by the transaction signer.
    fn unfreeze<'a>(
        &'a self,
        token: Address,
        holder: Address,
        amount: u64,
    ) -> impl Future<Output = ClientResult<TxHash>> + Send + 'a
    where
        Self: Sized + crate::providers::WalletEnabledProvider,
    {
        async move {
            self.send_wallet_method(token::Unfreeze {
                token,
                holder,
                amount,
            })
            .await
        }
    }

    /// Approves a spender for a token allowance.
    fn approve<'a>(
        &'a self,
        token: Address,
        spender: Address,
        amount: u64,
    ) -> impl Future<Output = ClientResult<TxHash>> + Send + 'a
    where
        Self: Sized + crate::providers::WalletEnabledProvider,
    {
        let owner = Signer::new(self.wallet().default_account());
        async move {
            self.send_wallet_method(token::Approve {
                owner,
                token,
                spender,
                amount,
            })
            .await
        }
    }

    /// Revokes a spender's token allowance.
    fn revoke<'a>(
        &'a self,
        token: Address,
        spender: Address,
    ) -> impl Future<Output = ClientResult<TxHash>> + Send + 'a
    where
        Self: Sized + crate::providers::WalletEnabledProvider,
    {
        let owner = Signer::new(self.wallet().default_account());
        async move {
            self.send_wallet_method(token::Revoke {
                owner,
                token,
                spender,
            })
            .await
        }
    }

    /// Transfers tokens using an allowance granted to the wallet account.
    fn transfer_from<'a>(
        &'a self,
        token: Address,
        from: Address,
        amount: u64,
    ) -> impl Future<Output = ClientResult<TxHash>> + Send + 'a
    where
        Self: Sized + crate::providers::WalletEnabledProvider,
    {
        let spender = Signer::new(self.wallet().default_account());
        async move {
            self.send_wallet_method(token::TransferFrom {
                spender,
                token,
                from,
                amount,
            })
            .await
        }
    }

    /// Sets the token icon URL.
    fn set_icon<'a>(
        &'a self,
        token: Address,
        icon_url: String,
    ) -> impl Future<Output = ClientResult<TxHash>> + Send + 'a
    where
        Self: Sized + crate::providers::WalletEnabledProvider,
    {
        async move {
            self.send_wallet_method(token::SetIcon { token, icon_url })
                .await
        }
    }

    /// Creates a token with compliance configuration using a Base58 credential ID.
    fn create_token_with_compliance<'a>(
        &'a self,
        token: Signer,
        owner: Address,
        metadata: token::Metadata,
        credential_id: String,
    ) -> impl Future<Output = ClientResult<TxHash>> + Send + 'a
    where
        Self: Sized + crate::providers::WalletEnabledProvider,
    {
        async move {
            self.send_wallet_method(token::CreateWithCompliance {
                token,
                owner,
                metadata,
                credential_id: parse_credential_id(&credential_id)?,
            })
            .await
        }
    }

    /// Enables or disables token compliance mode.
    fn set_compliance_mode<'a>(
        &'a self,
        token: Address,
        mode: token::ComplianceMode,
    ) -> impl Future<Output = ClientResult<TxHash>> + Send + 'a
    where
        Self: Sized + crate::providers::WalletEnabledProvider,
    {
        async move {
            self.send_wallet_method(token::SetComplianceMode { token, mode })
                .await
        }
    }

    /// Adds Base58 credential IDs as compliance requirements.
    fn add_compliance_requirement<'a>(
        &'a self,
        token: Address,
        credential_ids: Vec<String>,
    ) -> impl Future<Output = ClientResult<TxHash>> + Send + 'a
    where
        Self: Sized + crate::providers::WalletEnabledProvider,
    {
        async move {
            self.send_wallet_method(token::AddComplianceRequirement {
                token,
                credential_ids: credential_ids
                    .iter()
                    .map(|credential| parse_credential_id(credential))
                    .collect::<ClientResult<_>>()?,
            })
            .await
        }
    }

    /// Removes Base58 credential IDs from the compliance requirements.
    fn remove_compliance_requirement<'a>(
        &'a self,
        token: Address,
        credential_ids: Vec<String>,
    ) -> impl Future<Output = ClientResult<TxHash>> + Send + 'a
    where
        Self: Sized + crate::providers::WalletEnabledProvider,
    {
        async move {
            self.send_wallet_method(token::RemoveComplianceRequirement {
                token,
                credential_ids: credential_ids
                    .iter()
                    .map(|credential| parse_credential_id(credential))
                    .collect::<ClientResult<_>>()?,
            })
            .await
        }
    }

    /// Removes all compliance requirements from a token.
    fn clear_compliance_requirements<'a>(
        &'a self,
        token: Address,
    ) -> impl Future<Output = ClientResult<TxHash>> + Send + 'a
    where
        Self: Sized + crate::providers::WalletEnabledProvider,
    {
        async move {
            self.send_wallet_method(token::ClearComplianceRequirements { token })
                .await
        }
    }

    /// Returns a holder's token balance.
    fn balance_of<'a>(
        &'a self,
        token: Address,
        account: Address,
    ) -> impl Future<Output = ClientResult<u64>> + Send + 'a
    where
        Self: Sized,
    {
        async move { self.call_view(token::BalanceOf { token, account }).await }
    }

    /// Returns a holder's frozen token balance.
    fn frozen_of<'a>(
        &'a self,
        token: Address,
        account: Address,
    ) -> impl Future<Output = ClientResult<u64>> + Send + 'a
    where
        Self: Sized,
    {
        async move { self.call_view(token::FrozenOf { token, account }).await }
    }

    /// Returns a token allowance.
    fn approval_of<'a>(
        &'a self,
        token: Address,
        owner: Address,
        spender: Address,
    ) -> impl Future<Output = ClientResult<u64>> + Send + 'a
    where
        Self: Sized,
    {
        async move {
            self.call_view(token::ApprovalOf {
                token,
                owner,
                spender,
            })
            .await
        }
    }

    /// Returns a token's total supply.
    fn total_supply<'a>(
        &'a self,
        token: Address,
    ) -> impl Future<Output = ClientResult<u64>> + Send + 'a
    where
        Self: Sized,
    {
        async move { self.call_view(token::TotalSupply { token }).await }
    }

    /// Returns token metadata.
    fn metadata<'a>(
        &'a self,
        token: Address,
    ) -> impl Future<Output = ClientResult<token::Metadata>> + Send + 'a
    where
        Self: Sized,
    {
        async move { self.call_view(token::GetMetadata { token }).await }
    }

    /// Returns token compliance configuration.
    fn compliance_config<'a>(
        &'a self,
        token: Address,
    ) -> impl Future<Output = ClientResult<token::Compliance>> + Send + 'a
    where
        Self: Sized,
    {
        async move { self.call_view(token::GetCompliance { token }).await }
    }

    /// Claims the token faucet allocation for the wallet account.
    fn claim_faucet<'a>(&'a self) -> impl Future<Output = ClientResult<TxHash>> + Send + 'a
    where
        Self: Sized + crate::providers::WalletEnabledProvider,
    {
        async move {
            let claimer = Signer::new(self.wallet().default_account());
            self.send_wallet_method(token::ClaimFaucet { claimer })
                .await
        }
    }

    /// Returns the remaining faucet cooldown for an account.
    fn faucet_cooldown_remaining<'a>(
        &'a self,
        account: Address,
    ) -> impl Future<Output = ClientResult<u64>> + Send + 'a
    where
        Self: Sized,
    {
        async move {
            self.call_view(token::FaucetCooldownRemaining { account })
                .await
        }
    }

    /// Claims the faucet and returns the remaining cooldown in the same operation.
    fn claim_faucet_with_cooldown_remaining<'a>(
        &'a self,
    ) -> impl Future<Output = ClientResult<Option<TxHash>>> + Send + 'a
    where
        Self: Sized + crate::providers::WalletEnabledProvider,
    {
        let account = self.wallet().default_account();
        async move {
            let remaining = self
                .call_view(token::FaucetCooldownRemaining { account })
                .await?;
            if remaining == 0 {
                Ok(Some(self.claim_faucet().await?))
            } else {
                Ok(None)
            }
        }
    }
}

impl<T> TokenProviderExt for T where T: MethodProvider {}

fn parse_credential_id(value: &str) -> ClientResult<[u8; 16]> {
    FixedBytes::from_bs58(value)
        .map(FixedBytes::into_array)
        .map_err(|_| AppProviderError::InvalidCredentialId)
}

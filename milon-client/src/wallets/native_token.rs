//! Wallet-bound MIL token provider conveniences.

use crate::{ClientResult, WalletProvider, idls::token, providers::NATIVE_TOKEN};
use milon_crypto::Address;
use milon_primitives::TxHash;
use milon_provider::Provider;

impl<P> WalletProvider<P>
where
    P: Provider,
{
    pub async fn mil_transfer(&self, to: Address, amount: u64) -> ClientResult<TxHash> {
        self.transfer(NATIVE_TOKEN, to, amount).await
    }

    pub async fn mil_transfer_with_tag(
        &self,
        to: Address,
        amount: u64,
        tag: u32,
    ) -> ClientResult<TxHash> {
        self.transfer_with_tag(NATIVE_TOKEN, to, amount, tag).await
    }

    pub async fn mil_transfer_batch(
        &self,
        to: Vec<Address>,
        amount: Vec<u64>,
    ) -> ClientResult<TxHash> {
        self.transfer_batch(NATIVE_TOKEN, to, amount).await
    }

    pub async fn mil_transfer_from(&self, from: Address, amount: u64) -> ClientResult<TxHash> {
        self.transfer_from(NATIVE_TOKEN, from, amount).await
    }

    pub async fn mil_approve(&self, spender: Address, amount: u64) -> ClientResult<TxHash> {
        self.approve(NATIVE_TOKEN, spender, amount).await
    }

    pub async fn mil_revoke(&self, spender: Address) -> ClientResult<TxHash> {
        self.revoke(NATIVE_TOKEN, spender).await
    }

    pub async fn mil_balance_of(&self, account: Address) -> ClientResult<u64> {
        self.balance_of(NATIVE_TOKEN, account).await
    }

    pub async fn mil_frozen_of(&self, account: Address) -> ClientResult<u64> {
        self.frozen_of(NATIVE_TOKEN, account).await
    }

    pub async fn mil_approval_of(&self, owner: Address, spender: Address) -> ClientResult<u64> {
        self.approval_of(NATIVE_TOKEN, owner, spender).await
    }

    pub async fn mil_total_supply(&self) -> ClientResult<u64> {
        self.total_supply(NATIVE_TOKEN).await
    }

    pub async fn mil_metadata(&self) -> ClientResult<token::Metadata> {
        self.metadata(NATIVE_TOKEN).await
    }
}

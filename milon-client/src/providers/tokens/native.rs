//! MIL token provider conveniences.

use crate::{ClientResult, idls::token, providers::TokenProviderExt};
use milon_crypto::Address;
use milon_primitives::TxHash;
use milon_provider::Provider;
use std::future::Future;

/// Address used by the native MIL token methods.
pub const NATIVE_TOKEN: Address = Address {
    digest: [
        0x18, 0xC0, 0x6A, 0x68, 0x95, 0x94, 0x2A, 0x9A, 0xF0, 0x19, 0x1B, 0x02, 0x32, 0x46, 0x2D,
        0x6F, 0x7C, 0x40, 0x00, 0x00,
    ],
};

/// Canonical string representation of the native MIL token address.
pub const NATIVE_TOKEN_ADDRESS: &str = "M11on1111111111111111111111";

/// Adds native MIL token operations to a token provider.
pub trait NativeTokenProviderExt: TokenProviderExt {
    /// Transfers native MIL to an address.
    fn mil_transfer<'a>(
        &'a self,
        to: Address,
        amount: u64,
    ) -> impl Future<Output = ClientResult<TxHash>> + Send + 'a
    where
        Self: Sized + crate::providers::WalletEnabledProvider,
    {
        async move { self.transfer(NATIVE_TOKEN, to, amount).await }
    }

    // /// Transfers native MIL with an application tag.
    // fn mil_transfer_with_tag<'a>(
    //     &'a self,
    //     to: Address,
    //     amount: u64,
    //     tag: u32,
    // ) -> impl Future<Output = ClientResult<TxHash>> + Send + 'a
    // where
    //     Self: Sized + crate::providers::WalletEnabledProvider,
    // {
    //     async move { self.transfer_with_tag(NATIVE_TOKEN, to, amount, tag).await }
    // }

    /// Transfers native MIL to multiple recipients.
    fn mil_transfer_batch<'a>(
        &'a self,
        to: Vec<Address>,
        amount: Vec<u64>,
    ) -> impl Future<Output = ClientResult<TxHash>> + Send + 'a
    where
        Self: Sized + crate::providers::WalletEnabledProvider,
    {
        async move { self.transfer_batch(NATIVE_TOKEN, to, amount).await }
    }

    /// Transfers native MIL from an account authorized by the wallet.
    fn mil_transfer_from<'a>(
        &'a self,
        from: Address,
        amount: u64,
    ) -> impl Future<Output = ClientResult<TxHash>> + Send + 'a
    where
        Self: Sized + crate::providers::WalletEnabledProvider,
    {
        async move { self.transfer_from(NATIVE_TOKEN, from, amount).await }
    }

    /// Approves a spender to use native MIL.
    fn mil_approve<'a>(
        &'a self,
        spender: Address,
        amount: u64,
    ) -> impl Future<Output = ClientResult<TxHash>> + Send + 'a
    where
        Self: Sized + crate::providers::WalletEnabledProvider,
    {
        async move { self.approve(NATIVE_TOKEN, spender, amount).await }
    }

    /// Revokes a spender's native MIL allowance.
    fn mil_revoke<'a>(
        &'a self,
        spender: Address,
    ) -> impl Future<Output = ClientResult<TxHash>> + Send + 'a
    where
        Self: Sized + crate::providers::WalletEnabledProvider,
    {
        async move { self.revoke(NATIVE_TOKEN, spender).await }
    }

    /// Returns an account's native MIL balance.
    fn mil_balance_of<'a>(
        &'a self,
        account: Address,
    ) -> impl Future<Output = ClientResult<u64>> + Send + 'a
    where
        Self: Sized,
    {
        async move { self.balance_of(NATIVE_TOKEN, account).await }
    }

    /// Returns an account's frozen native MIL balance.
    fn mil_frozen_of<'a>(
        &'a self,
        account: Address,
    ) -> impl Future<Output = ClientResult<u64>> + Send + 'a
    where
        Self: Sized,
    {
        async move { self.frozen_of(NATIVE_TOKEN, account).await }
    }

    /// Returns a native MIL allowance.
    fn mil_approval_of<'a>(
        &'a self,
        owner: Address,
        spender: Address,
    ) -> impl Future<Output = ClientResult<u64>> + Send + 'a
    where
        Self: Sized,
    {
        async move { self.approval_of(NATIVE_TOKEN, owner, spender).await }
    }

    /// Returns the native MIL total supply.
    fn mil_total_supply<'a>(&'a self) -> impl Future<Output = ClientResult<u64>> + Send + 'a
    where
        Self: Sized,
    {
        async move { self.total_supply(NATIVE_TOKEN).await }
    }

    /// Returns native MIL token metadata.
    fn mil_metadata<'a>(&'a self) -> impl Future<Output = ClientResult<token::Metadata>> + Send + 'a
    where
        Self: Sized,
    {
        async move { self.metadata(NATIVE_TOKEN).await }
    }
}

impl<T> NativeTokenProviderExt for T where T: Provider + TokenProviderExt {}

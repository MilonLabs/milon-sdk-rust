use super::{AccountProviderExt, AccountSignerList};
use crate::AppProviderError;
use milon_crypto::Address;
use milon_local_wallet::{AccountSigner, AccountSigners};
use milon_provider::ProviderError;
use std::{
    collections::{BTreeMap, BTreeSet},
    fmt::Debug,
    future::Future,
};

/// Resolves on-chain multisignature accounts into their signer snapshots.
pub trait AccountResolver: Clone + Debug + Send + Sync + 'static {
    /// Resolves signer information for the supplied account owners.
    fn resolve<'a, P>(
        &'a self,
        provider: &'a P,
        owners: &'a [Address],
    ) -> impl Future<Output = Result<BTreeMap<Address, Option<AccountSigners>>, ProviderError>> + Send + 'a
    where
        P: super::MethodProvider;
}

#[derive(Clone, Debug, Default)]
/// Resolves account signer information through provider RPC calls.
pub struct RpcAccountResolver;

impl AccountResolver for RpcAccountResolver {
    fn resolve<'a, P>(
        &'a self,
        provider: &'a P,
        owners: &'a [Address],
    ) -> impl Future<Output = Result<BTreeMap<Address, Option<AccountSigners>>, ProviderError>> + Send + 'a
    where
        P: super::MethodProvider,
    {
        async move {
            let mut unique = BTreeSet::new();
            let owners = owners
                .iter()
                .copied()
                .filter(|owner| unique.insert(*owner))
                .collect::<Vec<_>>();
            let results = provider
                .list_accounts_signers(owners.clone())
                .await
                .map_err(filler_error)?;
            if results.len() != owners.len() {
                return Err(filler_error(AppProviderError::AccountSignerBatchLength {
                    expected: owners.len(),
                    actual: results.len(),
                }));
            }

            let mut snapshots = BTreeMap::new();
            for (owner, result) in owners.into_iter().zip(results) {
                let snapshot = match result {
                    Ok((account, signers)) => Some(AccountSigners::new(
                        account.bitmap,
                        account.threshold,
                        signers
                            .into_iter()
                            .map(|(identity, index, weight)| {
                                AccountSigner::new(identity, index, weight)
                            })
                            .collect(),
                    )),
                    Err(error) if error.code == Some(256) => None,
                    Err(error) => {
                        return Err(filler_error(AppProviderError::AccountSignerLookup {
                            owner,
                            code: error.code,
                            message: error.message,
                        }));
                    },
                };
                snapshots.insert(owner, snapshot);
            }
            Ok(snapshots)
        }
    }
}

fn filler_error(error: impl Into<AppProviderError>) -> ProviderError {
    ProviderError::Filler {
        name: "RpcAccountResolver",
        source: Box::new(error.into()),
    }
}

#[allow(dead_code)]
fn _account_type_is_used(_: AccountSignerList) {}

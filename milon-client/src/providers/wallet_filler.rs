use super::account_resolver::{AccountResolver, RpcAccountResolver};
use milon_crypto::Address;
use milon_idl_core::SigningMode;
use milon_local_wallet::{
    AccountAuthorization, AccountSigners, LocalWallet, PreparedSigningPlan, SigningPlan,
    WalletError,
};
use milon_primitives::{AccountSignature, Transaction};
use milon_provider::{
    Provider, ProviderError, SendableTransaction, TerminalTxFiller, TransactionRequest,
};
use std::{
    collections::BTreeMap,
    fmt::{self, Debug, Formatter},
};

#[derive(Clone)]
/// Signs provider transaction requests with a local wallet.
pub struct WalletFiller<R = RpcAccountResolver> {
    wallet: LocalWallet,
    resolver: R,
}

#[derive(Clone, Copy)]
enum RequestSigningPolicy {
    PayerAndInstructions,
    InstructionsOnly,
}

impl From<SigningMode> for RequestSigningPolicy {
    fn from(signing_mode: SigningMode) -> Self {
        match signing_mode {
            SigningMode::PayerAndInstructions => Self::PayerAndInstructions,
            SigningMode::InstructionsOnly => Self::InstructionsOnly,
        }
    }
}

impl RequestSigningPolicy {
    fn prepare(
        self,
        wallet: &LocalWallet,
        plan: SigningPlan,
        snapshots: &BTreeMap<Address, Option<AccountSigners>>,
    ) -> Result<PreparedSigningPlan, WalletError> {
        match self {
            Self::PayerAndInstructions => wallet.prepare_signing_plan(plan, snapshots),
            Self::InstructionsOnly => wallet.prepare_instruction_only_signing_plan(plan, snapshots),
        }
    }

    fn sign(
        self,
        wallet: &LocalWallet,
        transaction: &mut Transaction,
        plan: &PreparedSigningPlan,
    ) -> Result<(), WalletError> {
        match self {
            Self::PayerAndInstructions => wallet.sign_transaction_with_plan(transaction, plan),
            Self::InstructionsOnly => wallet.sign_instruction_only_with_plan(transaction, plan),
        }
    }
}

impl<R: Debug> Debug for WalletFiller<R> {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> fmt::Result {
        formatter
            .debug_struct("WalletFiller")
            .field("resolver", &self.resolver)
            .finish_non_exhaustive()
    }
}

impl WalletFiller<RpcAccountResolver> {
    /// Creates a wallet filler using the default RPC account resolver.
    pub fn new(wallet: LocalWallet) -> Self {
        Self {
            wallet,
            resolver: RpcAccountResolver,
        }
    }
}

impl<R> WalletFiller<R> {
    /// Creates a wallet filler with a custom account resolver.
    pub fn with_resolver(wallet: LocalWallet, resolver: R) -> Self {
        Self { wallet, resolver }
    }

    /// Returns the local wallet used for signing.
    pub const fn wallet(&self) -> &LocalWallet {
        &self.wallet
    }
}

impl<R> TerminalTxFiller for WalletFiller<R>
where
    R: AccountResolver,
{
    async fn fill<P: Provider>(
        &self,
        provider: &P,
        mut request: TransactionRequest,
    ) -> Result<SendableTransaction, ProviderError> {
        if request.is_voted() {
            if let Some(plan) = request.take_signing_plan() {
                return fill_voted_with_payer(&self.wallet, plan, request);
            }

            let owner = request
                .payer()
                .unwrap_or_else(|| self.wallet.default_account());
            if !self.wallet.is_multisig_account(&owner) {
                return Err(ProviderError::Filler {
                    name: "WalletFiller",
                    source: Box::new(WalletError::VotedTransactionRequiresMultisig(owner)),
                });
            }
            let instruction_count = request.instructions().len();
            if instruction_count > usize::from(u8::MAX) + 1 {
                return Err(ProviderError::InvalidTransactionRequest {
                    reason: "instruction index exceeds u8".to_owned(),
                });
            }
            let auth_bit = AccountSignature::auth_vote_ixes(
                (0..request.instructions().len()).map(|index| index as u8),
            );
            let mut transaction = request.into_transaction()?;
            transaction.push_signature(owner, AccountSignature::unsigned(auth_bit));
            return Ok(SendableTransaction::Transaction(transaction));
        }

        match request.signing_mode() {
            SigningMode::PayerAndInstructions => self.fill_with_payer(provider, request).await,
            SigningMode::InstructionsOnly => self.fill_instruction_only(provider, request).await,
        }
    }
}

impl<R> WalletFiller<R>
where
    R: AccountResolver,
{
    async fn fill_with_payer<P: Provider>(
        &self,
        provider: &P,
        mut request: TransactionRequest,
    ) -> Result<SendableTransaction, ProviderError> {
        let plan = request.take_signing_plan();
        let owner = request
            .payer()
            .or_else(|| plan.as_ref().map(SigningPlan::payer))
            .unwrap_or_else(|| self.wallet.default_account());

        if let Some(plan) = &plan {
            if plan.payer() != owner {
                return Err(ProviderError::InvalidTransactionRequest {
                    reason: "payer does not match signing plan payer".to_owned(),
                });
            }
        }
        request.set_payer(owner);
        let instruction_indices = instruction_indices(&request)?;
        let plan = plan.unwrap_or_else(|| {
            SigningPlan::new(owner)
                .authorize(AccountAuthorization::new(owner, instruction_indices).with_payer())
        });
        let plan = plan.ensure_payer_authorization();
        let owners = plan.authorization_owners().collect::<Vec<_>>();
        let snapshots = self.resolver.resolve(provider, &owners).await?;
        self.sign_request(request, plan, &snapshots, SigningMode::PayerAndInstructions)
    }

    async fn fill_instruction_only<P: Provider>(
        &self,
        provider: &P,
        mut request: TransactionRequest,
    ) -> Result<SendableTransaction, ProviderError> {
        if request.payer().is_some() {
            return Err(ProviderError::InvalidTransactionRequest {
                reason: "instruction-only request must not set payer".to_owned(),
            });
        }
        let plan = match request.take_signing_plan() {
            Some(plan) => plan,
            None => {
                let owner = self.wallet.default_account();
                let instruction_indices = instruction_indices(&request)?;
                SigningPlan::new(owner)
                    .authorize(AccountAuthorization::new(owner, instruction_indices).with_payer())
            },
        };
        let owners = plan.authorization_owners().collect::<Vec<_>>();
        let snapshots = self.resolver.resolve(provider, &owners).await?;
        self.sign_request(request, plan, &snapshots, SigningMode::InstructionsOnly)
    }

    fn sign_request(
        &self,
        request: TransactionRequest,
        plan: SigningPlan,
        snapshots: &BTreeMap<Address, Option<AccountSigners>>,
        signing_mode: SigningMode,
    ) -> Result<SendableTransaction, ProviderError> {
        let policy = RequestSigningPolicy::from(signing_mode);
        let prepared = policy
            .prepare(&self.wallet, plan, snapshots)
            .map_err(|error| ProviderError::Filler {
                name: "WalletFiller",
                source: Box::new(error),
            })?;

        let mut transaction = request.into_transaction()?;
        policy
            .sign(&self.wallet, &mut transaction, &prepared)
            .map_err(|error| ProviderError::Filler {
                name: "WalletFiller",
                source: Box::new(error),
            })?;
        Ok(SendableTransaction::Transaction(transaction))
    }
}

fn instruction_indices(request: &TransactionRequest) -> Result<Vec<u8>, ProviderError> {
    request
        .instructions()
        .iter()
        .enumerate()
        .map(|(index, _)| {
            u8::try_from(index).map_err(|_| ProviderError::InvalidTransactionRequest {
                reason: "instruction index exceeds u8".to_owned(),
            })
        })
        .collect()
}

fn fill_voted_with_payer(
    wallet: &LocalWallet,
    plan: SigningPlan,
    mut request: TransactionRequest,
) -> Result<SendableTransaction, ProviderError> {
    let payer = request.payer().unwrap_or(plan.payer());
    if payer != plan.payer() {
        return Err(ProviderError::InvalidTransactionRequest {
            reason: "payer does not match signing plan payer".to_owned(),
        });
    }
    request.set_payer(payer);

    let vote_owner = plan
        .authorizations()
        .iter()
        .map(|authorization| authorization.owner)
        .find(|owner| *owner != payer && wallet.is_multisig_account(owner))
        .or_else(|| {
            wallet
                .sole_multisig_account()
                .filter(|owner| *owner != payer)
        })
        .ok_or_else(|| ProviderError::InvalidTransactionRequest {
            reason: "voted transaction requires a separate multisignature owner".to_owned(),
        })?;
    if !wallet.is_multisig_account(&vote_owner) {
        return Err(ProviderError::Filler {
            name: "WalletFiller",
            source: Box::new(WalletError::VotedTransactionRequiresMultisig(vote_owner)),
        });
    }

    let instruction_count = request.instructions().len();
    let auth_bit =
        AccountSignature::auth_vote_ixes((0..instruction_count).map(|index| index as u8));
    let mut transaction = request.into_transaction()?;
    transaction.push_signature(vote_owner, AccountSignature::unsigned(auth_bit));

    let payer_instruction_indices = plan
        .authorizations()
        .iter()
        .find(|authorization| authorization.owner == payer)
        .map(|authorization| authorization.instruction_indices.clone())
        .unwrap_or_default();
    let payer_plan = SigningPlan::new(payer)
        .authorize(AccountAuthorization::new(payer, payer_instruction_indices).with_payer());
    wallet
        .sign_transaction_with_plan(&mut transaction, &payer_plan)
        .map_err(|error| ProviderError::Filler {
            name: "WalletFiller",
            source: Box::new(error),
        })?;
    Ok(SendableTransaction::Transaction(transaction))
}

#[allow(dead_code)]
fn _transaction_type_is_used(_: Transaction) {}

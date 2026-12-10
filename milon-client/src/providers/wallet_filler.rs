use super::account_resolver::{AccountResolver, RpcAccountResolver};
use milon_crypto::Address;
use milon_idl_core::{GasPayment, SigningMode};
use milon_local_wallet::{AccountAuthorization, LocalWallet, SigningPlan, WalletError};
use milon_primitives::AccountSignature;
use milon_provider::{
    Provider, ProviderError, SendableTransaction, TerminalTxFiller, TransactionRequest,
};
use std::{
    collections::BTreeMap,
    fmt::{self, Debug, Formatter},
};

mod gas;
mod signers;
use gas::{invalid_request, validate_gas_payment};
use signers::{InstructionSigners, validate_signers};

#[derive(Clone)]
/// Signs provider transaction requests with a local wallet.
pub struct WalletFiller<R = RpcAccountResolver> {
    wallet: LocalWallet,
    resolver: R,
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

impl<R: AccountResolver> TerminalTxFiller for WalletFiller<R> {
    async fn fill<P: Provider>(
        &self,
        provider: &P,
        mut request: TransactionRequest,
    ) -> Result<SendableTransaction, ProviderError> {
        let roles = InstructionSigners::for_request(&request)?;
        let auto_sponsor = request.signing_plan().is_none()
            && request.payer().is_none()
            && !request.is_voted()
            && request.gas_payment() == Some(GasPayment::Sponsored);
        let mut plan = match request.take_signing_plan() {
            Some(plan) => plan,
            None => self.default_plan(&request, &roles),
        };
        if let Some(payer) = request.payer()
            && plan.payer() != Some(payer)
        {
            return Err(invalid_request("payer does not match signing plan payer"));
        }
        if let Some(payer) = plan.payer() {
            request.set_payer(payer);
            plan = plan.ensure_payer_authorization();
        }

        let any_signers = match request.signing_mode() {
            SigningMode::InstructionsOnly if !request.is_voted() => request
                .signer_addresses()
                .map_or_else(|| vec![self.wallet.default_account()], <[Address]>::to_vec),
            _ => Vec::new(),
        };
        let typed_payment = request.gas_payment();
        let vote = if request.is_voted() {
            let (signing_plan, vote) =
                split_vote_plan(&self.wallet, plan, request.instructions().len())?;
            plan = signing_plan;
            Some(vote)
        } else {
            None
        };
        validate_signers(&plan, vote.as_ref(), &roles)?;
        let mut transaction = request.into_transaction()?;
        let owners = plan.authorization_owners().collect::<Vec<_>>();
        if !owners.is_empty() {
            let snapshots = self.resolver.resolve(provider, &owners).await?;
            if auto_sponsor
                && let [owner] = owners.as_slice()
                && (self.wallet.is_multisig_account(owner)
                    || snapshots
                        .get(owner)
                        .and_then(Option::as_ref)
                        .is_some_and(|account| account.bitmap().raw().count_ones() > 1))
            {
                plan = SigningPlan::without_default_payer()
                    .authorize(AccountAuthorization::new(*owner, vec![0]).with_payer());
            }
            let prepared = self
                .wallet
                .prepare_signing_plan_for_any_signers(
                    plan,
                    &snapshots,
                    &any_signers,
                    typed_payment == Some(GasPayment::Sponsored),
                )
                .map_err(wallet_error)?;
            if let Some(vote) = vote.as_ref().filter(|vote| vote.cosign) {
                self.wallet.sign_voted_transaction_with_plan(
                    &mut transaction,
                    &prepared,
                    vote.owner,
                )
            } else {
                self.wallet
                    .sign_transaction_with_plan(&mut transaction, &prepared)
            }
            .map_err(wallet_error)?;
        }
        if let Some(vote) = vote.filter(|vote| !vote.cosign) {
            if vote.indices.is_empty()
                || vote
                    .indices
                    .iter()
                    .any(|&index| usize::from(index) >= transaction.instructions().len())
            {
                return Err(invalid_request("invalid vote instruction indices"));
            }
            let auth = AccountSignature::auth_vote_ixes(vote.indices);
            transaction.push_signature(vote.owner, AccountSignature::unsigned(auth));
        }
        validate_gas_payment(&transaction, typed_payment)?;
        Ok(SendableTransaction::Transaction(transaction))
    }
}

impl<R> WalletFiller<R> {
    fn default_plan(
        &self,
        request: &TransactionRequest,
        roles: &[InstructionSigners],
    ) -> SigningPlan {
        let wallet_owner = self.wallet.default_account();
        let payment = request.gas_payment().unwrap_or_default();
        let self_pay = request.signing_mode() == SigningMode::InstructionsOnly
            && !matches!(payment, GasPayment::Sponsored | GasPayment::Exempt)
            && request.payer().is_none()
            && request
                .signer_addresses()
                .is_none_or(|owners| owners.len() == 1);
        let default_payer = request.payer().or_else(|| {
            (request.is_voted()
                || (!self_pay && matches!(payment, GasPayment::Required | GasPayment::Explicit)))
            .then_some(wallet_owner)
        });
        let mut plan =
            default_payer.map_or_else(SigningPlan::without_default_payer, SigningPlan::new);
        let inferred_owner =
            if request.is_voted() && !self.wallet.is_multisig_account(&wallet_owner) {
                self.wallet.sole_multisig_account().unwrap_or(wallet_owner)
            } else {
                wallet_owner
            };
        let mut by_owner = BTreeMap::<Address, Vec<u8>>::new();
        for (index, signers) in roles.iter().enumerate() {
            for owner in signers.owners(&inferred_owner) {
                by_owner.entry(*owner).or_default().push(index as u8);
            }
        }
        let ix_payer = self_pay && by_owner.len() == 1;
        for (owner, indices) in by_owner {
            let mut authorization = AccountAuthorization::new(owner, indices);
            if ix_payer {
                authorization = authorization.with_payer();
            }
            plan = plan.authorize(authorization);
        }
        plan
    }
}

struct VoteAuthorization {
    owner: Address,
    indices: Vec<u8>,
    cosign: bool,
}

/// Extracts the vote-only entry so the wallet signs only accounts which need current signatures.
fn split_vote_plan(
    wallet: &LocalWallet,
    plan: SigningPlan,
    instruction_count: usize,
) -> Result<(SigningPlan, VoteAuthorization), ProviderError> {
    let mut candidates = plan.authorizations().iter().filter(|authorization| {
        !authorization.instruction_indices.is_empty()
            && wallet.is_multisig_account(&authorization.owner)
    });
    let Some(vote) = candidates.next() else {
        let owner = wallet
            .sole_multisig_account()
            .filter(|owner| Some(*owner) != plan.payer())
            .ok_or_else(|| {
                wallet_error(WalletError::VotedTransactionRequiresMultisig(
                    wallet.default_account(),
                ))
            })?;
        return Ok((plan, VoteAuthorization {
            owner,
            indices: (0..instruction_count as u8).collect(),
            cosign: false,
        }));
    };
    if candidates.next().is_some() {
        return Err(invalid_request(
            "voted transaction requires an unambiguous multisignature owner",
        ));
    }
    let signing_plan = plan
        .payer()
        .map_or_else(SigningPlan::without_default_payer, SigningPlan::new);
    let signing_plan = plan
        .authorizations()
        .iter()
        .filter(|authorization| authorization.owner != vote.owner || vote.authorize_payer)
        .cloned()
        .fold(signing_plan, SigningPlan::authorize);
    Ok((signing_plan, VoteAuthorization {
        owner: vote.owner,
        indices: if vote.authorize_payer {
            Vec::new()
        } else {
            vote.instruction_indices.clone()
        },
        cosign: vote.authorize_payer,
    }))
}

fn wallet_error(error: WalletError) -> ProviderError {
    ProviderError::Filler {
        name: "WalletFiller",
        source: Box::new(error),
    }
}

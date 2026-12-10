use crate::idls::instruction_gas_payment;
use milon_idl_core::GasPayment;
use milon_primitives::{AUTH_VOTE_BIT, Transaction};
use milon_provider::ProviderError;
use std::collections::HashSet;

pub(super) fn invalid_request(reason: impl Into<String>) -> ProviderError {
    ProviderError::InvalidTransactionRequest {
        reason: reason.into(),
    }
}

/// Checks structural payment rules before sending. The chain still resolves the
/// application sponsor, checks the business roles and verifies account weights.
pub(super) fn validate_gas_payment(
    transaction: &Transaction,
    typed_payment: Option<GasPayment>,
) -> Result<(), ProviderError> {
    let mut chargeable = 0;
    let mut sponsorable = 0;
    let mut explicit_required = false;
    let mut seen = HashSet::new();
    for (index, instruction) in transaction.instructions().iter().enumerate() {
        if transaction.instructions().len() > 1 && !seen.insert(instruction.as_slice()) {
            return Err(invalid_request("duplicate transaction instruction"));
        }
        let payment =
            typed_payment.unwrap_or_else(|| instruction_gas_payment(instruction.as_slice()));
        if payment != GasPayment::Exempt {
            chargeable |= 1u64 << index;
        }
        if payment == GasPayment::Sponsored {
            sponsorable |= 1u64 << index;
        }
        explicit_required |= payment == GasPayment::Explicit;
    }

    let mut paid = 0;
    let mut default_bits = None;
    let mut signed = 0;
    let mut invalid_sponsor = 0;
    let ix_mask = (1u64 << AUTH_VOTE_BIT) - 1;
    for (owner, signature) in transaction.signatures() {
        let bits = signature.auth_bit.raw() & ix_mask;
        explicit_required |= signature.auth_bit.test(AUTH_VOTE_BIT);
        invalid_sponsor |= signed & bits;
        if signature.signatures.len() != 1 {
            invalid_sponsor |= bits;
        }
        signed |= bits;
        if signature.authorizes_payer() {
            if transaction.payer == Some(*owner) {
                default_bits = Some(bits);
            } else {
                let claims = bits & chargeable;
                if claims == 0 || paid & claims != 0 {
                    return Err(invalid_request(
                        "conflicting or unused instruction gas authorization",
                    ));
                }
                paid |= claims;
            }
        }
    }

    let remaining = chargeable & !paid;
    if transaction.payer.is_some() {
        let bits =
            default_bits.ok_or_else(|| invalid_request("default payer signature required"))?;
        if remaining == 0 && chargeable != 0 && bits == 0 {
            return Err(invalid_request("unused default payer authorization"));
        }
    } else {
        let unpaid = remaining & !sponsorable;
        if unpaid != 0 {
            return Err(invalid_request(format!(
                "missing gas payer for instruction {}",
                unpaid.trailing_zeros()
            )));
        }
        if explicit_required && (remaining != 0 || paid == 0) {
            return Err(invalid_request("transaction requires explicit gas payment"));
        }
        if remaining & invalid_sponsor != 0 {
            return Err(invalid_request(
                "application-sponsored instructions allow at most one account with one current signature",
            ));
        }
    }
    Ok(())
}

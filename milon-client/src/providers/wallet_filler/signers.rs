use super::{VoteAuthorization, gas::invalid_request};
use crate::idls;
use milon_crypto::Address;
use milon_idl_core::Error;
use milon_primitives::SigningPlan;
use milon_provider::{ProviderError, TransactionRequest};

pub(super) enum InstructionSigners {
    Explicit(Vec<Address>),
    Implicit,
    Unknown,
}

impl InstructionSigners {
    pub(super) fn for_request(request: &TransactionRequest) -> Result<Vec<Self>, ProviderError> {
        if let Some(owners) = request.signer_addresses() {
            return Ok(vec![Self::Explicit(owners.to_vec())]);
        }
        request
            .instructions()
            .iter()
            .map(|instruction| {
                let wire = instruction.as_slice();
                let roles = match wire.first().copied() {
                    Some(idls::account::APP_ID) => idls::account::instruction_signers(wire),
                    Some(idls::commission::APP_ID) => idls::commission::instruction_signers(wire),
                    Some(idls::demo::APP_ID) => idls::demo::instruction_signers(wire),
                    Some(idls::dex::APP_ID) => idls::dex::instruction_signers(wire),
                    Some(idls::funds::APP_ID) => idls::funds::instruction_signers(wire),
                    Some(idls::hongbao::APP_ID) => idls::hongbao::instruction_signers(wire),
                    Some(idls::identity::APP_ID) => idls::identity::instruction_signers(wire),
                    Some(idls::sftoken::APP_ID) => idls::sftoken::instruction_signers(wire),
                    Some(idls::social::APP_ID) => idls::social::instruction_signers(wire),
                    Some(idls::staking::APP_ID) => idls::staking::instruction_signers(wire),
                    Some(idls::system::APP_ID) => idls::system::instruction_signers(wire),
                    Some(idls::token::APP_ID) => idls::token::instruction_signers(wire),
                    Some(idls::validator::APP_ID) => idls::validator::instruction_signers(wire),
                    _ => return Ok(Self::Unknown),
                };
                match roles {
                    Ok(Some(owners)) => Ok(Self::Explicit(owners)),
                    Ok(None) => Ok(Self::Implicit),
                    Err(Error::UnknownMethodDiscriminator(..)) => Ok(Self::Unknown),
                    Err(error) => Err(invalid_request(error.to_string())),
                }
            })
            .collect()
    }

    pub(super) fn owners<'a>(&'a self, inferred: &'a Address) -> &'a [Address] {
        match self {
            Self::Explicit(owners) => owners,
            Self::Implicit | Self::Unknown => std::slice::from_ref(inferred),
        }
    }
}

pub(super) fn validate_signers(
    plan: &SigningPlan,
    vote: Option<&VoteAuthorization>,
    instructions: &[InstructionSigners],
) -> Result<(), ProviderError> {
    let vote = vote.filter(|vote| !vote.cosign);
    for (index, roles) in instructions.iter().enumerate() {
        let index = index as u8;
        let mut owners = plan
            .authorizations()
            .iter()
            .filter(|authorization| authorization.instruction_indices.contains(&index))
            .map(|authorization| authorization.owner)
            .chain(
                vote.filter(|vote| vote.indices.contains(&index))
                    .map(|vote| vote.owner),
            );
        let matches = match roles {
            InstructionSigners::Explicit(required) => {
                owners.clone().count() == required.len()
                    && owners.all(|owner| required.contains(&owner))
            },
            InstructionSigners::Implicit => owners.count() == 1,
            InstructionSigners::Unknown => true,
        };
        if !matches {
            return Err(invalid_request(format!(
                "signing plan does not match the business signers of instruction {index}"
            )));
        }
    }
    Ok(())
}

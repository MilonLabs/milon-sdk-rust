use super::history;
use crate::{
    bridge, commission, demo, dex, funds, hongbao, identity, idl_core,
    idls::{account, nft, randomness_demo, token},
    lucky_box, randomness, sftoken, social, staking, system, validator,
};

/// Decoded application error information from a packed IDL error code.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct IdlError {
    /// The application identifier encoded in the error code.
    pub app_id: u8,
    /// The original packed error code.
    pub code: u16,
    /// The generated symbolic error name, when available.
    pub name: &'static str,
}

/// Resolves a packed IDL error code into its application and symbolic name.
pub fn get_app_err(err_code: u16) -> idl_core::Result<IdlError> {
    let (app_id, _) = parse_idl_err(err_code);
    let app_id = app_id as u8;
    let name = match app_id {
        account::APP_ID => account::app_error_name(err_code),
        bridge::APP_ID => bridge::app_error_name(err_code),
        commission::APP_ID => commission::app_error_name(err_code),
        // Application 254 is shared by demo and randomness_demo. Prefer the
        // canonical demo error name, then use randomness_demo for unlisted codes.
        demo::APP_ID => {
            demo::app_error_name(err_code).or_else(|| randomness_demo::app_error_name(err_code))
        },
        dex::APP_ID => dex::app_error_name(err_code),
        funds::APP_ID => funds::app_error_name(err_code),
        hongbao::APP_ID => hongbao::app_error_name(err_code),
        identity::APP_ID => identity::app_error_name(err_code),
        lucky_box::APP_ID => lucky_box::app_error_name(err_code),
        validator::APP_ID => {
            validator::app_error_name(err_code).or_else(|| randomness::app_error_name(err_code))
        },
        sftoken::APP_ID => sftoken::app_error_name(err_code)
            // The retired SFT errors overlap older NFT codes. Preserve the SFT
            // names for archived receipts in the absence of a chain version.
            .or_else(|| history::sft_error_name(err_code))
            .or_else(|| nft::app_error_name(err_code)),
        social::APP_ID => social::app_error_name(err_code),
        staking::APP_ID => staking::app_error_name(err_code),
        system::APP_ID => system::app_error_name(err_code).or_else(|| global_error_name(err_code)),
        token::APP_ID => token::app_error_name(err_code),
        app_id => return Err(idl_core::Error::UnknownAppId(app_id)),
    };
    Ok(IdlError {
        app_id,
        code: err_code,
        name: name.unwrap_or("UnknownAppError"),
    })
}

// The chain reserves the low error range for transaction/context failures.
// Keep the names sourced from the same index shipped with the application IDLs.
fn global_error_name(code: u16) -> Option<&'static str> {
    #[derive(serde::Deserialize)]
    struct ErrorName<'a> {
        code: u16,
        name: &'a str,
    }
    #[derive(serde::Deserialize)]
    struct Index<'a> {
        #[serde(borrow)]
        errors: Vec<ErrorName<'a>>,
    }
    static INDEX: std::sync::OnceLock<Index<'static>> = std::sync::OnceLock::new();
    INDEX
        .get_or_init(|| {
            serde_json::from_str(include_str!("../../idls/index.json"))
                .expect("embedded chain IDL index must be valid")
        })
        .errors
        .iter()
        .find(|error| error.code == code)
        .map(|error| error.name)
}

/// Splits a packed IDL error code into `(application_id, error_index)`.
pub fn parse_idl_err(err_code: u16) -> (u16, u16) {
    let app_id = err_code >> 8;
    let idx = err_code & 0xFF;

    (app_id, idx)
}

#[cfg(test)]
mod tests {
    use super::{get_app_err, parse_idl_err};

    #[test]
    fn get_app_err_resolves_token_idl_error_name() {
        let error = get_app_err(513).expect("token error should be known");

        assert_eq!(error.app_id, 2);
        assert_eq!(error.code, 513);
        assert_eq!(error.name, "InsufficientBalance");
    }

    #[test]
    fn get_app_err_uses_unknown_name_for_unlisted_known_app_error() {
        let error = get_app_err(767).expect("token app should be known");

        assert_eq!(error.app_id, 2);
        assert_eq!(error.code, 767);
        assert_eq!(error.name, "UnknownAppError");
    }

    #[test]
    fn get_app_err_recognizes_funds_and_commission() {
        let funds_error = get_app_err(2817).expect("funds app should be known");
        assert_eq!(funds_error.app_id, 11);
        assert_eq!(funds_error.name, "UnknownAppError");

        let commission_error = get_app_err(3084).expect("commission error should be known");
        assert_eq!(commission_error.app_id, 12);
        assert_eq!(commission_error.name, "InvalidSource");
    }

    #[test]
    fn get_app_err_resolves_new_global_errors() {
        for (code, name) in [
            (28, "ValidatorEpochNotReady"),
            (29, "InvalidIxSignerCount"),
            (30, "InvalidSponsorSignature"),
            (31, "ExplicitPaymentRequired"),
            (70, "ValidatorSignatureRequired"),
            (71, "AmbiguousValidatorSignature"),
            (72, "ValidatorSetUnavailable"),
            (73, "SignerThresholdRequired"),
            (74, "MemberSignatureRequired"),
        ] {
            let error = get_app_err(code).expect("global error should be known");
            assert_eq!(error.app_id, 0);
            assert_eq!(error.name, name);
        }
    }

    #[test]
    fn parse_idl_err_splits_app_id_and_error_index() {
        assert_eq!(parse_idl_err(513), (2, 1));
    }
}

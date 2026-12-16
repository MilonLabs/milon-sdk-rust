use bytes::Bytes;
use milon_primitives::Address;
use milon_provider::{
    EpochInfoView, EpochValidatorView, NodeCapabilityView, Provider, ProviderBuilder,
    TxUnknownCount, ValidatorLocationView,
};
use milon_rpc_client::RpcClient;
use milon_rpc_types::Status;
use milon_transport::{RequestPacket, ResponsePacket};
use std::future::ready;
use tower::service_fn;

fn provider_with_response(
    method: u16,
    request_body: &'static [u8],
    body: Vec<u8>,
) -> impl Provider {
    let body = Bytes::from(body);
    let transport = service_fn(move |request: RequestPacket| {
        assert_eq!(request.method as u16, method);
        assert_eq!(request.body.as_ref(), request_body);
        ready(Ok(ResponsePacket::new(
            request.request_id,
            Status::Ok,
            body.clone(),
            None,
        )))
    });
    ProviderBuilder::new().connect_client(RpcClient::builder().transport(transport, false))
}

#[tokio::test]
async fn validator_locations_decodes_known_validators_and_missing_geoip_fields() {
    // Positional wire layout from Milon api/rpc/wire/src/payload.rs.
    let body = postcard::to_allocvec(
        &[
            (
                [1_u8; 20],
                Some("Australia"),
                Some("Perth"),
                Some(-31.95_f64),
                Some(115.86_f64),
            ),
            ([2_u8; 20], Some("Japan"), None, None, None),
        ]
        .as_slice(),
    )
    .unwrap();
    let provider = provider_with_response(300, &[], body);

    assert_eq!(provider.validator_locations().await.unwrap(), vec![
        ValidatorLocationView {
            account_address: Address::from_bytes(&[1; 20]).unwrap(),
            country: Some("Australia".into()),
            city: Some("Perth".into()),
            latitude: Some(-31.95),
            longitude: Some(115.86),
        },
        ValidatorLocationView {
            account_address: Address::from_bytes(&[2; 20]).unwrap(),
            country: Some("Japan".into()),
            city: None,
            latitude: None,
            longitude: None,
        },
    ]);
}

#[tokio::test]
async fn validator_locations_decodes_an_empty_node_response() {
    let provider = provider_with_response(300, &[], vec![0]);
    assert!(provider.validator_locations().await.unwrap().is_empty());
}

#[tokio::test]
async fn node_capability_decodes_upgrade_state_and_rejection_counts() {
    let body = postcard::to_allocvec(&(
        [10_008_u32].as_slice(),
        Some([8_u8; 32]),
        125_u64,
        [10_009_u32].as_slice(),
        [10_010_u32].as_slice(),
        false,
        [("method", "0x002a", 17_u64)].as_slice(),
    ))
    .unwrap();
    let provider = provider_with_response(30, &[], body);

    assert_eq!(
        provider.node_capability().await.unwrap(),
        NodeCapabilityView {
            features: vec![10_008],
            binary_digest: Some([8; 32]),
            height: 125,
            missing_active: vec![10_009],
            missing_voting: vec![10_010],
            supports_all: false,
            tx_unknown: vec![TxUnknownCount {
                kind: "method".into(),
                value: "0x002a".into(),
                count: 17,
            }],
        }
    );
}

#[tokio::test]
async fn get_epoch_info_encodes_current_or_requested_epoch_and_decodes_validator_set() {
    let validator = (
        [3_u8; 32],
        [4_u8; 20],
        [5_u8; 897].as_slice(),
        [6_u8; 48].as_slice(),
        [7_u8; 32].as_slice(),
    );
    for (epoch, request_body) in [(None, &[0][..]), (Some(128), &[1, 128, 1][..])] {
        let response_epoch = epoch.unwrap_or(129);
        let body = postcard::to_allocvec(&(
            response_epoch,
            14_000_u64,
            1_795_138_652_000_u64,
            18_000_u64,
            15_000_u64,
            [9_u8; 32],
            [validator].as_slice(),
        ))
        .unwrap();
        let provider = provider_with_response(35, request_body, body);

        assert_eq!(
            provider.get_epoch_info(epoch).await.unwrap(),
            EpochInfoView {
                epoch: response_epoch,
                start_block: 14_000,
                start_timestamp_ms: 1_795_138_652_000,
                min_duration_ms: 18_000,
                boundary_block: 15_000,
                validator_set_hash: [9; 32],
                validators: vec![EpochValidatorView {
                    validator: [3; 32],
                    consensus_account: Address::from_bytes(&[4; 20]).unwrap(),
                    consensus_pubkey: vec![5; 897],
                    bls_pubkey: vec![6; 48],
                    ed25519_pubkey: vec![7; 32],
                }],
            }
        );
    }
}

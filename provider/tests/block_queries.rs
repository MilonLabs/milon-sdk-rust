use bytes::Bytes;
use milon_primitives::{Block, TxHash};
use milon_provider::{Provider, ProviderBuilder, ProviderError};
use milon_rpc_client::{RpcClient, RpcClientError};
use milon_rpc_types::{ApiFailure, Method, Status};
use milon_transport::ResponsePacket;
use std::future::ready;
use tower::service_fn;

// Transaction roots and timestamps from the testnet blocks that exposed the layout mismatch.
const TESTNET_BLOCKS: [(u64, u64, &str, u64); 3] = [
    (
        14,
        71_852,
        "ELvSjAXPkhNYGbyfWmTYNu7R5Hz9WDvAM9dh3t6YqLMC",
        1_795_138_652_000,
    ),
    (
        15,
        71_865,
        "Ey2Hb3PKppzp3BRUTocZ7qkbpeTXCNRVGtYMFu2ymvH9",
        1_795_138_665_000,
    ),
    (
        16,
        71_881,
        "9tvftWmhq24kLZyy3TbaG5Kxoeq5Amdt5eCXxc9mAnxH",
        1_795_138_681_000,
    ),
];

fn expected_block((height, slot, tx_root, timestamp): (u64, u64, &str, u64)) -> Block {
    Block {
        number: height,
        epoch: 0,
        slot,
        hash: TxHash::new([1; 32]),
        prev_hash: TxHash::new([2; 32]),
        state_hash: TxHash::new([3; 32]),
        tx_root: tx_root.parse().unwrap(),
        tx_count: 2,
        timestamp,
    }
}

fn node_block_body(block: &Block, membership_hash: [u8; 32]) -> Vec<u8> {
    postcard::to_allocvec(&(
        block.number,
        block.epoch,
        block.slot,
        block.hash.to_bytes(),
        block.prev_hash.to_bytes(),
        block.state_hash.to_bytes(),
        membership_hash,
        block.tx_root.to_bytes(),
        block.tx_count,
        block.timestamp,
    ))
    .unwrap()
}

fn provider_with_response(
    method: Method,
    expected_request: Vec<u8>,
    body: Vec<u8>,
) -> impl Provider {
    let body = Bytes::from(body);
    let transport = service_fn(move |request: milon_transport::RequestPacket| {
        assert_eq!(request.method, method);
        assert_eq!(request.body, expected_request);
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
async fn get_block_by_height_decodes_current_node_fields() {
    for fixture in TESTNET_BLOCKS {
        let block = expected_block(fixture);
        let provider = provider_with_response(
            Method::GetBlockByHeight,
            postcard::to_allocvec(&block.number).unwrap(),
            node_block_body(&block, [0; 32]),
        );
        assert_eq!(
            provider.get_block_by_height(block.number).await.unwrap(),
            block
        );
    }
}

#[tokio::test]
async fn batch_get_block_by_height_decodes_both_layouts_and_preserves_item_errors() {
    let current = expected_block(TESTNET_BLOCKS[1]);
    let legacy = expected_block(TESTNET_BLOCKS[0]);
    let missing = ApiFailure {
        message: "block not found".to_owned(),
        code: None,
        data: None,
    };
    let heights = vec![current.number, 42, legacy.number];
    let response = vec![
        Ok(node_block_body(&current, [4; 32])),
        Err(missing.clone()),
        Ok(postcard::to_allocvec(&legacy).unwrap()),
    ];
    let provider = provider_with_response(
        Method::BatchGetBlockByHeight,
        postcard::to_allocvec(&heights).unwrap(),
        postcard::to_allocvec(&response).unwrap(),
    );

    assert_eq!(
        provider.batch_get_block_by_height(heights).await.unwrap(),
        vec![Ok(current), Err(missing), Ok(legacy)],
    );
}

#[tokio::test]
async fn get_block_by_height_rejects_extra_or_missing_bytes() {
    let block = expected_block(TESTNET_BLOCKS[0]);
    let mut trailing = node_block_body(&block, [0; 32]);
    trailing.push(0);
    let mut truncated = node_block_body(&block, [0; 32]);
    truncated.pop();
    for body in [trailing, truncated] {
        let provider = provider_with_response(
            Method::GetBlockByHeight,
            postcard::to_allocvec(&block.number).unwrap(),
            body,
        );
        assert!(matches!(
            provider.get_block_by_height(block.number).await,
            Err(ProviderError::Rpc(RpcClientError::Decode(_)))
        ));
    }
}

#[tokio::test]
async fn transaction_history_proof_decodes_node_block_with_membership_hash() {
    let block = expected_block(TESTNET_BLOCKS[0]);
    let hash = TxHash::new([8; 32]);
    let siblings = vec![[7_u8; 32]];
    let history = vec![3_u8, 5, 8];
    let mut body = node_block_body(&block, [0; 32]);
    body.extend(postcard::to_allocvec(&(1_u32, &siblings, &history)).unwrap());
    let provider = provider_with_response(
        Method::GetTxHistoryProof,
        postcard::to_allocvec(&hash.to_bytes().as_slice()).unwrap(),
        body,
    );

    let proof = provider.get_transaction_history_proof(hash).await.unwrap();
    assert_eq!(proof.block, block);
    assert_eq!(proof.index, 1);
    assert_eq!(proof.siblings, vec![TxHash::new(siblings[0])]);
    assert_eq!(proof.history, history);
}

#[tokio::test]
async fn transaction_history_proof_decodes_legacy_layout_and_rejects_trailing_bytes() {
    use milon_primitives::TxHistoryInclusionProof;

    let hash = TxHash::new([8; 32]);
    let expected = TxHistoryInclusionProof {
        block: expected_block(TESTNET_BLOCKS[0]),
        index: 1,
        siblings: vec![TxHash::new([7; 32])],
        history: vec![3, 5, 8],
    };
    let request = postcard::to_allocvec(&hash.to_bytes().as_slice()).unwrap();
    let mut body = postcard::to_allocvec(&expected).unwrap();
    let provider = provider_with_response(Method::GetTxHistoryProof, request.clone(), body.clone());
    assert_eq!(
        provider.get_transaction_history_proof(hash).await.unwrap(),
        expected
    );

    body.push(0);
    let provider = provider_with_response(Method::GetTxHistoryProof, request, body);
    assert!(matches!(
        provider.get_transaction_history_proof(hash).await,
        Err(ProviderError::Decode(_))
    ));
}

#[tokio::test]
async fn batch_transaction_history_proofs_decode_node_blocks_and_preserve_item_errors() {
    use milon_primitives::TxHistoryInclusionProof;
    use milon_rpc_types::TxIdentifierParam;

    let block = expected_block(TESTNET_BLOCKS[0]);
    let missing = ApiFailure {
        message: "transaction not found".to_owned(),
        code: None,
        data: None,
    };
    let mut body = vec![2, 0]; // Postcard sequence length and first Result's Ok tag.
    body.extend(node_block_body(&block, [4; 32]));
    body.extend(
        postcard::to_allocvec(&(1_u32, [[7_u8; 32]].as_slice(), vec![3_u8, 5, 8])).unwrap(),
    );
    body.extend(postcard::to_allocvec(&Err::<(), _>(&missing)).unwrap());

    let identifiers = vec![
        TxIdentifierParam::from_hash([8; 32]),
        TxIdentifierParam::from_hash([9; 32]),
    ];
    let provider = provider_with_response(
        Method::BatchGetTxHistoryProof,
        postcard::to_allocvec(&identifiers).unwrap(),
        body,
    );
    assert_eq!(
        provider
            .batch_get_transaction_history_proof(identifiers)
            .await
            .unwrap(),
        vec![
            Ok(TxHistoryInclusionProof {
                block,
                index: 1,
                siblings: vec![TxHash::new([7; 32])],
                history: vec![3, 5, 8],
            }),
            Err(missing)
        ]
    );
}

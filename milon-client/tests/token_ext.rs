use bytes::Bytes;
use http::{Method, StatusCode};
use milon_client::indexer::{
    B160, CursorPage, HttpClient, IndexerError, IndexerRequest, IndexerResponse, IndexerTokenExt,
    RootProvider, TokenHoldersQuery, TokenListQuery, TokenTransfersQuery, TransportError,
};
use std::sync::{Arc, Mutex};
use tower::service_fn;

#[derive(Clone, Debug, PartialEq, Eq)]
struct RecordedRequest {
    method: Method,
    path: String,
    query_pairs: Vec<(String, String)>,
    body: Option<Bytes>,
}

fn provider() -> (RootProvider, Arc<Mutex<Vec<RecordedRequest>>>) {
    let requests = Arc::new(Mutex::new(Vec::new()));
    let recorded = Arc::clone(&requests);
    let client = HttpClient::from_transport(service_fn(move |request: IndexerRequest| {
        let recorded = Arc::clone(&recorded);
        async move {
            recorded.lock().unwrap().push(RecordedRequest {
                method: request.method().clone(),
                path: request.path().to_owned(),
                query_pairs: request.query_pairs().to_vec(),
                body: request.body().cloned(),
            });
            let body: &[u8] = match request.path() {
				"tokens/balances" => br#"{"code":"000000","msg":"Success","data":[{"address":"account","token":"token","balance":7}]}"#,
				"tokens/balances/realtime" => br#"{"code":"000000","msg":"Success","data":[{"address":"account","token":"token","balance":8}]}"#,
				"tokens/query" => br#"{"code":"000000","msg":"Success","data":[{"token":"token","name":null,"symbol":null,"decimals":null,"icon_url":null,"verified":null}]}"#,
				"tokens" => br#"{"code":"000000","msg":"Success","data":{"items":[],"page_size":17,"has_more":false,"next_cursor":null}}"#,
				"tokens/metadata" => br#"{"code":"000000","msg":"Success","data":{"items":[],"page_size":18,"has_more":false,"next_cursor":null}}"#,
				"tokens/overview" => br#"{"code":"000000","msg":"Success","data":{"total_tokens":7,"verified_tokens":null,"total_transfers":9}}"#,
				"token/overview" => br#"{"code":"000000","msg":"Success","data":{"metadata":null,"total_supply":null,"creator":"creator","did":null,"did_name":null,"holders":3,"total_transfers":4}}"#,
				"token/transfers" => br#"{"code":"000000","msg":"Success","data":{"token":{"token":"token","name":null,"symbol":null,"decimals":null,"icon_url":null,"verified":null},"items":[],"page_size":19,"has_more":false,"next_cursor":null}}"#,
				"token/holders" => br#"{"code":"000000","msg":"Success","data":{"token":{"token":"token","name":null,"symbol":null,"decimals":null,"icon_url":null,"verified":null},"items":[],"page_size":20,"has_more":false,"next_cursor":null}}"#,
				_ if request.path().starts_with("tokens/") => br#"{"code":"000000","msg":"Success","data":{"token":"token","metadata":null,"supply":null,"stats":null}}"#,
				_ => panic!("unexpected path: {}", request.path()),
			};
            Ok::<_, TransportError>(IndexerResponse::new(
                StatusCode::OK,
                Bytes::from_static(body),
            ))
        }
    }));
    (RootProvider::new(client), requests)
}

fn body_json(request: &RecordedRequest) -> serde_json::Value {
    serde_json::from_slice(request.body.as_ref().expect("request should have a body"))
        .expect("request body should be valid JSON")
}

#[tokio::test]
async fn token_get_methods_record_exact_requests_and_decode_typed_payloads() {
    let (provider, requests) = provider();
    let token = B160::from([1_u8; 20]);
    let keywords = B160::from([2_u8; 20]);
    let cursor = "+/=%?&# opaque cursor 🧭".to_owned();

    let info = provider.token_info(token).await.unwrap();
    assert_eq!(info.token, "token");

    let token_page = provider
        .tokens(TokenListQuery {
            keywords: Some(keywords),
            cursor: Some(cursor.clone()),
            since_block: Some(55),
            page_size: 17,
        })
        .await
        .unwrap();
    assert_eq!(token_page.page_size, 17);

    let metadata_page = provider
        .token_metadata(CursorPage {
            cursor: Some(cursor.clone()),
            page_size: 18,
        })
        .await
        .unwrap();
    assert_eq!(metadata_page.page_size, 18);

    let overview = provider.tokens_overview().await.unwrap();
    assert_eq!(overview.total_tokens, 7);

    let token_overview = provider.token_overview(token).await.unwrap();
    assert_eq!(token_overview.holders, 3);

    let transfers = provider
        .token_transfers(TokenTransfersQuery {
            token,
            cursor: Some(cursor.clone()),
            page_size: 19,
        })
        .await
        .unwrap();
    assert_eq!(transfers.page_size, 19);
    assert_eq!(transfers.token.token, "token");

    let holders = provider
        .token_holders(TokenHoldersQuery {
            token,
            cursor: Some(cursor.clone()),
            page_size: 20,
        })
        .await
        .unwrap();
    assert_eq!(holders.page_size, 20);
    assert_eq!(holders.token.token, "token");

    assert_eq!(*requests.lock().unwrap(), [
        RecordedRequest {
            method: Method::GET,
            path: format!("tokens/{}", token.to_bs58()),
            query_pairs: Vec::new(),
            body: None,
        },
        RecordedRequest {
            method: Method::GET,
            path: "tokens".to_owned(),
            query_pairs: vec![
                ("keywords".to_owned(), keywords.to_bs58()),
                ("cursor".to_owned(), cursor.clone()),
                ("since_block".to_owned(), "55".to_owned()),
                ("page_size".to_owned(), "17".to_owned()),
            ],
            body: None,
        },
        RecordedRequest {
            method: Method::GET,
            path: "tokens/metadata".to_owned(),
            query_pairs: vec![
                ("cursor".to_owned(), cursor.clone()),
                ("page_size".to_owned(), "18".to_owned()),
            ],
            body: None,
        },
        RecordedRequest {
            method: Method::GET,
            path: "tokens/overview".to_owned(),
            query_pairs: Vec::new(),
            body: None,
        },
        RecordedRequest {
            method: Method::GET,
            path: "token/overview".to_owned(),
            query_pairs: vec![("token".to_owned(), token.to_bs58())],
            body: None,
        },
        RecordedRequest {
            method: Method::GET,
            path: "token/transfers".to_owned(),
            query_pairs: vec![
                ("token".to_owned(), token.to_bs58()),
                ("cursor".to_owned(), cursor.clone()),
                ("page_size".to_owned(), "19".to_owned()),
            ],
            body: None,
        },
        RecordedRequest {
            method: Method::GET,
            path: "token/holders".to_owned(),
            query_pairs: vec![
                ("token".to_owned(), token.to_bs58()),
                ("cursor".to_owned(), cursor),
                ("page_size".to_owned(), "20".to_owned()),
            ],
            body: None,
        },
    ]);
}

#[tokio::test]
async fn token_post_methods_record_exact_json_batches_and_empty_query() {
    let (provider, requests) = provider();
    let first_account = B160::from([1_u8; 20]);
    let second_account = B160::from([2_u8; 20]);
    let first_token = B160::from([3_u8; 20]);
    let second_token = B160::from([4_u8; 20]);
    let metadata_token = B160::from([5_u8; 20]);
    let accounts = [first_account, second_account, first_account];
    let tokens = [first_token, second_token, first_token];

    let balances = provider.token_balances(&accounts, &tokens).await.unwrap();
    assert_eq!(balances[0].balance, 7);
    let realtime = provider
        .realtime_token_balances(&accounts, &tokens)
        .await
        .unwrap();
    assert_eq!(realtime[0].balance, 8);
    let metadata_tokens = [metadata_token, metadata_token, first_token];
    let metadata = provider
        .query_token_metadata(&metadata_tokens)
        .await
        .unwrap();
    assert_eq!(metadata.len(), 1);
    let empty_metadata = provider.query_token_metadata(&[]).await.unwrap();
    assert_eq!(empty_metadata.len(), 1);

    let recorded = requests.lock().unwrap();
    assert_eq!(recorded.len(), 4);
    assert_eq!(recorded[0].method, Method::POST);
    assert_eq!(recorded[0].path, "tokens/balances");
    assert!(recorded[0].query_pairs.is_empty());
    assert_eq!(
        body_json(&recorded[0]),
        serde_json::json!({
            "addresses": [
                first_account.to_bs58(),
                second_account.to_bs58(),
                first_account.to_bs58(),
            ],
            "tokens": [
                first_token.to_bs58(),
                second_token.to_bs58(),
                first_token.to_bs58(),
            ],
        })
    );
    assert_eq!(recorded[1].method, Method::POST);
    assert_eq!(recorded[1].path, "tokens/balances/realtime");
    assert!(recorded[1].query_pairs.is_empty());
    assert_eq!(body_json(&recorded[1]), body_json(&recorded[0]));
    assert_eq!(recorded[2].method, Method::POST);
    assert_eq!(recorded[2].path, "tokens/query");
    assert_eq!(
        body_json(&recorded[2]),
        serde_json::json!({
            "token_address": [
                metadata_token.to_bs58(),
                metadata_token.to_bs58(),
                first_token.to_bs58(),
            ],
        })
    );
    assert_eq!(recorded[3].method, Method::POST);
    assert_eq!(recorded[3].path, "tokens/query");
    assert_eq!(
        body_json(&recorded[3]),
        serde_json::json!({"token_address": []})
    );
}

#[tokio::test]
async fn token_post_methods_accept_contract_boundaries() {
    let (provider, requests) = provider();
    let accounts = vec![B160::default(); 100];
    let tokens = vec![B160::default(); 100];
    assert!(provider.token_balances(&accounts, &tokens).await.is_ok());
    assert!(
        provider
            .realtime_token_balances(&accounts, &tokens)
            .await
            .is_ok()
    );
    let metadata_tokens = vec![B160::default(); 1_000];
    assert!(
        provider
            .query_token_metadata(&metadata_tokens)
            .await
            .is_ok()
    );
    assert_eq!(requests.lock().unwrap().len(), 3);
}

#[tokio::test]
async fn invalid_token_pages_are_rejected_without_transport_calls() {
    let (provider, requests) = provider();

    assert!(matches!(
        provider
            .tokens(TokenListQuery {
                keywords: None,
                cursor: None,
                since_block: None,
                page_size: 0,
            })
            .await,
        Err(IndexerError::InvalidRequest { .. })
    ));
    assert!(matches!(
        provider
            .token_metadata(CursorPage {
                cursor: None,
                page_size: 5_001,
            })
            .await,
        Err(IndexerError::InvalidRequest { .. })
    ));
    assert!(matches!(
        provider
            .token_transfers(TokenTransfersQuery {
                token: B160::default(),
                cursor: None,
                page_size: 0,
            })
            .await,
        Err(IndexerError::InvalidRequest { .. })
    ));
    let one_address = [B160::default()];
    let too_many_addresses = vec![B160::default(); 101];
    assert!(matches!(
        provider.token_balances(&[], &one_address).await,
        Err(IndexerError::InvalidRequest { .. })
    ));
    assert!(matches!(
        provider.realtime_token_balances(&one_address, &[]).await,
        Err(IndexerError::InvalidRequest { .. })
    ));
    assert!(matches!(
        provider
            .token_balances(&too_many_addresses, &one_address)
            .await,
        Err(IndexerError::InvalidRequest { .. })
    ));
    let too_many_metadata = vec![B160::default(); 1_001];
    assert!(matches!(
        provider.query_token_metadata(&too_many_metadata).await,
        Err(IndexerError::InvalidRequest { .. })
    ));
    assert!(requests.lock().unwrap().is_empty());
}

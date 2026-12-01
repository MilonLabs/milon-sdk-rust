use bytes::Bytes;
use http::{Method, StatusCode};
use milon_client::indexer::{
    AccountTokenQuery, B160, HttpClient, IndexerAccountExt, IndexerError, IndexerRequest,
    IndexerResponse, OwnedTokenListQuery, PublicKey, RootProvider, TopAccountsQuery,
    TransportError,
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
            let path = request.path().to_owned();
            recorded.lock().unwrap().push(RecordedRequest {
                method: request.method().clone(),
                path: path.clone(),
                query_pairs: request.query_pairs().to_vec(),
                body: request.body().cloned(),
            });
            let body: &[u8] = match path.as_str() {
				"accounts/by-public-key" => br#"{"code":"000000","msg":"Success","data":[[{"account":"account-1","signer_index":0,"weight":1,"threshold":1}],[{"account":"account-2","signer_index":1,"weight":2,"threshold":2}],[{"account":"account-1","signer_index":0,"weight":1,"threshold":1}]]}"#,
				"account/token-list" => br#"{"code":"000000","msg":"Success","data":{"items":[],"page_size":17,"has_more":false,"next_cursor":null}}"#,
				"account/owned-token-list" => br#"{"code":"000000","msg":"Success","data":{"items":[],"page_size":13,"has_more":false,"next_cursor":null,"snapshot_block":42}}"#,
				"dids/batch" => br#"{"code":"000000","msg":"Success","data":[{"document":[1,2,3],"deactivated":false,"version":1},null,{"document":[4],"deactivated":true,"version":2}]}"#,
				"account/did" => br#"{"code":"000000","msg":"Success","data":{"account":"account","native_token_balance":123,"total_transactions":7,"did":"did:milon:example","display_name":"Example","created_on":1,"latest_activity":2,"deactivated":false}}"#,
				"accounts/overview" => br#"{"code":"000000","msg":"Success","data":{"total_accounts":10,"token_holders":3}}"#,
				"accounts/top" => br#"{"code":"000000","msg":"Success","data":{"token":"token","items":[],"page_size":19,"has_more":false,"next_cursor":null}}"#,
				_ => panic!("unexpected path: {path}"),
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
async fn account_methods_record_exact_requests_and_decode_typed_payloads() {
    let (provider, requests) = provider();
    let account = B160::from([1_u8; 20]);
    let token = B160::from([2_u8; 20]);
    let first_key = PublicKey::ED25519([1_u8; 32]);
    let second_key = PublicKey::ED25519([2_u8; 32]);
    let public_keys = [first_key, second_key, first_key];
    let signer_rows = provider
        .accounts_by_public_keys(&public_keys)
        .await
        .unwrap();
    assert_eq!(signer_rows.len(), 3);
    assert_eq!(signer_rows[0][0].account, "account-1");
    assert_eq!(signer_rows[1][0].account, "account-2");
    assert_eq!(signer_rows[2][0].account, "account-1");

    let cursor = "+/=%?&# opaque cursor 🧭".to_owned();
    let token_page = provider
        .account_token_list(AccountTokenQuery {
            account,
            keywords: Some(token),
            cursor: Some(cursor.clone()),
            page_size: 17,
        })
        .await
        .unwrap();
    assert_eq!(token_page.page_size, 17);

    let owned_page = provider
        .owned_token_list(OwnedTokenListQuery {
            account,
            cursor: Some(cursor.clone()),
            page_size: 13,
        })
        .await
        .unwrap();
    assert_eq!(owned_page.page_size, 13);
    assert_eq!(owned_page.snapshot_block, Some(42));

    let addresses = [account, token, account];
    let dids = provider.batch_dids(&addresses).await.unwrap();
    assert_eq!(dids.len(), 3);
    assert_eq!(dids[0].as_ref().map(|snapshot| snapshot.version), Some(1));
    assert!(dids[1].is_none());
    assert_eq!(dids[2].as_ref().map(|snapshot| snapshot.version), Some(2));

    let info = provider.account_info(account).await.unwrap();
    assert_eq!(info.native_token_balance, 123);
    assert_eq!(info.did.as_deref(), Some("did:milon:example"));

    let overview_without_token = provider.accounts_overview(None).await.unwrap();
    assert_eq!(overview_without_token.total_accounts, 10);

    let overview_with_token = provider.accounts_overview(Some(token)).await.unwrap();
    assert_eq!(overview_with_token.token_holders, 3);

    let top_page = provider
        .top_accounts(TopAccountsQuery {
            token: Some(token),
            cursor: Some(cursor.clone()),
            page_size: 19,
        })
        .await
        .unwrap();
    assert_eq!(top_page.page_size, 19);

    let recorded = requests.lock().unwrap().clone();
    let public_key_body = recorded[0].body.clone();
    let did_batch_body = recorded[3].body.clone();
    assert_eq!(recorded, vec![
        RecordedRequest {
            method: Method::POST,
            path: "accounts/by-public-key".to_owned(),
            query_pairs: Vec::new(),
            body: public_key_body,
        },
        RecordedRequest {
            method: Method::GET,
            path: "account/token-list".to_owned(),
            query_pairs: vec![
                ("account".to_owned(), account.to_bs58()),
                ("keywords".to_owned(), token.to_bs58()),
                ("cursor".to_owned(), cursor.clone()),
                ("page_size".to_owned(), "17".to_owned()),
            ],
            body: None,
        },
        RecordedRequest {
            method: Method::GET,
            path: "account/owned-token-list".to_owned(),
            query_pairs: vec![
                ("account".to_owned(), account.to_bs58()),
                ("cursor".to_owned(), cursor.clone()),
                ("page_size".to_owned(), "13".to_owned()),
            ],
            body: None,
        },
        RecordedRequest {
            method: Method::POST,
            path: "dids/batch".to_owned(),
            query_pairs: Vec::new(),
            body: did_batch_body,
        },
        RecordedRequest {
            method: Method::GET,
            path: "account/did".to_owned(),
            query_pairs: vec![("account".to_owned(), account.to_bs58())],
            body: None,
        },
        RecordedRequest {
            method: Method::GET,
            path: "accounts/overview".to_owned(),
            query_pairs: Vec::new(),
            body: None,
        },
        RecordedRequest {
            method: Method::GET,
            path: "accounts/overview".to_owned(),
            query_pairs: vec![("token".to_owned(), token.to_bs58())],
            body: None,
        },
        RecordedRequest {
            method: Method::GET,
            path: "accounts/top".to_owned(),
            query_pairs: vec![
                ("token".to_owned(), token.to_bs58()),
                ("cursor".to_owned(), cursor),
                ("page_size".to_owned(), "19".to_owned()),
            ],
            body: None,
        },
    ]);

    let recorded = requests.lock().unwrap();
    assert_eq!(
        body_json(&recorded[0]),
        serde_json::json!({
            "public_key": [vec![1_u8; 32], vec![2_u8; 32], vec![1_u8; 32]],
        })
    );
    assert_eq!(
        body_json(&recorded[3]),
        serde_json::json!({
            "addresses": [vec![1_u8; 20], vec![2_u8; 20], vec![1_u8; 20]],
        })
    );
}

#[tokio::test]
async fn oversized_batches_and_invalid_pages_are_rejected_without_transport_calls() {
    let (provider, requests) = provider();
    let public_keys = vec![PublicKey::default(); 101];
    let addresses = vec![B160::default(); 101];

    assert!(matches!(
        provider.accounts_by_public_keys(&public_keys).await,
        Err(IndexerError::InvalidRequest { .. })
    ));
    assert!(matches!(
        provider.batch_dids(&addresses).await,
        Err(IndexerError::InvalidRequest { .. })
    ));
    assert!(matches!(
        provider
            .account_token_list(AccountTokenQuery {
                account: B160::default(),
                keywords: None,
                cursor: None,
                page_size: 0,
            })
            .await,
        Err(IndexerError::InvalidRequest { .. })
    ));
    assert!(matches!(
        provider
            .top_accounts(TopAccountsQuery {
                token: None,
                cursor: None,
                page_size: 5_001,
            })
            .await,
        Err(IndexerError::InvalidRequest { .. })
    ));
    assert!(matches!(
        provider
            .owned_token_list(OwnedTokenListQuery {
                account: B160::default(),
                cursor: None,
                page_size: 5_001,
            })
            .await,
        Err(IndexerError::InvalidRequest { .. })
    ));
    assert!(requests.lock().unwrap().is_empty());
}

use bytes::Bytes;
use http::{Method, StatusCode};
use milon_client::indexer::{
    B160, B256, HttpClient, IndexerError, IndexerRequest, IndexerResponse, IndexerTransactionExt,
    RootProvider, TransactionQuery, TransportError,
};
use std::sync::{Arc, Mutex};
use tower::service_fn;

#[derive(Clone, Debug, PartialEq, Eq)]
struct RecordedRequest {
    method: Method,
    path: String,
    query_pairs: Vec<(String, String)>,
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
            });
            let body: &[u8] = match request.path() {
				"transactions/overview" => br#"{"code":"000000","msg":"Success","data":{"total":13}}"#,
				"transactions" => br#"{"code":"000000","msg":"Success","data":{"items":[],"page_size":31,"has_more":false,"next_cursor":null}}"#,
				_ if request.path().starts_with("remote/txn/") => br#"{"code":"000000","msg":"Success","data":{"tx_hash":"transaction","status":"Succeeded","error_code":null,"error_reason":null,"block_height":42,"time":null,"payer":null,"amount":null,"fee":0,"instructions":[]}}"#,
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

#[tokio::test]
async fn transaction_methods_record_exact_requests_and_decode_typed_payloads() {
    let (provider, requests) = provider();
    let hash = B256::from([3_u8; 32]);
    let account = B160::from([4_u8; 20]);
    let cursor = "+/=%?&# opaque cursor 🧭".to_owned();

    let overview = provider.transactions_overview().await.unwrap();
    assert_eq!(overview.total, 13);

    let detail = provider.transaction(hash).await.unwrap();
    assert_eq!(detail.block_height, 42);

    let page = provider
        .transactions(TransactionQuery {
            cursor: Some(cursor.clone()),
            page_size: 31,
            block_height: Some(42),
            account: Some(account),
        })
        .await
        .unwrap();
    assert_eq!(page.page_size, 31);

    assert_eq!(*requests.lock().unwrap(), [
        RecordedRequest {
            method: Method::GET,
            path: "transactions/overview".to_owned(),
            query_pairs: Vec::new(),
        },
        RecordedRequest {
            method: Method::GET,
            path: format!("remote/txn/{}", hash.to_bs58()),
            query_pairs: Vec::new(),
        },
        RecordedRequest {
            method: Method::GET,
            path: "transactions".to_owned(),
            query_pairs: vec![
                ("cursor".to_owned(), cursor),
                ("page_size".to_owned(), "31".to_owned()),
                ("block_height".to_owned(), "42".to_owned()),
                ("account".to_owned(), account.to_bs58()),
            ],
        },
    ]);
}

#[tokio::test]
async fn invalid_transaction_page_is_rejected_without_transport_call() {
    let (provider, requests) = provider();
    let result = provider
        .transactions(TransactionQuery {
            cursor: None,
            page_size: 0,
            block_height: None,
            account: None,
        })
        .await;

    assert!(matches!(result, Err(IndexerError::InvalidRequest { .. })));
    assert!(requests.lock().unwrap().is_empty());
}

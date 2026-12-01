use bytes::Bytes;
use http::{Method, StatusCode};
use milon_client::indexer::{
    CursorPage, IndexerBlockExt, IndexerClient, IndexerError, IndexerRequest, IndexerResponse,
    RootProvider, TransportError,
};
use std::sync::{Arc, Mutex};
use tower::service_fn;

#[derive(Debug, PartialEq, Eq)]
struct RecordedRequest {
    method: Method,
    path: String,
    query_pairs: Vec<(String, String)>,
}

fn provider() -> (RootProvider, Arc<Mutex<Vec<RecordedRequest>>>) {
    let requests = Arc::new(Mutex::new(Vec::new()));
    let recorded = Arc::clone(&requests);
    let client = IndexerClient::from_transport(service_fn(move |request: IndexerRequest| {
        let recorded = Arc::clone(&recorded);
        async move {
            recorded.lock().unwrap().push(RecordedRequest {
                method: request.method().clone(),
                path: request.path().to_owned(),
                query_pairs: request.query_pairs().to_vec(),
            });
            let body: &[u8] = match request.path() {
				"blocks/overview" => br#"{"code":"000000","msg":"Success","data":{"lasted_block":7,"total_transactions":0,"total_accounts":0,"total_tokens":0}}"#,
			"blocks" => br#"{"code":"000000","msg":"Success","data":{"items":[],"page_size":37,"has_more":false,"next_cursor":null}}"#,
			_ => br#"{"code":"000000","msg":"Success","data":{"block_height":42,"block_time":null,"block_hash":null,"epoch":0,"slot":0,"rewards":null,"leader":null,"transactions":{"total":0,"succeeded":0,"failed":0},"transfer_count":0,"gas_used":0}}"#,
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
async fn block_methods_record_exact_requests_and_decode_typed_payloads() {
    let (provider, requests) = provider();
    assert_eq!(provider.blocks_overview().await.unwrap().lasted_block, 7);

    let cursor = "+/=%?&#opaque cursor 🧭".to_owned();
    let page = provider
        .blocks(CursorPage {
            cursor: Some(cursor.clone()),
            page_size: 37,
        })
        .await
        .unwrap();
    assert_eq!(page.page_size, 37);

    let detail = provider
        .block(42)
        .await
        .unwrap()
        .expect("block should exist");
    assert_eq!(detail.block_height, 42);

    assert_eq!(*requests.lock().unwrap(), [
        RecordedRequest {
            method: Method::GET,
            path: "blocks/overview".to_owned(),
            query_pairs: Vec::new(),
        },
        RecordedRequest {
            method: Method::GET,
            path: "blocks".to_owned(),
            query_pairs: vec![
                ("cursor".to_owned(), cursor),
                ("page_size".to_owned(), "37".to_owned())
            ],
        },
        RecordedRequest {
            method: Method::GET,
            path: "blocks/42".to_owned(),
            query_pairs: Vec::new(),
        },
    ]);
}

#[tokio::test]
async fn invalid_page_is_rejected_without_transport_call() {
    let (provider, requests) = provider();
    let result = provider
        .blocks(CursorPage {
            cursor: None,
            page_size: 0,
        })
        .await;

    assert!(matches!(result, Err(IndexerError::InvalidRequest { .. })));
    assert!(requests.lock().unwrap().is_empty());
}

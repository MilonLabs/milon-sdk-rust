use milon_client::indexer::{BlockDetail, BlockListPage, BlockOverview};

#[test]
fn deserializes_block_overview() {
    let overview: BlockOverview = serde_json::from_str(
        r#"{
            "lasted_block": 1024,
            "total_transactions": 50000,
            "total_accounts": 1200,
            "total_tokens": 48
        }"#,
    )
    .expect("block overview JSON should deserialize");

    assert_eq!(overview.lasted_block, 1024);
    assert_eq!(overview.total_transactions, 50000);
}

#[test]
fn deserializes_block_list_page() {
    let page: BlockListPage = serde_json::from_str(
        r#"{
            "items": [{
                "block_height": 1024,
                "block_time": 1720000000,
                "proposer": "milon1proposer",
                "tx_count": 12,
                "rewards": 7,
                "gas_used": 8000,
                "burnt_fees": 2
            }],
            "page_size": 20,
            "has_more": true,
            "next_cursor": "eyJvZmZzZXQiOjIwfQ=="
        }"#,
    )
    .expect("block list page JSON should deserialize");

    assert_eq!(page.items.len(), 1);
    assert_eq!(page.items[0].block_height, 1024);
    assert_eq!(page.items[0].proposer.as_deref(), Some("milon1proposer"));
    assert!(page.has_more);
}

#[test]
fn deserializes_minimal_block_detail() {
    let detail: BlockDetail = serde_json::from_str(
        r#"{
            "block_height": 1024,
            "block_time": null,
            "block_hash": null,
            "epoch": 9,
            "slot": 10,
            "rewards": null,
            "leader": null,
            "transactions": {
                "total": 0,
                "succeeded": 0,
                "failed": 0
            },
            "transfer_count": 0,
            "gas_used": 0
        }"#,
    )
    .expect("minimal block detail JSON should deserialize");

    assert_eq!(detail.block_height, 1024);
    assert!(detail.block_hash.is_none());
    assert_eq!(detail.epoch, 9);
    assert_eq!(detail.slot, 10);
    assert_eq!(detail.transactions.total, 0);
}

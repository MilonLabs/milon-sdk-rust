use milon_client::indexer::{
    AccountInfo, BalanceCell, BlockDetail, TokenInfo, TokenMetadata, TransInfo,
    TransactionListPage, TransactionStatus,
};
use milon_idl_core::{NamedToken, Token};

#[test]
fn account_and_token_metadata_decode_without_internal_watermarks() {
    let account: AccountInfo = serde_json::from_value(serde_json::json!({
        "account": "account",
        "native_token_balance": 10,
        "total_transactions": 2,
        "did": null,
        "display_name": null,
        "created_on": null,
        "latest_activity": null,
        "deactivated": null
    }))
    .expect("account fixture should decode");
    assert_eq!(account.updated_block, None);

    let metadata: TokenMetadata = serde_json::from_value(serde_json::json!({
        "token": "token",
        "name": "Milon",
        "symbol": "MIL",
        "decimals": 9,
        "icon_url": null,
        "verified": null
    }))
    .expect("metadata fixture should decode");
    assert_eq!(metadata.updated_block, 0);
}

#[test]
fn nested_pages_and_status_decode_from_wire_json() {
    let page: TransactionListPage = serde_json::from_value(serde_json::json!({
        "items": [{
            "tx_hash": "hash",
            "status": "Succeeded",
            "error_code": null,
            "error_reason": null,
            "block_height": 7,
            "time": null,
            "payer": null,
            "instructions": [],
            "fee": 0
        }],
        "page_size": 20,
        "has_more": false,
        "next_cursor": null
    }))
    .expect("transaction page fixture should decode");
    assert_eq!(page.items[0].status, TransactionStatus::Succeeded);

    let _detail: BlockDetail = serde_json::from_value(serde_json::json!({
        "block_height": 7,
        "block_time": null,
        "block_hash": null,
        "epoch": 0,
        "slot": 0,
        "rewards": null,
        "leader": null,
        "transactions": {"total": 0, "succeeded": 0, "failed": 0},
        "transfer_count": 0,
        "gas_used": 0
    }))
    .expect("block fixture should decode");

    let _balance: BalanceCell = serde_json::from_value(serde_json::json!({
        "address": "account",
        "token": "token",
        "balance": 5
    }))
    .expect("balance fixture should decode");

    let _info: TokenInfo = serde_json::from_value(serde_json::json!({
        "token": "token",
        "metadata": null,
        "supply": null,
        "stats": null
    }))
    .expect("token info fixture should decode");
}

#[test]
fn transaction_detail_decodes_idl_tokens_from_wire_json() {
    let transaction: TransInfo = serde_json::from_value(serde_json::json!({
        "tx_hash": "hash",
        "status": "Pending",
        "error_code": null,
        "error_reason": null,
        "block_height": 7,
        "time": null,
        "payer": null,
        "amount": null,
        "fee": 0,
        "instructions": [{
            "app_id": 2,
            "app_name": "token",
            "instruction_name": "Approve",
            "token": {
                "method": "Approve",
                "fields": [
                    {"name": "owner", "value": "MBey8wV51NxKbWsK2qnfspR8tXB"},
                    {"name": "amount", "value": 400}
                ]
            }
        }]
    }))
    .expect("transaction fixture should decode");
    assert_eq!(transaction.instructions, Token::Struct {
        name: "Approve",
        fields: vec![
            NamedToken {
                name: "owner",
                value: Token::String("MBey8wV51NxKbWsK2qnfspR8tXB".to_owned()),
            },
            NamedToken {
                name: "amount",
                value: Token::U64(400),
            },
        ],
    });
}

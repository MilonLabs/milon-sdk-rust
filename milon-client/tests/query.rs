use milon_client::indexer::{
    AccountTokenQuery, B160, CursorPage, TokenListQuery, TokenTransfersQuery, TopAccountsQuery,
    TransactionQuery,
};

fn address(byte: u8) -> B160 {
    B160::from([byte; 20])
}

#[test]
fn defaults_use_twenty_and_leave_optional_filters_empty() {
    assert_eq!(CursorPage::default().page_size, 20);
    assert_eq!(TopAccountsQuery::default().page_size, 20);
    assert_eq!(TokenListQuery::default().page_size, 20);
    assert_eq!(TransactionQuery::default().page_size, 20);
    assert_eq!(TopAccountsQuery::default().token, None);
    assert_eq!(TokenListQuery::default().keywords, None);
    assert_eq!(TokenListQuery::default().since_block, None);
    assert_eq!(TransactionQuery::default().account, None);
    assert_eq!(TransactionQuery::default().block_height, None);
}

#[test]
fn required_query_constructors_preserve_strongly_typed_addresses() {
    let account = address(1);
    let token = address(2);
    assert_eq!(AccountTokenQuery::new(account).account, account);
    assert_eq!(TokenTransfersQuery::new(token).token, token);
    assert_eq!(AccountTokenQuery::new(account).page_size, 20);
    assert_eq!(TokenTransfersQuery::new(token).page_size, 20);
}

#[test]
fn every_query_rejects_page_sizes_outside_the_contract() {
    assert!(
        CursorPage {
            cursor: None,
            page_size: 0
        }
        .validate()
        .is_err()
    );
    assert!(
        CursorPage {
            cursor: None,
            page_size: 5_001
        }
        .validate()
        .is_err()
    );
    assert!(
        AccountTokenQuery {
            account: address(1),
            keywords: None,
            cursor: None,
            page_size: 0
        }
        .validate()
        .is_err()
    );
    assert!(
        TopAccountsQuery {
            token: None,
            cursor: None,
            page_size: 5_001
        }
        .validate()
        .is_err()
    );
    assert!(
        TokenListQuery {
            keywords: None,
            cursor: None,
            since_block: None,
            page_size: 0
        }
        .validate()
        .is_err()
    );
    assert!(
        TokenTransfersQuery {
            token: address(2),
            cursor: None,
            page_size: 5_001
        }
        .validate()
        .is_err()
    );
    assert!(
        TransactionQuery {
            cursor: None,
            page_size: 0,
            block_height: None,
            account: None
        }
        .validate()
        .is_err()
    );
}

#[test]
fn every_query_accepts_contract_boundaries() {
    assert!(
        CursorPage {
            cursor: None,
            page_size: 1
        }
        .validate()
        .is_ok()
    );
    assert!(
        CursorPage {
            cursor: None,
            page_size: 5_000
        }
        .validate()
        .is_ok()
    );
    assert!(
        AccountTokenQuery {
            account: address(1),
            keywords: None,
            cursor: None,
            page_size: 1
        }
        .validate()
        .is_ok()
    );
    assert!(
        TopAccountsQuery {
            token: None,
            cursor: None,
            page_size: 5_000
        }
        .validate()
        .is_ok()
    );
    assert!(
        TokenListQuery {
            keywords: None,
            cursor: None,
            since_block: None,
            page_size: 1
        }
        .validate()
        .is_ok()
    );
    assert!(
        TokenTransfersQuery {
            token: address(2),
            cursor: None,
            page_size: 5_000
        }
        .validate()
        .is_ok()
    );
    assert!(
        TransactionQuery {
            cursor: None,
            page_size: 1,
            block_height: None,
            account: None
        }
        .validate()
        .is_ok()
    );
}

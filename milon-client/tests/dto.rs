#[test]
fn cursor_page_uses_the_default_page_size() {
    let page = milon_client::indexer::CursorPage::default();
    assert_eq!(page.cursor, None);
    assert_eq!(page.page_size(), 20);
}

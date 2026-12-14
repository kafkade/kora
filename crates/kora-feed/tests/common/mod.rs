//! Helpers shared by integration tests.

/// Assert that `rendered` reveals no part of any address beyond its host:
/// neither the full address, its user information, nor its path and query.
pub fn assert_no_address(rendered: &str, addresses: &[&str]) {
    for address in addresses {
        assert!(
            !rendered.contains(address),
            "output reveals a full address: {rendered}"
        );
        let Some((_, rest)) = address.split_once("://") else {
            continue;
        };
        let (authority, path) = rest.split_once('/').unwrap_or((rest, ""));
        if let Some((user_info, _)) = authority.split_once('@') {
            assert!(
                !rendered.contains(user_info),
                "output reveals user information: {rendered}"
            );
        }
        let path = format!("/{path}");
        if path.len() > 1 {
            assert!(
                !rendered.contains(&path),
                "output reveals an address path or query: {rendered}"
            );
        }
    }
}

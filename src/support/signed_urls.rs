//! Checking a signed link against addresses the app was served at before.

/// Whether `path` and `query` carry a valid signature for any of `origins` (e.g.
/// `https://old.example`), using the app's keys.
pub fn valid_for_any(origins: &[String], path: &str, query: Option<&str>) -> bool {
    let config = laravel::config();
    origins.iter().any(|origin| {
        laravel_http::routing::signed::verify(&config.app, origin, path, query, &[], std::time::SystemTime::now())
            .is_ok()
    })
}

/// `path` (with any query) signed for `origin`, as an absolute URL: what a link signed at that
/// address looks like.
pub fn sign_for(origin: &str, path: &str) -> laravel::Result<String> {
    laravel_http::routing::signed::sign_path(&laravel::config().app, origin, path)
}

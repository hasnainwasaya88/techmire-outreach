mod handle_inertia_requests;

use laravel::http::{Next, middleware};
use laravel::prelude::*;

pub use handle_inertia_requests::HandleInertiaRequests;

/// Keeps redirects on https when the app is served over https (APP_URL starts with https://) but
/// the reverse proxy in front doesn't say so with `X-Forwarded-Proto`. Without it the app builds
/// `http://` redirects, which browsers block from an https page, so logins and forms seem to
/// hang until a refresh.
#[middleware]
pub async fn secure_redirects(request: Request, next: Next) -> Response {
    let mut response = next.run(request).await;
    let app_url = laravel::config().app.url.clone();
    for name in ["location", "x-inertia-location"] {
        let rewritten = response
            .headers()
            .get(name)
            .and_then(|value| value.to_str().ok())
            .and_then(|value| secure_location(value, &app_url));
        if let Some(value) = rewritten.and_then(|value| value.parse().ok()) {
            response.headers_mut().insert(name, value);
        }
    }
    response
}

/// `location` on https when it is an `http://` URL on the app's own host and `app_url` is https.
pub fn secure_location(location: &str, app_url: &str) -> Option<String> {
    let host = app_url.strip_prefix("https://")?.trim_end_matches('/');
    let rest = location.strip_prefix(&format!("http://{host}"))?;
    (rest.is_empty() || rest.starts_with(['/', '?', '#'])).then(|| format!("https://{host}{rest}"))
}

use laravel::auth::{Authenticate, RedirectIfAuthenticated, RequireVerifiedEmail};
use laravel::http::middleware::Throttle;
use laravel::prelude::*;

use crate::http::handlers::{
    audit_logs, auth, contacts, dashboard, passwords, sections, verification,
};

pub fn routes(route: &mut Router) {
    route.get("/", async || Redirect::to("/dashboard"));

    route.middleware(RedirectIfAuthenticated).group(|route| {
        route.get("/login", auth::show_login);
        route.post("/login", auth::login);
        route.get("/register", auth::show_register);
        route
            .post("/register", auth::register)
            .middleware(Throttle::per_minute(10).bucket("register"));

        route.get("/forgot-password", passwords::show_forgot_password);
        route
            .post("/forgot-password", passwords::send_reset_link)
            .middleware(Throttle::per_minute(6).bucket("password-reset"));
        route.get("/reset-password/{token}", passwords::show_reset_password);
        route.post("/reset-password", passwords::reset_password);
    });

    route.middleware(Authenticate).group(|route| {
        route.post("/logout", auth::logout);

        route.get("/verify-email", verification::notice);
        route
            .post("/verify-email", verification::resend)
            .middleware(Throttle::per_minute(6).bucket("verification-resend"));
        route
            .get("/verify-email/{id}/{hash}", verification::verify)
            .middleware(Throttle::per_minute(6).bucket("verification-verify"));
    });

    route.middleware(Authenticate).middleware(RequireVerifiedEmail).group(|route| {
        route.get("/dashboard", dashboard::show);

        route.get("/contacts", contacts::index);
        route.post("/contacts", contacts::store);
        route.get("/contacts/{contact}", contacts::show);
        route.put("/contacts/{contact}", contacts::update);
        route.delete("/contacts/{contact}", contacts::destroy);

        route.get("/audit-logs", audit_logs::index);

        route.get("/mailboxes", sections::mailboxes);
        route.get("/domains", sections::domains);
        route.get("/campaigns", sections::campaigns);
        route.get("/inbox", sections::inbox);
        route.get("/suppression", sections::suppression);
        route.get("/settings", sections::settings);
    });

    route.fallback(async || laravel::abort(404));
}

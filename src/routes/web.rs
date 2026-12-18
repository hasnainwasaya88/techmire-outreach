use laravel::auth::{Authenticate, RedirectIfAuthenticated, RequireVerifiedEmail};
use laravel::http::middleware::{LimitUploads, PreventRequestForgery, Throttle};
use laravel::prelude::*;

use crate::http::handlers::{
    audit_logs, auth, campaign_auto_launches, campaign_enrollments, campaign_launches, campaign_reviews,
    campaign_risky_addresses, campaign_steps, campaigns, contact_data_exports, contact_exports, contact_list_members,
    contact_lists, contact_verifications, contacts, conversation_replies, conversations, daily_summaries, dashboard,
    domain_checks, domains, import_confirmations, imports, inbox_message_categories, inbox_syncs, mailbox_activation,
    mailbox_connection_tests, mailbox_test_emails, mailboxes, member_access_emails, passwords, sending_pauses,
    settings, suppression_exports, suppression_imports, suppressions, templates, unsubscribe, verification,
    verification_imports, verification_runs,
};

pub fn routes(route: &mut Router) {
    route.get("/", async || Redirect::to("/dashboard"));

    // The unsubscribe link in every campaign email. Mail providers' one-click POST carries no CSRF token.
    route
        .get("/u/{token}", unsubscribe::show)
        .middleware(Throttle::per_minute(30).bucket("unsubscribe"));
    route
        .post("/u/{token}", unsubscribe::store)
        .middleware(Throttle::per_minute(30).bucket("unsubscribe"))
        .without_middleware::<PreventRequestForgery>();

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

    route
        .middleware(Authenticate)
        .middleware(RequireVerifiedEmail)
        .group(|route| {
            route.get("/dashboard", dashboard::show);
            route.get("/summary", daily_summaries::index);

            route.get("/contacts", contacts::index);
            route.post("/contacts", contacts::store);
            route.get("/contacts/export", contact_exports::index);
            route
                .post("/contacts/verification-runs", verification_runs::store)
                .middleware(Throttle::per_minute(6).bucket("verification-runs"));
            route.post("/contacts/verification-imports", verification_imports::store);
            route.get("/contacts/{contact}", contacts::show);
            route.get("/contacts/{contact}/data-export", contact_data_exports::show);
            route
                .post("/contacts/{contact}/verification", contact_verifications::store)
                .middleware(Throttle::per_minute(30).bucket("contact-verification"));
            route.put("/contacts/{contact}", contacts::update);
            route.delete("/contacts/{contact}", contacts::destroy);

            route.get("/lists", contact_lists::index);
            route.post("/lists", contact_lists::store);
            route.delete("/lists/{contact_list}", contact_lists::destroy);
            route.post("/lists/{contact_list}/contacts", contact_list_members::store);

            route.get("/imports", imports::index);
            route.get("/imports/create", imports::create);
            route
                .post("/imports", imports::store)
                .middleware(LimitUploads::megabytes(12));
            route.get("/imports/{import}", imports::show);
            route.put("/imports/{import}", imports::update);
            route.post("/imports/{import}/confirmation", import_confirmations::store);

            route.get("/suppression", suppressions::index);
            route.post("/suppression", suppressions::store);
            route.get("/suppression/export", suppression_exports::index);
            route.post("/suppression/imports", suppression_imports::store);
            route.delete("/suppression/{suppression}", suppressions::destroy);

            route.get("/settings", settings::show);
            route
                .post("/members/{user}/access-email", member_access_emails::store)
                .middleware(Throttle::per_minute(10).bucket("member-access-emails"));
            route.put("/settings", settings::update);

            route.get("/audit-logs", audit_logs::index);

            route.get("/domains", domains::index);
            route.post("/domains", domains::store);
            route.get("/domains/{domain}", domains::show);
            route.put("/domains/{domain}", domains::update);
            route.delete("/domains/{domain}", domains::destroy);
            route
                .post("/domains/{domain}/checks", domain_checks::store)
                .middleware(Throttle::per_minute(10).bucket("domain-checks"));

            route.get("/mailboxes", mailboxes::index);
            route.get("/mailboxes/create", mailboxes::create);
            route.post("/mailboxes", mailboxes::store);
            route.get("/mailboxes/{mailbox}", mailboxes::show);
            route.get("/mailboxes/{mailbox}/edit", mailboxes::edit);
            route.put("/mailboxes/{mailbox}", mailboxes::update);
            route.delete("/mailboxes/{mailbox}", mailboxes::destroy);
            route.post("/mailboxes/{mailbox}/activation", mailbox_activation::store);
            route.delete("/mailboxes/{mailbox}/activation", mailbox_activation::destroy);
            route
                .post("/mailboxes/{mailbox}/connection-test", mailbox_connection_tests::store)
                .middleware(Throttle::per_minute(10).bucket("mailbox-connection-tests"));
            route
                .post("/mailboxes/{mailbox}/test-email", mailbox_test_emails::store)
                .middleware(Throttle::per_minute(5).bucket("mailbox-test-emails"));
            route.get("/campaigns", campaigns::index);
            route.post("/campaigns", campaigns::store);
            route.get("/campaigns/{campaign}", campaigns::show);
            route.put("/campaigns/{campaign}", campaigns::update);
            route.delete("/campaigns/{campaign}", campaigns::destroy);
            route.post("/campaigns/{campaign}/steps", campaign_steps::store);
            route.put("/steps/{sequence_step}", campaign_steps::update);
            route.delete("/steps/{sequence_step}", campaign_steps::destroy);
            route.post("/campaigns/{campaign}/review", campaign_reviews::store);
            route.post("/campaigns/{campaign}/auto-launch", campaign_auto_launches::store);
            route.delete("/campaigns/{campaign}/auto-launch", campaign_auto_launches::destroy);
            route.post("/campaigns/{campaign}/risky-addresses", campaign_risky_addresses::store);
            route.delete(
                "/campaigns/{campaign}/risky-addresses",
                campaign_risky_addresses::destroy,
            );
            route.delete("/campaigns/{campaign}/review", campaign_reviews::destroy);
            route.post("/campaigns/{campaign}/launch", campaign_launches::store);
            route.put("/campaigns/{campaign}/launch", campaign_launches::update);
            route.delete("/campaigns/{campaign}/launch", campaign_launches::destroy);
            route.put("/enrollments/{enrollment}", campaign_enrollments::update);
            route.post("/sending-pause", sending_pauses::store);
            route.delete("/sending-pause", sending_pauses::destroy);

            route.get("/templates", templates::index);
            route.post("/templates", templates::store);
            route.put("/templates/{template}", templates::update);
            route.delete("/templates/{template}", templates::destroy);

            route.get("/inbox", conversations::index);
            route
                .post("/inbox/sync", inbox_syncs::store)
                .middleware(Throttle::per_minute(6).bucket("inbox-sync"));
            route.put(
                "/inbox/messages/{inbox_message}/category",
                inbox_message_categories::update,
            );
            route.get("/inbox/{conversation}", conversations::show);
            route.put("/inbox/{conversation}", conversations::update);
            route
                .post("/inbox/{conversation}/replies", conversation_replies::store)
                .middleware(Throttle::per_minute(20).bucket("inbox-replies"));
        });

    route.fallback(async || laravel::abort(404));
}

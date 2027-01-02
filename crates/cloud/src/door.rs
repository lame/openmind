//! Which requests a door lets through to a company's Worker.

use crate::run::Door;

const UPKEEP: &str = "/api/upkeep/";
const MOVE: &str = "/api/move/";
const HOOKS: &str = "/hooks/";
const AUTH: &str = "/api/v1/auth/";
const OAUTH: &str = "/oauth/";
const OPENID: &str = "/oidc/";
const OPENID_PAGES: &str = "/api/v1/sites/openid/";
const PUBLIC: &str = "/api/v1/public/";
const SITES: &str = "/api/v1/sites/session/";
const EXPORTS_FOLDER: &str = "/api/v1/exports/";
const EXPORTS: &str = "/api/v1/exports";
const ME: &str = "/api/v1/me";
const COMPANY: &str = "/api/v1/company";
const EVALUATE: &str = "/api/v1/flags/evaluate";
const INSTANCE: &str = "/api/instance";
const STOP_EMAILS: &str = "/api/v1/marketing-emails/stop";
const PAUSE_EMAILS: &str = "/api/v1/marketing-emails/pause";
const MEDIA_LIST: &str = "/api/v1/marketing/media";
const MEDIA_FILE: &str = "/api/v1/marketing/media/file";
const MOVES: &str = "/api/v1/moves";
const MOVE_TICKET: &str = "/api/v1/moves/ticket";
const MOVE_END: &str = "/api/v1/moves/end";
/// How many browsers are too old is counted as ever.
const BROWSERS: &str = "/api/v1/browsers/note";
/// What was begun before, or is owed, can still be paid. Nothing new is sold.
const BOX: &str = "/api/v1/checkout/box/";
pub(crate) const STOP_AT_ONCE: &str = "/u/";

pub(crate) const COUNTS: [&str; 3] = [
    "/api/v1/flags/seen",
    "/api/v1/flags/track",
    "/api/v1/flags/shown",
];

pub(crate) const CLIENT_PATHS: [&str; 18] = [
    "/api/v1/bookings/create",
    "/api/v1/bookings/cancel",
    "/api/v1/bookings/change",
    "/api/v1/bookings/check-in",
    "/api/v1/courses/leave",
    "/api/v1/appointments/book",
    "/api/v1/appointments/move",
    "/api/v1/appointments/requests/create",
    "/api/v1/appointments/requests/withdraw",
    "/api/v1/appointments/requests/answer",
    "/api/v1/appointments/requests/accept",
    "/api/v1/appointments/standing/end",
    "/api/v1/webinars/sign-up",
    "/api/v1/live/cannot-come",
    "/api/v1/live/enter",
    "/api/v1/live/host-is-here",
    "/api/v1/live/trouble",
    "/api/v1/live/gift",
];

/// Whether a request with this method and path may reach the instance.
pub fn passes(door: Door, method: &str, path: &str) -> bool {
    if door == Door::Open {
        return true;
    }
    if is_unsafe(path) {
        return false;
    }
    if path.starts_with(UPKEEP) || path.starts_with(MOVE) || path.starts_with(HOOKS) {
        return true;
    }
    match door {
        Door::Open => true,
        Door::ReadOnly => read_only(method, path),
        Door::Closed => closed(method, path),
    }
}

/// Whether whoever asks reads JSON, and not a page.
pub fn speaks_json(path: &str) -> bool {
    path.starts_with("/api/") || path.starts_with(OPENID)
}

/// A path with these can point at another path than it seems to.
fn is_unsafe(path: &str) -> bool {
    path.contains('%')
        || path.contains("//")
        || path.split('/').any(|part| part == "." || part == "..")
}

fn read_only(method: &str, path: &str) -> bool {
    is_read(method)
        || is_always_read_only(path)
        || is_client_action(path)
        || is_leaving_email(path)
        || is_move_action(method, path)
}

fn is_move_action(method: &str, path: &str) -> bool {
    method == "POST" && (path == MOVE_TICKET || path == MOVE_END)
}

fn is_leaving_email(path: &str) -> bool {
    path == STOP_EMAILS || path == PAUSE_EMAILS
}

fn is_read(method: &str) -> bool {
    matches!(method, "GET" | "HEAD" | "OPTIONS")
}

fn is_always_read_only(path: &str) -> bool {
    [
        AUTH,
        OAUTH,
        OPENID,
        OPENID_PAGES,
        PUBLIC,
        SITES,
        EXPORTS_FOLDER,
    ]
    .iter()
    .any(|prefix| path.starts_with(prefix))
        || path == ME
        || path.starts_with("/api/v1/me/")
        || path == EVALUATE
        || path == BROWSERS
        || COUNTS.contains(&path)
}

fn is_client_action(path: &str) -> bool {
    CLIENT_PATHS.contains(&path) || path.starts_with(BOX) || path.starts_with(STOP_AT_ONCE)
}

fn closed(method: &str, path: &str) -> bool {
    is_web_file(method, path)
        || path.starts_with(AUTH)
        || is_get(method, path, ME)
        || is_get(method, path, COMPANY)
        || is_closed_read(method, path)
        || path == EXPORTS
        || path.starts_with(EXPORTS_FOLDER)
        || path.starts_with(STOP_AT_ONCE)
        || is_leaving_email(path)
        || is_owners_move(method, path)
}

/// A studio that is closed can still leave.
fn is_owners_move(method: &str, path: &str) -> bool {
    is_get(method, path, MOVES) || is_move_action(method, path)
}

fn is_closed_read(method: &str, path: &str) -> bool {
    is_get(method, path, INSTANCE)
        || is_get(method, path, MEDIA_LIST)
        || is_get(method, path, MEDIA_FILE)
}

fn is_web_file(method: &str, path: &str) -> bool {
    let is_outside = !path.starts_with("/api/")
        && !path.starts_with(OAUTH)
        && !path.starts_with(OPENID)
        && path != "/mcp"
        && !path.starts_with("/mcp/");
    matches!(method, "GET" | "HEAD") && is_outside
}

fn is_get(method: &str, path: &str, wanted: &str) -> bool {
    method == "GET" && path == wanted
}

#[cfg(test)]
mod tests {
    use openmind_app::action::{Command, Query};
    use openmind_app::checkout::news;
    use openmind_app::company::{GetCompany, GetInstance};
    use openmind_app::flags::asking::EvaluateFlags;
    use openmind_app::flags::counting::COUNTS as APP_COUNTS;
    use openmind_app::marketing::PAUSE_PAGE;
    use openmind_app::marketing::media::{self, ListMedia};
    use openmind_app::marketing::sending::{STOP_AT_ONCE as APP_STOP, STOP_PAGE};
    use openmind_app::me::GetMe;
    use openmind_app::sign_in::openid::server;
    use openmind_contract::appointments::{BookAppointment, MoveAppointment};
    use openmind_contract::bookings::{BookSession, CancelBooking, ChangeClass, CheckMyselfIn};
    use openmind_contract::checkout::StartCheckout;
    use openmind_contract::company::ChangeCompany;
    use openmind_contract::consents::{PauseWeMissYou, StopMarketing};
    use openmind_contract::courses::LeaveCourse;
    use openmind_contract::exports::{ListExports, ReadAllTables, ReadExport, StartExport};
    use openmind_contract::me::{SignOut, UpdateMe};
    use openmind_contract::older_browsers::NoteBrowser;
    use openmind_contract::online::{
        ClaimLiveGift, EnterLive, LeaveWebinar, ReportLiveTrouble, SayHostIsHere, SignUpForWebinar,
    };
    use openmind_contract::openid::AllowOpenId;
    use openmind_contract::payment_box::PayInBox;
    use openmind_contract::requests::{
        AcceptOffer, AnswerRequest, RequestAppointment, WithdrawRequest,
    };
    use openmind_contract::saved_cards::PayMyBill;
    use openmind_contract::sign_in::StartEmailSignIn;
    use openmind_contract::site_sessions::StartSiteSignIn;
    use openmind_contract::snapshot::GetSnapshot;
    use openmind_contract::standing::EndStandingTime;

    use super::*;

    fn command<T: Command>() -> &'static str {
        T::FACTS.path
    }

    fn query<T: Query>() -> &'static str {
        T::FACTS.path
    }

    fn check(cases: &[(Door, &str, &str, bool)]) {
        for &(door, method, path, wanted) in cases {
            assert_eq!(
                passes(door, method, path),
                wanted,
                "{door:?} {method} {path}"
            );
        }
    }

    #[test]
    fn every_door_lets_upkeep_and_hooks_through() {
        let combos = [
            ("GET", "/api/upkeep/state"),
            ("POST", "/api/upkeep/state"),
            ("DELETE", "/api/upkeep/state"),
            ("GET", "/api/upkeep/backup"),
            ("POST", "/api/upkeep/backup"),
            ("DELETE", "/api/upkeep/backup"),
            ("GET", "/hooks/news"),
            ("POST", "/hooks/news"),
            ("DELETE", "/hooks/news"),
            ("GET", "/api/move/state"),
            ("POST", "/api/move/take"),
            ("DELETE", "/api/move/take"),
        ];
        let mut cases = Vec::new();
        for door in [Door::Closed, Door::ReadOnly, Door::Open] {
            for (method, path) in combos {
                cases.push((door, method, path, true));
            }
        }
        check(&cases);
    }

    #[test]
    fn an_open_door_lets_everything_through() {
        let mut cases = Vec::new();
        for method in ["GET", "POST", "PATCH", "DELETE", "OPTIONS", "HEAD"] {
            for path in [
                "/api/v1/people",
                "/api/v1/me/x",
                "/../etc",
                "/a//b",
                "/a%2Fb",
            ] {
                cases.push((Door::Open, method, path, true));
            }
        }
        check(&cases);
    }

    #[test]
    fn a_read_only_door_lets_reads_and_clients_keep_their_own() {
        check(&[
            (Door::ReadOnly, "GET", "/api/v1/people", true),
            (Door::ReadOnly, "HEAD", "/api/v1/people", true),
            (Door::ReadOnly, "OPTIONS", "/api/v1/people", true),
            (Door::ReadOnly, "POST", "/api/v1/auth/passkey/start", true),
            (Door::ReadOnly, "POST", "/api/v1/auth/sign-out", true),
            (Door::ReadOnly, "POST", "/oauth/token", true),
            (Door::ReadOnly, "POST", "/api/v1/me", true),
            (Door::ReadOnly, "POST", "/api/v1/me/update", true),
            (Door::ReadOnly, "POST", "/api/v1/public/studio", true),
            (Door::ReadOnly, "POST", "/api/v1/sites/session/start", true),
            (Door::ReadOnly, "POST", "/api/v1/exports/start", true),
            (Door::ReadOnly, "POST", "/api/v1/flags/evaluate", true),
            (Door::ReadOnly, "POST", COUNTS[0], true),
            (Door::ReadOnly, "POST", COUNTS[1], true),
            (Door::ReadOnly, "POST", COUNTS[2], true),
            (Door::ReadOnly, "POST", command::<NoteBrowser>(), true),
            (Door::ReadOnly, "POST", "/u/token", true),
            (Door::ReadOnly, "POST", command::<PayMyBill>(), true),
            (Door::ReadOnly, "POST", command::<PayInBox>(), true),
            (Door::ReadOnly, "POST", command::<StartCheckout>(), false),
            (Door::Closed, "POST", command::<PayInBox>(), false),
            (Door::ReadOnly, "POST", "/oidc/token", true),
            (Door::ReadOnly, "POST", "/oidc/revoke", true),
            (Door::ReadOnly, "POST", "/api/v1/live/plan", false),
            (Door::ReadOnly, "POST", "/api/v1/live/change", false),
            (Door::ReadOnly, "POST", "/api/v1/live/stop", false),
            (Door::ReadOnly, "POST", "/api/v1/live/invite", false),
            (Door::ReadOnly, "POST", "/api/v1/sites/create", false),
            (Door::ReadOnly, "POST", "/api/v1/people", false),
            (Door::ReadOnly, "POST", "/api/v1/tags/create", false),
            (Door::ReadOnly, "POST", "/api/v1/mexico", false),
            (Door::ReadOnly, "POST", "/api/v1/me/../company", false),
            (Door::ReadOnly, "POST", "/mcp", false),
        ]);
    }

    #[test]
    fn a_read_only_door_lets_clients_change_their_own_bookings() {
        let cases: Vec<_> = CLIENT_PATHS
            .iter()
            .map(|path| (Door::ReadOnly, "POST", *path, true))
            .collect();
        check(&cases);
    }

    #[test]
    fn a_closed_door_lets_only_the_owner_exports_and_sign_in() {
        check(&[
            (Door::Closed, "GET", "/", true),
            (Door::Closed, "HEAD", "/index.html", true),
            (Door::Closed, "GET", "/assets/app.js", true),
            (Door::Closed, "GET", "/set-up", true),
            (Door::Closed, "POST", "/", false),
            (Door::Closed, "GET", "/mcp", false),
            (Door::Closed, "GET", "/mcp/token", false),
            (Door::Closed, "GET", "/api/v1/people", false),
            (Door::Closed, "GET", "/oauth/token", false),
            (Door::Closed, "POST", "/oauth/token", false),
            (Door::Closed, "GET", "/oidc/userinfo", false),
            (Door::Closed, "POST", "/oidc/token", false),
            (Door::Closed, "GET", "/api/v1/auth/email/start", true),
            (Door::Closed, "POST", "/api/v1/auth/email/start", true),
            (Door::Closed, "DELETE", "/api/v1/auth/email/start", true),
            (Door::Closed, "GET", "/api/v1/exports", true),
            (Door::Closed, "POST", "/api/v1/exports", true),
            (Door::Closed, "GET", "/api/v1/exports/start", true),
            (Door::Closed, "POST", "/api/v1/exports/rows", true),
            (Door::Closed, "GET", "/u/token", true),
            (Door::Closed, "GET", "/api/v1/me", true),
            (Door::Closed, "GET", "/api/v1/company", true),
            (Door::Closed, "POST", "/api/v1/me", false),
            (Door::Closed, "GET", "/api/v1/me/bookings", false),
            (Door::Closed, "POST", "/api/v1/company/change", false),
            (Door::Closed, "GET", "/api/v1/company/go-live", false),
        ]);
    }

    #[test]
    fn an_odd_path_passes_only_through_an_open_door() {
        let mut cases = Vec::new();
        for path in [
            "/api/v1/me%2Fupdate",
            "/api/v1//me",
            "/api/v1/./me",
            "/api/v1/me/../company",
            "/api/upkeep/%2e%2e/x",
            "/hooks/../api",
        ] {
            cases.push((Door::Closed, "GET", path, false));
            cases.push((Door::ReadOnly, "GET", path, false));
            cases.push((Door::Open, "GET", path, true));
        }
        check(&cases);
    }

    #[test]
    fn the_apps_paths_are_the_ones_the_door_knows() {
        let cases = [
            ("/api/v1/auth/email/start", command::<StartEmailSignIn>()),
            ("/api/v1/auth/sign-out", command::<SignOut>()),
            (ME, query::<GetMe>()),
            ("/api/v1/me/update", command::<UpdateMe>()),
            (COMPANY, query::<GetCompany>()),
            ("/api/v1/company/change", command::<ChangeCompany>()),
            (EXPORTS, query::<ListExports>()),
            ("/api/v1/exports/start", command::<StartExport>()),
            ("/api/v1/exports/rows", query::<ReadExport>()),
            ("/api/v1/exports/tables", query::<ReadAllTables>()),
            ("/api/v1/sites/session/start", command::<StartSiteSignIn>()),
            ("/api/v1/sites/openid/allow", command::<AllowOpenId>()),
            ("/oidc/token", server::TOKEN),
            ("/oidc/revoke", server::REVOKE),
            ("/oidc/userinfo", server::USER_INFO),
            (EVALUATE, query::<EvaluateFlags>()),
            ("/api/v1/public/snapshot", query::<GetSnapshot>()),
            (STOP_EMAILS, command::<StopMarketing>()),
            (PAUSE_EMAILS, command::<PauseWeMissYou>()),
            (INSTANCE, query::<GetInstance>()),
            (MEDIA_LIST, query::<ListMedia>()),
            (MEDIA_FILE, media::ADDRESS),
        ];
        for (wanted, path) in cases {
            assert_eq!(wanted, path);
        }
        assert_eq!(STOP_AT_ONCE, APP_STOP);
        assert_eq!(HOOKS, news::FOLDER);
        assert_eq!(COUNTS, APP_COUNTS);
    }

    #[test]
    fn the_clients_paths_are_the_ones_of_the_app() {
        let expected = [
            command::<BookSession>(),
            command::<CancelBooking>(),
            command::<ChangeClass>(),
            command::<CheckMyselfIn>(),
            command::<LeaveCourse>(),
            command::<BookAppointment>(),
            command::<MoveAppointment>(),
            command::<RequestAppointment>(),
            command::<WithdrawRequest>(),
            command::<AnswerRequest>(),
            command::<AcceptOffer>(),
            command::<EndStandingTime>(),
            command::<SignUpForWebinar>(),
            command::<LeaveWebinar>(),
            command::<EnterLive>(),
            command::<SayHostIsHere>(),
            command::<ReportLiveTrouble>(),
            command::<ClaimLiveGift>(),
        ];
        assert_eq!(CLIENT_PATHS, expected);
    }
    #[test]
    fn the_stop_page_paths_work_through_both_doors() {
        for page in [STOP_PAGE, PAUSE_PAGE] {
            let path = format!("{page}made-up-token");
            check(&[
                (Door::ReadOnly, "GET", &path, true),
                (Door::Closed, "GET", &path, true),
            ]);
        }
        let cases = [
            (Door::ReadOnly, "POST", STOP_EMAILS, true),
            (Door::Closed, "POST", STOP_EMAILS, true),
            (Door::ReadOnly, "POST", PAUSE_EMAILS, true),
            (Door::Closed, "POST", PAUSE_EMAILS, true),
            (Door::ReadOnly, "GET", INSTANCE, true),
            (Door::Closed, "GET", INSTANCE, true),
            (Door::ReadOnly, "GET", ME, true),
            (Door::Closed, "GET", ME, true),
        ];
        check(&cases);
    }

    #[test]
    fn both_doors_let_the_move_ticket_actions_and_the_closed_one_its_state() {
        check(&[
            (Door::ReadOnly, "POST", MOVE_TICKET, true),
            (Door::ReadOnly, "POST", MOVE_END, true),
            (Door::ReadOnly, "GET", MOVES, true),
            (Door::ReadOnly, "POST", MOVES, false),
            (Door::Closed, "POST", MOVE_TICKET, true),
            (Door::Closed, "POST", MOVE_END, true),
            (Door::Closed, "GET", MOVES, true),
            (Door::Closed, "POST", MOVES, false),
            (Door::Closed, "DELETE", MOVE_TICKET, false),
        ]);
    }

    #[test]
    fn the_move_paths_are_the_ones_of_the_app() {
        use openmind_contract::moving::{EndMove, GetMove, MakeMoveTicket};
        assert_eq!(MOVE_TICKET, command::<MakeMoveTicket>());
        assert_eq!(MOVES, query::<GetMove>());
        assert_eq!(MOVE_END, command::<EndMove>());
    }

    #[test]
    fn the_closed_door_lets_exports_read_their_pictures_and_videos() {
        check(&[
            (Door::Closed, "GET", MEDIA_LIST, true),
            (Door::Closed, "GET", MEDIA_FILE, true),
            (Door::Closed, "POST", MEDIA_FILE, false),
            (Door::ReadOnly, "GET", MEDIA_LIST, true),
            (Door::ReadOnly, "GET", MEDIA_FILE, true),
        ]);
    }
}

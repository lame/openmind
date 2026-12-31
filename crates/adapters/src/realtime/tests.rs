use futures_executor::block_on;
use openmind_core::online::LiveRole;
use openmind_testkit::ambient::SetClock;
use openmind_testkit::http::{Reply, Reports, SameByte, ScriptedHttp, answer};

use super::*;

const KIT: &str = "https://api.cloudflare.com/client/v4/accounts/acc/realtime/kit";
const ROOM: RoomAt<'_> = RoomAt {
    place: "app1",
    room: "room1",
};

fn with(replies: impl IntoIterator<Item = Reply>) -> (Rc<dyn RoomHost>, Rc<ScriptedHttp>) {
    let clock = Rc::new(SetClock::at(at("15:00")));
    let http = Rc::new(ScriptedHttp::new(Rc::clone(&clock), replies));
    let hosts = RealtimeHosts::new(Outside {
        http: Rc::<ScriptedHttp>::clone(&http),
        clock: Rc::<SetClock>::clone(&clock),
        pause: Rc::<SetClock>::clone(&clock),
        entropy: Rc::new(SameByte(0)),
        watch: Rc::new(Reports::default()),
    });
    let access = CloudAccess {
        account: "acc".to_owned(),
        token: Secret::new("t0ken".to_owned()),
    };
    (hosts.open(access), http)
}

fn at(time: &str) -> Timestamp {
    format!("2027-01-28T{time}:00Z").parse().unwrap()
}

/// What was asked, as `GET /apps`, and what came with it.
fn asked(http: &ScriptedHttp) -> Vec<(String, Value)> {
    let sent = http.sent().into_iter();
    sent.map(|(request, _)| {
        let path = request.url.as_str().strip_prefix(KIT).unwrap().to_owned();
        let body = request.body.map(|body| body.bytes).unwrap_or_default();
        let body = serde_json::from_slice(&body).unwrap_or_default();
        (format!("{:?} {path}", request.method), body)
    })
    .collect()
}

fn paths(http: &ScriptedHttp) -> Vec<String> {
    asked(http).into_iter().map(|(path, _)| path).collect()
}

fn ok(data: &str) -> Reply {
    answer(200, &format!(r#"{{ "success": true, "data": {data} }}"#))
}

fn all_roles() -> String {
    let roles =
        roles::ROLES.map(|role| format!(r#"{{ "id": "r", "name": "{}" }}"#, roles::name(role)));
    format!("[{}]", roles.join(","))
}

#[test]
fn a_company_gets_one_place_with_three_roles() {
    let (host, http) = with([
        ok(r#"[{ "id": "other", "name": "Openmind com_2" }]"#),
        ok(r#"{ "app": { "id": "app1", "name": "Openmind com_1" } }"#),
        ok("[]"),
        ok(r#"{ "id": "r1" }"#),
        ok(r#"{ "id": "r2" }"#),
        ok(r#"{ "id": "r3" }"#),
    ]);
    assert_eq!(
        block_on(host.prepare("com_1")),
        Written::Done("app1".to_owned())
    );
    let asked = asked(&http);
    assert_eq!(asked[1].1, json!({ "name": "Openmind com_1" }));
    let may = |index: usize, what: &str| asked[index].1["permissions"][what].clone();
    let speaks = |index| may(index, "media")["audio"]["can_produce"].clone();
    // The host, the helper and the guest.
    assert_eq!(
        [speaks(3), speaks(4), speaks(5)],
        ["ALLOWED", "NOT_ALLOWED", "CAN_REQUEST"]
    );
    for what in [
        "kick_participant",
        "show_participant_list",
        "can_accept_production_requests",
    ] {
        assert_eq!(
            [may(3, what), may(4, what), may(5, what)],
            [true, true, false],
            "{what}"
        );
    }
    let is_written_down = |index| may(index, "transcription_enabled");
    assert_eq!(
        [is_written_down(3), is_written_down(4), is_written_down(5)],
        [true, false, false]
    );
    assert_eq!(may(3, "can_record"), false);
}

#[test]
fn what_is_there_is_not_made_again() {
    let (host, http) = with([
        ok(r#"[{ "id": "app1", "name": "Openmind com_1" }]"#),
        ok(&all_roles()),
    ]);
    assert_eq!(
        block_on(host.prepare("com_1")),
        Written::Done("app1".to_owned())
    );
    assert_eq!(
        paths(&http),
        ["Get /apps", "Get /app1/presets?per_page=100"]
    );
}

#[test]
fn a_room_listens_for_its_own_language() {
    let room = NewRoom {
        title: "Sleep".to_owned(),
        language: "es-US".parse().unwrap(),
        words: vec!["Harbour Yoga".to_owned()],
    };
    let (host, http) = with([
        ok(r#"{ "id": "room1" }"#),
        answer(500, "{}"),
        answer(500, "{}"),
        answer(500, "{}"),
    ]);
    // It is a room also when the captions could not be set.
    assert_eq!(
        block_on(host.make_room("app1", &room)),
        Written::Done("room1".to_owned())
    );
    let asked = asked(&http);
    assert_eq!(
        asked[0],
        (
            "Post /app1/meetings".to_owned(),
            json!({ "title": "Sleep" })
        )
    );
    assert_eq!(asked[1].0, "Patch /app1/meetings/room1");
    let heard = &asked[1].1["ai_config"]["transcription"];
    assert_eq!(heard["language"], "es-419");
    assert_eq!(heard["keywords"], json!(["Harbour Yoga"]));
}

#[test]
fn someone_gets_a_pass_of_their_own() {
    let who = Entrant {
        id: "lvg_1".to_owned(),
        name: "Eve".to_owned(),
        role: LiveRole::Guest,
        until: at("20:30"),
    };
    let (host, http) = with([ok(r#"{ "id": "p1", "token": "pass" }"#)]);
    let Written::Done(pass) = block_on(host.admit(ROOM, &who)) else {
        panic!("no pass");
    };
    assert_eq!(pass.reveal(), "pass");
    let (path, body) = asked(&http).remove(0);
    assert_eq!(path, "Post /app1/meetings/room1/participants");
    assert_eq!(
        body,
        json!({
            "name": "Eve",
            "preset_name": "openmind_guest_1",
            "custom_participant_id": "lvg_1",
            "token": { "expires_on": "2027-01-28T20:30:00Z" },
        })
    );
}

#[test]
fn a_room_is_locked_before_everyone_is_sent_home() {
    // Nobody is in it.
    let (host, http) = with([ok("{}"), answer(404, "{}")]);
    assert_eq!(block_on(host.close(ROOM)), Written::Done(()));
    assert_eq!(
        paths(&http),
        [
            "Patch /app1/meetings/room1",
            "Post /app1/meetings/room1/active-session/kick-all"
        ]
    );
    assert_eq!(asked(&http)[0].1, json!({ "status": "INACTIVE" }));
}

#[test]
fn who_came_is_read_to_the_end() {
    let (host, http) = with([
        answer(
            200,
            r#"{ "data": { "sessions": [
                 { "id": "s1", "associated_id": "room1", "ended_at": "2027-01-28T20:00:00Z" },
                 { "id": "s2", "associated_id": "other", "ended_at": null } ] },
               "paging": { "total_count": 2 } }"#,
        ),
        answer(
            200,
            r#"{ "data": { "participants": [ {
                   "custom_participant_id": "lvg_1",
                   "joined_at": "2027-01-28T19:00:00Z", "left_at": "2027-01-28T19:50:00Z",
                   "peer_events": [
                     { "event_name": "PEER_LEAVING", "peer_id": "a", "created_at": "2027-01-28T19:10:00Z" },
                     { "event_name": "PEER_JOINING", "peer_id": "a", "created_at": "2027-01-28T19:00:00Z" },
                     { "event_name": "PEER_JOINING", "peer_id": "b", "created_at": "2027-01-28T19:30:00Z" }
                   ] } ] },
               "paging": { "total_count": 2 } }"#,
        ),
        answer(
            200,
            r#"{ "data": { "participants": [ {
                   "custom_participant_id": "lvg_2", "joined_at": "2027-01-28T19:20:00Z" } ] },
               "paging": { "total_count": 2 } }"#,
        ),
    ]);
    let stays = block_on(host.stays(ROOM)).unwrap();
    let stay = |from: &str, until: &str| Stay {
        from: at(from),
        until: Some(at(until)),
    };
    assert_eq!(
        stays["lvg_1"],
        [stay("19:00", "19:10"), stay("19:30", "20:00")]
    );
    assert_eq!(stays["lvg_2"], [stay("19:20", "20:00")]);
    assert_eq!(
        paths(&http)[1],
        "Get /app1/sessions/s1/participants?include_peer_events=true&page_no=1&per_page=100"
    );
}

#[test]
fn a_list_that_stops_early_is_not_taken_for_a_short_one() {
    let (host, _) = with([answer(
        200,
        r#"{ "data": { "sessions": [] }, "paging": { "total_count": 1 } }"#,
    )]);
    let fault = block_on(host.stays(ROOM)).unwrap_err();
    assert_eq!(fault.kind, FaultKind::ChangedFormat);
}

#[test]
fn guests_are_forgotten_some_at_a_time() {
    let (host, http) = with([
        ok(r#"[{ "id": "p1" }, { "id": "p2" }]"#),
        ok("{}"),
        answer(404, "{}"),
        ok("[]"),
    ]);
    assert_eq!(block_on(host.forget(ROOM)), Written::Done(false));
    assert_eq!(block_on(host.forget(ROOM)), Written::Done(true));
    assert_eq!(
        paths(&http)[1],
        "Delete /app1/meetings/room1/participants/p1"
    );
    let (host, _) = with([answer(404, "{}")]);
    assert_eq!(block_on(host.forget(ROOM)), Written::Done(true));
}

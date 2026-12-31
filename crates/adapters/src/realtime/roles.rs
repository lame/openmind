//! What each role may do in a room, as Cloudflare `RealtimeKit` writes it.

use openmind_core::online::LiveRole;
use openmind_ports::rooms::ROLES_VERSION;
use serde_json::{Value, json};

pub const ROLES: [LiveRole; 3] = [LiveRole::Host, LiveRole::Helper, LiveRole::Guest];

/// What the role is called there.
pub fn name(role: LiveRole) -> String {
    let word = match role {
        LiveRole::Host => "host",
        LiveRole::Helper => "helper",
        LiveRole::Guest => "guest",
    };
    format!("openmind_{word}_{ROLES_VERSION}")
}

fn media(may: &str) -> Value {
    json!({
        "video": { "can_produce": may },
        "audio": { "can_produce": may },
        "screenshare": { "can_produce": may },
    })
}

fn chat(writes_to_one: bool) -> Value {
    json!({
        "public": { "can_send": true, "text": true, "files": false },
        "private": {
            "can_send": writes_to_one, "can_receive": writes_to_one, "text": writes_to_one,
            "files": false,
        },
    })
}

/// How each role differs from the others.
fn permissions(role: LiveRole) -> Value {
    let is_host = role == LiveRole::Host;
    let looks_after = role != LiveRole::Guest;
    json!({
        "accept_waiting_requests": is_host,
        "can_accept_production_requests": looks_after,
        "can_change_participant_permissions": is_host,
        "can_edit_display_name": false,
        "can_edit_meeting_title": false,
        "can_livestream": false,
        // Guests are seen and heard, and nobody asked them.
        "can_record": false,
        "can_spotlight": is_host,
        "chat": chat(looks_after),
        "connected_meetings": {
            "can_alter_connected_meetings": false,
            "can_switch_connected_meetings": false,
            "can_switch_to_parent_meeting": false,
        },
        "disable_participant_audio": looks_after,
        "disable_participant_screensharing": looks_after,
        "disable_participant_video": looks_after,
        "hidden_participant": false,
        "is_recorder": false,
        "kick_participant": looks_after,
        "media": media(match role {
            LiveRole::Host => "ALLOWED",
            LiveRole::Helper => "NOT_ALLOWED",
            // Their page asks, and that of the host says yes by itself.
            LiveRole::Guest => "CAN_REQUEST",
        }),
        "pin_participant": is_host,
        "plugins": { "can_close": false, "can_edit_config": false, "can_start": false, "config": {} },
        "polls": { "can_create": looks_after, "can_view": true, "can_vote": true },
        "recorder_type": "NONE",
        "show_participant_list": looks_after,
        // Only what the host says is written down.
        "transcription_enabled": is_host,
        "waiting_room_type": "SKIP",
    })
}

/// The page has a look of its own. Cloudflare asks for one with every role.
fn look() -> Value {
    json!({
        "config_diff": {},
        "design_tokens": {
            "border_radius": "rounded",
            "border_width": "thin",
            "spacing_base": 4,
            "theme": "light",
            "colors": {
                "brand": {
                    "300": "#7a8fd6", "400": "#5f78cc", "500": "#4561c0", "600": "#364fa3",
                    "700": "#2a3f86",
                },
                "background": {
                    "600": "#c9ccd6", "700": "#d9dce4", "800": "#e8eaf0", "900": "#f3f4f8",
                    "1000": "#ffffff",
                },
                "text": "#1c1e26",
                "text_on_brand": "#ffffff",
                "danger": "#b3261e",
                "success": "#2f7a3d",
                "warning": "#8a6100",
                "video_bg": "#e8eaf0",
            },
        },
    })
}

pub fn role(role: LiveRole) -> Value {
    let is_host = role == LiveRole::Host;
    json!({
        "name": name(role),
        "config": {
            "view_type": "WEBINAR",
            "max_screenshare_count": 1,
            "max_video_streams": { "desktop": 9, "mobile": 9 },
            "media": {
                "audio": { "enable_high_bitrate": is_host, "enable_stereo": false },
                "video": {
                    "quality": if is_host { "fhd" } else { "hd" },
                    "frame_rate": if is_host { 30 } else { 24 },
                    "simulcast": true,
                },
                "screenshare": { "quality": "hd", "frame_rate": 5 },
            },
        },
        "ui": look(),
        "permissions": permissions(role),
    })
}

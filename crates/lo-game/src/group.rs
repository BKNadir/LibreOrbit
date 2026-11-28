//! Group (`group.py`) in single player: there is nobody to invite, no invitation and no group, so the requests answer
//! the fork's errors (or nothing). The group itself belongs to the friend server and comes later.

use crate::bundles::Msg;
use lo_save::Profile;
use serde_json::{Value, json};

/// `InvitationErrorCommand.error`.
const CANDIDATE_NONEXISTENT: i64 = 2;
const NO_INVITATION: i64 = 4;
/// `GroupErrorCommand.type`.
const NO_GROUP: i64 = 1;

#[derive(Default)]
pub struct Group;

impl Group {
    pub fn new() -> Group {
        Group
    }

    fn error(a: i64, b: i64, code: i64) -> Msg {
        (
            "InvitationErrorCommand".to_string(),
            json!({"inviterId": a, "candidateId": b, "error": code}),
        )
    }

    fn group_error(code: i64) -> Msg {
        ("GroupErrorCommand".to_string(), json!({"type": code}))
    }

    /// `handle`: the single-player answers of `group.handle`.
    pub fn handle(&self, name: &str, f: &Value, p: &mut Profile) -> Option<Vec<Msg>> {
        let uid = p.user_id().unwrap_or(0);
        match name {
            "InvitationCreationRequest" => {
                let name = f.get("name").and_then(Value::as_str).unwrap_or("");
                let own = p.d["pilot"]
                    .get("userName")
                    .and_then(Value::as_str)
                    .unwrap_or("");
                let bid = if name.eq_ignore_ascii_case(own) {
                    uid
                } else {
                    0
                };
                Some(vec![Self::error(uid, bid, CANDIDATE_NONEXISTENT)])
            }
            "GroupInvitationRequest" => {
                let b = f.get("candidateId").and_then(Value::as_i64).unwrap_or(0);
                let bid = if b == uid { uid } else { 0 };
                Some(vec![Self::error(uid, bid, CANDIDATE_NONEXISTENT)])
            }
            "InvitationAcceptRequest" | "InvitationRejectRequest" => {
                let a = f.get("inviterId").and_then(Value::as_i64).unwrap_or(0);
                Some(vec![Self::error(a, uid, NO_INVITATION)])
            }
            "InvitationCancelRequest" => {
                let b = f.get("candidateId").and_then(Value::as_i64).unwrap_or(0);
                Some(vec![Self::error(uid, b, NO_INVITATION)])
            }
            "LeaveGroupRequest" | "PingPositionRequest" | "PingMemberRequest" | "FollowRequest" => {
                Some(vec![Self::group_error(NO_GROUP)])
            }
            // no group and not its leader: the fork answers nothing
            "KickMemberRequest" | "ChangeLeaderRequest" | "InvitationModeRequest" => {
                Some(Vec::new())
            }
            _ => None,
        }
    }
}

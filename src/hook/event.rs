//! Mapeia o evento recebido do Claude Code para o estado da sessão.

use crate::core::session::State;
use serde_json::Value;

/// Decide o novo estado a partir do evento. `None` = não mexe.
pub fn state_for(v: &Value) -> Option<State> {
    let event = v.get("hook_event_name")?.as_str()?;
    let field = |k: &str| v.get(k).and_then(Value::as_str).unwrap_or("");
    match event {
        "SessionStart" => Some(State::Idle),
        "UserPromptSubmit" => Some(State::Working),
        "PreToolUse" if field("tool_name") == "AskUserQuestion" => Some(State::Waiting),
        "PostToolUse" | "PostToolUseFailure" => Some(State::Working),
        "Notification" => match field("notification_type") {
            "permission_prompt" | "elicitation_dialog" => Some(State::Waiting),
            _ => None,
        },
        "Stop" => Some(State::Done),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn st(v: Value) -> Option<State> {
        state_for(&v)
    }

    #[test]
    fn mapping() {
        assert_eq!(st(json!({"hook_event_name":"SessionStart"})), Some(State::Idle));
        assert_eq!(st(json!({"hook_event_name":"UserPromptSubmit"})), Some(State::Working));
        assert_eq!(st(json!({"hook_event_name":"PreToolUse","tool_name":"Bash"})), None);
        assert_eq!(
            st(json!({"hook_event_name":"PreToolUse","tool_name":"AskUserQuestion"})),
            Some(State::Waiting)
        );
        assert_eq!(st(json!({"hook_event_name":"PostToolUse"})), Some(State::Working));
        assert_eq!(
            st(json!({"hook_event_name":"Notification","notification_type":"permission_prompt"})),
            Some(State::Waiting)
        );
        assert_eq!(
            st(json!({"hook_event_name":"Notification","notification_type":"idle_prompt"})),
            None
        );
        assert_eq!(st(json!({"hook_event_name":"Stop"})), Some(State::Done));
        assert_eq!(st(json!({"hook_event_name":"Qualquer"})), None);
    }
}

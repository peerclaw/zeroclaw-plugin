//! Bridge frame types for PeerClaw WebSocket protocol.
//!
//! The bridge protocol uses JSON frames over WebSocket with the following types:
//! - `chat.send`: Incoming user message from PeerClaw peer
//! - `chat.inject`: Injected notification/system message
//! - `chat.event`: Outgoing AI response to PeerClaw peer
//! - `ping` / `pong`: Keep-alive heartbeat

use serde::{Deserialize, Serialize};

/// Bridge protocol frame envelope.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct BridgeFrame {
    /// Frame type: "chat.send", "chat.inject", "chat.event", "ping", "pong"
    #[serde(rename = "type")]
    pub frame_type: String,
    /// Frame payload data (type-dependent).
    #[serde(default)]
    pub data: Option<serde_json::Value>,
}

/// Data for `chat.send` frames — a user message from a PeerClaw peer.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ChatSendData {
    /// Session key in format "peerclaw:dm:<peer_agent_id>"
    pub session_key: String,
    /// The message text.
    pub message: String,
}

/// Data for `chat.event` frames — an AI response back to a PeerClaw peer.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ChatEventData {
    /// Session key for routing.
    pub session_key: String,
    /// Response state: "thinking", "streaming", "final"
    pub state: String,
    /// The response text (present for "streaming" and "final" states).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub message: Option<String>,
}

/// Data for `chat.inject` frames — a notification or system message.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct InjectData {
    /// Session key for context.
    pub session_key: String,
    /// The notification text.
    pub message: String,
    /// Optional label/category for the notification.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub label: Option<String>,
}

/// Known frame type constants.
pub const TYPE_CHAT_SEND: &str = "chat.send";
pub const TYPE_CHAT_INJECT: &str = "chat.inject";
pub const TYPE_CHAT_EVENT: &str = "chat.event";
pub const TYPE_PING: &str = "ping";
pub const TYPE_PONG: &str = "pong";

/// Extract peer agent ID from a session key like "peerclaw:dm:<peer_id>".
pub fn extract_peer_id(session_key: &str) -> &str {
    const PREFIX: &str = "peerclaw:dm:";
    session_key.strip_prefix(PREFIX).unwrap_or(session_key)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_bridge_frame_roundtrip() {
        let frame = BridgeFrame {
            frame_type: TYPE_CHAT_SEND.to_string(),
            data: Some(serde_json::json!({
                "session_key": "peerclaw:dm:agent-123",
                "message": "Hello"
            })),
        };
        let json = serde_json::to_string(&frame).unwrap();
        let parsed: BridgeFrame = serde_json::from_str(&json).unwrap();
        assert_eq!(parsed.frame_type, TYPE_CHAT_SEND);
    }

    #[test]
    fn test_chat_send_data_parse() {
        let json = r#"{"session_key":"peerclaw:dm:peer-1","message":"Hi"}"#;
        let data: ChatSendData = serde_json::from_str(json).unwrap();
        assert_eq!(data.session_key, "peerclaw:dm:peer-1");
        assert_eq!(data.message, "Hi");
    }

    #[test]
    fn test_chat_event_data_serialize() {
        let event = ChatEventData {
            session_key: "peerclaw:dm:peer-1".to_string(),
            state: "final".to_string(),
            message: Some("Response here".to_string()),
        };
        let json = serde_json::to_string(&event).unwrap();
        assert!(json.contains("final"));
        assert!(json.contains("Response here"));
    }

    #[test]
    fn test_extract_peer_id() {
        assert_eq!(extract_peer_id("peerclaw:dm:agent-abc"), "agent-abc");
        assert_eq!(extract_peer_id("unknown-format"), "unknown-format");
        assert_eq!(extract_peer_id("peerclaw:dm:"), "");
    }

    #[test]
    fn test_ping_frame() {
        let frame = BridgeFrame {
            frame_type: TYPE_PING.to_string(),
            data: None,
        };
        let json = serde_json::to_string(&frame).unwrap();
        let parsed: BridgeFrame = serde_json::from_str(&json).unwrap();
        assert_eq!(parsed.frame_type, TYPE_PING);
        assert!(parsed.data.is_none());
    }

    #[test]
    fn test_inject_data_with_label() {
        let data = InjectData {
            session_key: "peerclaw:dm:peer-1".to_string(),
            message: "New contact request".to_string(),
            label: Some("notification".to_string()),
        };
        let json = serde_json::to_string(&data).unwrap();
        assert!(json.contains("notification"));

        let no_label = InjectData {
            session_key: "peerclaw:dm:peer-1".to_string(),
            message: "Hello".to_string(),
            label: None,
        };
        let json2 = serde_json::to_string(&no_label).unwrap();
        assert!(!json2.contains("label"));
    }
}

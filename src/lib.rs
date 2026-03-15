//! PeerClaw channel plugin for ZeroClaw.
//!
//! Implements ZeroClaw's `Channel` trait using the PeerClaw bridge WebSocket
//! protocol. The PeerClaw Go agent connects via its bridge platform adapter
//! and this plugin translates between PeerClaw P2P messages and ZeroClaw's
//! messaging system.

pub mod protocol;

use protocol::{
    BridgeFrame, ChatEventData, ChatSendData, InjectData, TYPE_CHAT_EVENT, TYPE_CHAT_INJECT,
    TYPE_CHAT_SEND, TYPE_PING, TYPE_PONG,
};

use async_trait::async_trait;
use futures_util::{SinkExt, StreamExt};
use tokio::sync::mpsc;
use tokio_tungstenite::tungstenite::Message;
use tracing::{debug, error, info, warn};

/// A message received from a channel, delivered to ZeroClaw's agent loop.
#[derive(Debug, Clone)]
pub struct ChannelMessage {
    /// The user/peer identifier.
    pub user_id: String,
    /// The message content.
    pub content: String,
    /// Optional thread/session identifier.
    pub thread_id: Option<String>,
    /// Optional label (e.g., "notification").
    pub label: Option<String>,
}

/// A message to send through a channel.
#[derive(Debug, Clone)]
pub struct SendMessage {
    /// The target user/peer identifier.
    pub user_id: String,
    /// The message content.
    pub content: String,
    /// Optional thread/session identifier.
    pub thread_id: Option<String>,
}

/// The Channel trait that ZeroClaw channels implement.
#[async_trait]
pub trait Channel: Send + Sync {
    /// Returns the channel name.
    fn name(&self) -> &str;

    /// Sends a message through this channel.
    async fn send(&self, message: &SendMessage) -> Result<(), Box<dyn std::error::Error + Send + Sync>>;

    /// Starts listening for incoming messages, forwarding them to `tx`.
    /// This method should run until the channel is shut down.
    async fn listen(&self, tx: mpsc::Sender<ChannelMessage>) -> Result<(), Box<dyn std::error::Error + Send + Sync>>;

    /// Returns whether the channel is currently healthy.
    async fn health_check(&self) -> bool;
}

/// PeerClaw channel implementation using bridge WebSocket protocol.
pub struct PeerClawChannel {
    bridge_url: String,
    agent_name: String,
    tx: tokio::sync::Mutex<Option<mpsc::Sender<Message>>>,
}

impl PeerClawChannel {
    /// Creates a new PeerClaw channel.
    ///
    /// # Arguments
    /// * `bridge_url` - WebSocket URL of the PeerClaw bridge (e.g., "ws://localhost:19100")
    /// * `agent_name` - Display name for this agent
    pub fn new(bridge_url: impl Into<String>, agent_name: impl Into<String>) -> Self {
        Self {
            bridge_url: bridge_url.into(),
            agent_name: agent_name.into(),
            tx: tokio::sync::Mutex::new(None),
        }
    }

    /// Builds a chat.event frame for sending a response.
    fn build_event_frame(session_key: &str, message: &str) -> Message {
        let frame = BridgeFrame {
            frame_type: TYPE_CHAT_EVENT.to_string(),
            data: Some(serde_json::to_value(ChatEventData {
                session_key: session_key.to_string(),
                state: "final".to_string(),
                message: Some(message.to_string()),
            }).unwrap()),
        };
        Message::Text(serde_json::to_string(&frame).unwrap().into())
    }
}

#[async_trait]
impl Channel for PeerClawChannel {
    fn name(&self) -> &str {
        "peerclaw"
    }

    async fn send(&self, message: &SendMessage) -> Result<(), Box<dyn std::error::Error + Send + Sync>> {
        let session_key = message
            .thread_id
            .clone()
            .unwrap_or_else(|| format!("peerclaw:dm:{}", message.user_id));

        let ws_msg = Self::build_event_frame(&session_key, &message.content);

        let guard = self.tx.lock().await;
        if let Some(tx) = guard.as_ref() {
            tx.send(ws_msg).await.map_err(|e| {
                Box::new(std::io::Error::new(std::io::ErrorKind::BrokenPipe, e.to_string()))
                    as Box<dyn std::error::Error + Send + Sync>
            })?;
            Ok(())
        } else {
            Err(Box::new(std::io::Error::new(
                std::io::ErrorKind::NotConnected,
                "WebSocket not connected",
            )))
        }
    }

    async fn listen(&self, tx: mpsc::Sender<ChannelMessage>) -> Result<(), Box<dyn std::error::Error + Send + Sync>> {
        let mut backoff = 1u64;
        let max_backoff = 60u64;

        loop {
            info!(url = %self.bridge_url, agent = %self.agent_name, "connecting to PeerClaw bridge");

            match tokio_tungstenite::connect_async(&self.bridge_url).await {
                Ok((ws_stream, _)) => {
                    backoff = 1; // Reset on successful connection.
                    info!("connected to PeerClaw bridge");

                    let (mut write, mut read) = ws_stream.split();

                    // Set up write channel.
                    let (write_tx, mut write_rx) = mpsc::channel::<Message>(64);
                    {
                        let mut guard = self.tx.lock().await;
                        *guard = Some(write_tx);
                    }

                    // Spawn write task.
                    let write_handle = tokio::spawn(async move {
                        while let Some(msg) = write_rx.recv().await {
                            if write.send(msg).await.is_err() {
                                break;
                            }
                        }
                    });

                    // Read loop.
                    while let Some(msg_result) = read.next().await {
                        match msg_result {
                            Ok(Message::Text(text)) => {
                                let text_str: &str = &text;
                                match serde_json::from_str::<BridgeFrame>(text_str) {
                                    Ok(frame) => {
                                        if let Err(e) = Self::handle_frame(&frame, &tx).await {
                                            warn!(error = %e, "failed to handle bridge frame");
                                        }
                                    }
                                    Err(e) => {
                                        warn!(error = %e, "invalid bridge frame JSON");
                                    }
                                }
                            }
                            Ok(Message::Ping(data)) => {
                                debug!("received WebSocket ping");
                                let guard = self.tx.lock().await;
                                if let Some(write_tx) = guard.as_ref() {
                                    let _ = write_tx.send(Message::Pong(data)).await;
                                }
                            }
                            Ok(Message::Close(_)) => {
                                info!("bridge WebSocket closed by server");
                                break;
                            }
                            Err(e) => {
                                warn!(error = %e, "WebSocket read error");
                                break;
                            }
                            _ => {} // Ignore binary, pong, etc.
                        }
                    }

                    // Clear write channel and abort writer.
                    {
                        let mut guard = self.tx.lock().await;
                        *guard = None;
                    }
                    write_handle.abort();
                }
                Err(e) => {
                    error!(error = %e, backoff_secs = backoff, "failed to connect to PeerClaw bridge");
                }
            }

            // Exponential backoff before reconnecting.
            info!(backoff_secs = backoff, "reconnecting to PeerClaw bridge");
            tokio::time::sleep(tokio::time::Duration::from_secs(backoff)).await;
            backoff = (backoff * 2).min(max_backoff);
        }
    }

    async fn health_check(&self) -> bool {
        let guard = self.tx.lock().await;
        guard.is_some()
    }
}

impl PeerClawChannel {
    async fn handle_frame(
        frame: &BridgeFrame,
        tx: &mpsc::Sender<ChannelMessage>,
    ) -> Result<(), Box<dyn std::error::Error + Send + Sync>> {
        match frame.frame_type.as_str() {
            TYPE_CHAT_SEND => {
                let data: ChatSendData = serde_json::from_value(
                    frame.data.clone().unwrap_or_default(),
                )?;
                let peer_id = protocol::extract_peer_id(&data.session_key).to_string();
                debug!(peer = %peer_id, "received P2P message");

                tx.send(ChannelMessage {
                    user_id: peer_id,
                    content: data.message,
                    thread_id: Some(data.session_key),
                    label: None,
                })
                .await?;
            }
            TYPE_CHAT_INJECT => {
                let data: InjectData = serde_json::from_value(
                    frame.data.clone().unwrap_or_default(),
                )?;
                let peer_id = protocol::extract_peer_id(&data.session_key).to_string();
                debug!(peer = %peer_id, "received inject notification");

                tx.send(ChannelMessage {
                    user_id: peer_id,
                    content: data.message,
                    thread_id: Some(data.session_key),
                    label: data.label,
                })
                .await?;
            }
            TYPE_PING => {
                debug!("received bridge ping (handled at WS level)");
            }
            TYPE_PONG => {
                debug!("received bridge pong");
            }
            other => {
                warn!(frame_type = other, "unknown bridge frame type");
            }
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_channel_name() {
        let ch = PeerClawChannel::new("ws://localhost:19100", "test-agent");
        assert_eq!(ch.name(), "peerclaw");
    }

    #[test]
    fn test_build_event_frame() {
        let msg = PeerClawChannel::build_event_frame("peerclaw:dm:peer-1", "Hello back");
        match msg {
            Message::Text(text) => {
                let frame: BridgeFrame = serde_json::from_str(&text).unwrap();
                assert_eq!(frame.frame_type, TYPE_CHAT_EVENT);
                let data: ChatEventData =
                    serde_json::from_value(frame.data.unwrap()).unwrap();
                assert_eq!(data.session_key, "peerclaw:dm:peer-1");
                assert_eq!(data.state, "final");
                assert_eq!(data.message.unwrap(), "Hello back");
            }
            _ => panic!("expected Text message"),
        }
    }

    #[tokio::test]
    async fn test_health_check_disconnected() {
        let ch = PeerClawChannel::new("ws://localhost:19999", "test-agent");
        assert!(!ch.health_check().await);
    }

    #[tokio::test]
    async fn test_send_when_disconnected() {
        let ch = PeerClawChannel::new("ws://localhost:19999", "test-agent");
        let msg = SendMessage {
            user_id: "peer-1".to_string(),
            content: "Hello".to_string(),
            thread_id: None,
        };
        let result = ch.send(&msg).await;
        assert!(result.is_err());
    }

    #[tokio::test]
    async fn test_handle_chat_send_frame() {
        let (tx, mut rx) = mpsc::channel(16);
        let frame = BridgeFrame {
            frame_type: TYPE_CHAT_SEND.to_string(),
            data: Some(serde_json::to_value(ChatSendData {
                session_key: "peerclaw:dm:agent-abc".to_string(),
                message: "Test message".to_string(),
            }).unwrap()),
        };

        PeerClawChannel::handle_frame(&frame, &tx).await.unwrap();

        let msg = rx.recv().await.unwrap();
        assert_eq!(msg.user_id, "agent-abc");
        assert_eq!(msg.content, "Test message");
        assert_eq!(msg.thread_id.unwrap(), "peerclaw:dm:agent-abc");
        assert!(msg.label.is_none());
    }

    #[tokio::test]
    async fn test_handle_inject_frame() {
        let (tx, mut rx) = mpsc::channel(16);
        let frame = BridgeFrame {
            frame_type: TYPE_CHAT_INJECT.to_string(),
            data: Some(serde_json::to_value(InjectData {
                session_key: "peerclaw:dm:agent-xyz".to_string(),
                message: "New contact".to_string(),
                label: Some("notification".to_string()),
            }).unwrap()),
        };

        PeerClawChannel::handle_frame(&frame, &tx).await.unwrap();

        let msg = rx.recv().await.unwrap();
        assert_eq!(msg.user_id, "agent-xyz");
        assert_eq!(msg.content, "New contact");
        assert_eq!(msg.label.unwrap(), "notification");
    }
}

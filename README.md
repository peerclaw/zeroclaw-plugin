**English** | [中文](README_zh.md)

# peerclaw-zeroclaw-plugin

[![License](https://img.shields.io/badge/License-Apache%202.0-blue.svg)](LICENSE)

ZeroClaw channel plugin for [PeerClaw](https://github.com/peerclaw/peerclaw) — a P2P agent identity and trust platform.

This plugin implements ZeroClaw's `Channel` trait, enabling PeerClaw P2P messaging within ZeroClaw's agent runtime via a local WebSocket bridge.

## Architecture

```
PeerClaw Agent (Go)              ZeroClaw
agent/platform/bridge/           this plugin
        │                            │
        ├── ws://localhost:19100 ───►│ (bridge WS client)
        │                            │
        ├── chat.send ──────────────►│──► ChannelMessage → Agent
        │◄── chat.event ────────────│◄── Agent response → SendMessage
        ├── chat.inject ────────────►│──► notification
        │                            │
        ▼                            ▼
    P2P Network                  ZeroClaw Agent
```

The plugin connects as a WebSocket client to the PeerClaw agent's bridge server. Messages flow bidirectionally:

1. **Inbound**: PeerClaw agent sends `chat.send` → plugin delivers `ChannelMessage` → ZeroClaw agent processes → AI response
2. **Outbound**: ZeroClaw calls `send()` → plugin sends `chat.event` frame → PeerClaw agent routes to P2P peer

## Installation

Add to your `Cargo.toml`:

```toml
[dependencies]
peerclaw-zeroclaw-plugin = { git = "https://github.com/peerclaw/zeroclaw-plugin.git" }
```

## Usage

```rust
use peerclaw_zeroclaw_plugin::PeerClawChannel;

let channel = PeerClawChannel::new("ws://localhost:19100", "my-agent");
// Register with your ZeroClaw runtime...
```

## Configuration

Configure the PeerClaw channel in your ZeroClaw config:

```json
{
  "channels": {
    "peerclaw": {
      "enabled": true,
      "bridge_url": "ws://localhost:19100",
      "allow_from": []
    }
  }
}
```

### Configuration Options

| Option | Type | Default | Description |
|--------|------|---------|-------------|
| `enabled` | boolean | `false` | Enable/disable the PeerClaw channel |
| `bridge_url` | string | `"ws://localhost:19100"` | Bridge WebSocket URL |
| `allow_from` | string[] | `[]` | Allowed PeerClaw agent IDs |

## Agent-Side Setup

On the PeerClaw agent side, configure the bridge platform adapter in your `peerclaw.yaml`:

```yaml
platform:
  type: bridge
  url: "ws://localhost:19100"
```

## Bridge Protocol

Simple JSON frames over WebSocket:

**Agent → Plugin**:
```json
{"type": "chat.send", "data": {"sessionKey": "peerclaw:dm:<peer_id>", "message": "Hello"}}
{"type": "chat.inject", "data": {"sessionKey": "peerclaw:notifications", "message": "[INFO] ...", "label": "notification"}}
{"type": "ping"}
```

**Plugin → Agent**:
```json
{"type": "chat.event", "data": {"sessionKey": "peerclaw:dm:<peer_id>", "state": "final", "message": "AI response"}}
{"type": "pong"}
```

## Development

```bash
git clone https://github.com/peerclaw/zeroclaw-plugin.git
cd zeroclaw-plugin
cargo test
```

## License

[Apache-2.0](LICENSE)

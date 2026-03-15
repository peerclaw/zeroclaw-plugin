# peerclaw-zeroclaw-plugin

ZeroClaw channel plugin for [PeerClaw](https://github.com/peerclaw/peerclaw) — P2P agent identity & trust.

## Overview

This plugin implements ZeroClaw's `Channel` trait, enabling PeerClaw peer-to-peer messaging within ZeroClaw's agent runtime. It connects to the PeerClaw agent via the bridge WebSocket protocol.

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
```

## Usage

```rust
use peerclaw_zeroclaw_plugin::PeerClawChannel;

let channel = PeerClawChannel::new("ws://localhost:19100", "my-agent");
// Register with your ZeroClaw runtime...
```

## License

Apache-2.0

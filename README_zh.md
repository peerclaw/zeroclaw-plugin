[English](README.md) | **中文**

# peerclaw-zeroclaw-plugin

[![License](https://img.shields.io/badge/License-Apache%202.0-blue.svg)](LICENSE)

[PeerClaw](https://github.com/peerclaw/peerclaw) 的 ZeroClaw 通道插件 — 一个 P2P AI Agent 身份与信任平台。

本插件实现了 ZeroClaw 的 `Channel` trait，通过本地 WebSocket 桥接在 ZeroClaw 的 Agent 运行时中启用 PeerClaw P2P 消息传递。

## 架构

```
PeerClaw Agent (Go)              ZeroClaw
agent/platform/bridge/           本插件
        │                            │
        ├── ws://localhost:19100 ───►│ (桥接 WS 客户端)
        │                            │
        ├── chat.send ──────────────►│──► ChannelMessage → Agent
        │◄── chat.event ────────────│◄── Agent 响应 → SendMessage
        ├── chat.inject ────────────►│──► 通知
        │                            │
        ▼                            ▼
    P2P 网络                     ZeroClaw Agent
```

插件作为 WebSocket 客户端连接到 PeerClaw Agent 的桥接服务器。消息双向流动：

1. **入站**：PeerClaw Agent 发送 `chat.send` → 插件传递 `ChannelMessage` → ZeroClaw Agent 处理 → AI 响应
2. **出站**：ZeroClaw 调用 `send()` → 插件发送 `chat.event` 帧 → PeerClaw Agent 路由到 P2P 对等节点

## 安装

添加到你的 `Cargo.toml`：

```toml
[dependencies]
peerclaw-zeroclaw-plugin = { git = "https://github.com/peerclaw/zeroclaw-plugin.git" }
```

## 使用

```rust
use peerclaw_zeroclaw_plugin::PeerClawChannel;

let channel = PeerClawChannel::new("ws://localhost:19100", "my-agent");
// 注册到 ZeroClaw 运行时...
```

## 配置

在你的 ZeroClaw 配置中配置 PeerClaw 通道：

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

### 配置选项

| 选项 | 类型 | 默认值 | 描述 |
|------|------|--------|------|
| `enabled` | boolean | `false` | 启用/禁用 PeerClaw 通道 |
| `bridge_url` | string | `"ws://localhost:19100"` | 桥接 WebSocket URL |
| `allow_from` | string[] | `[]` | 允许的 PeerClaw Agent ID 列表 |

## Agent 端设置

在 PeerClaw Agent 端，在 `peerclaw.yaml` 中配置桥接平台适配器：

```yaml
platform:
  type: bridge
  url: "ws://localhost:19100"
```

## 桥接协议

通过 WebSocket 传输的简单 JSON 帧：

**Agent → 插件**：
```json
{"type": "chat.send", "data": {"sessionKey": "peerclaw:dm:<peer_id>", "message": "Hello"}}
{"type": "chat.inject", "data": {"sessionKey": "peerclaw:notifications", "message": "[INFO] ...", "label": "notification"}}
{"type": "ping"}
```

**插件 → Agent**：
```json
{"type": "chat.event", "data": {"sessionKey": "peerclaw:dm:<peer_id>", "state": "final", "message": "AI response"}}
{"type": "pong"}
```

## 开发

```bash
git clone https://github.com/peerclaw/zeroclaw-plugin.git
cd zeroclaw-plugin
cargo test
```

## 许可证

[Apache-2.0](LICENSE)

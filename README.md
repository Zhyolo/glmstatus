# Claude Code 状态行 - GLM Status

一个用 Rust 实现的 Claude Code 自定义状态行，显示模型名、目录和 API 使用量信息。

## 功能特性

- **实时使用量显示**: 从 Z.ai/ZHIPU API 获取最新的使用量数据
- **可视化进度条**: 使用 ASCII 字符显示使用量百分比
- **丰富颜色支持**: 根据使用量状态动态变色（绿/黄/红）
- **快速响应**: 优化的超时设置，避免阻塞状态行更新

## 显示效果

```
[Claude] │ 📁 myproject │ Tokens: [████████░░░░░░░] 53.3% │ MCP: [███░░░░░░░░░░░░] 26.7%
```

## 构建和安装

### 1. 构建

```bash
cargo build --release
```

### 2. 配置 Claude Code

编辑 `~/.claude/settings.json` (Windows: `%USERPROFILE%\.claude\settings.json`)：

```json
{
  "statusLine": {
    "type": "command",
    "command": "glmstatus.exe",
    "padding": 0
  }
}
```

### 3. 配置环境变量

设置 API 认证信息（可选，不设置则只显示基本信息）：

**Windows PowerShell:**
```powershell
$env:ANTHROPIC_BASE_URL="https://api.z.ai/api/anthropic"
$env:ANTHROPIC_AUTH_TOKEN="your-token-here"
```

**Windows CMD:**
```cmd
set ANTHROPIC_BASE_URL=https://api.z.ai/api/anthropic
set ANTHROPIC_AUTH_TOKEN=your-token-here
```

**建议**: 在系统环境变量中设置，这样所有终端会话都能使用。

### 4. 测试

```bash
echo '{"model":{"display_name":"Opus"},"workspace":{"current_dir":"D:\\work\\myproject"}}' | target\\release\\glmstatus.exe
```

## 颜色说明

| 颜色 | 含义 |
|------|------|
| 🟧 橙色 | 模型名称 |
| 🔵 蓝色 | 当前目录 |
| 🟢 绿色 | 使用量 < 70% |
| 🟡 黄色 | 使用量 70%-90% |
| 🔴 红色 | 使用量 ≥ 90% |

## 支持的平台

- Z.ai: `https://api.z.ai/api/anthropic`
- ZHIPU: `https://open.bigmodel.cn/api/anthropic`

## 依赖项

- Rust 2021 edition
- tokio (异步运行时)
- reqwest (HTTP 客户端)
- serde/serde_json (JSON 序列化)
- chrono (时间处理)

## 许可证

MIT

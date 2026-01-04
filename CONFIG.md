# Claude Code 状态行配置指南

## 快速配置

### 1. 构建程序

```bash
cargo build --release
```

### 2. 配置 Claude Code

创建或编辑 `~/.claude/settings.json` (Windows: `%USERPROFILE%\.claude\settings.json`)：

```json
{
  "statusLine": {
    "type": "command",
    "command": "glmstatus.exe",
    "padding": 0
  }
}
```

### 3. 设置环境变量（可选）

如果想要显示 API 使用量，需要设置以下环境变量：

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

**系统环境变量（推荐）:**
1. 右键"此电脑" → "属性" → "高级系统设置"
2. "环境变量" → "用户变量" → "新建"
3. 添加 `ANTHROPIC_BASE_URL` 和 `ANTHROPIC_AUTH_TOKEN`

## 显示效果

```
[Opus] │ 📁 glmstatus │ 🔹 Tokens: [█░░░░░░░░░░░░░]   5.0% │ 🔸 MCP: [███░░░░░░░░░░░]  22.0%
```

- **橙色**: 模型名称
- **蓝色**: 当前目录
- **绿色**: 使用量 < 70%
- **黄色**: 使用量 70%-90%
- **红色**: 使用量 ≥ 90%

## 手动测试

```bash
echo '{"model":{"display_name":"Opus"},"workspace":{"current_dir":"D:\\\\work\\\\myproject"}}' | target\\release\\glmstatus.exe
```

## 支持的平台

| 平台 | ANTHROPIC_BASE_URL |
|------|-------------------|
| Z.ai | `https://api.z.ai/api/anthropic` |
| ZHIPU | `https://open.bigmodel.cn/api/anthropic` |

## 故障排除

### 状态行不显示
- 检查可执行文件路径是否正确
- 确保有执行权限
- 手动运行命令测试

### 使用量不显示
- 检查环境变量是否设置
- 验证 API token 是否有效
- 查看网络连接

### 颜色不显示
- 确保终端支持 ANSI 颜色
- Windows 10+ 默认支持

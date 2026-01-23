#!/usr/bin/env rust-script
//!
//! Claude Code Status Line - 显示模型和使用量信息
//!
//! 从 stdin 读取 JSON 输入，显示包含 API 使用量状态的状态行

use reqwest::header::{AUTHORIZATION, CONTENT_TYPE};
use serde::Deserialize;
use std::env;
use std::time::Duration;
use tokio::io::{AsyncBufReadExt, BufReader};
use tokio::time::timeout;

// 简单的错误类型
type Result<T> = std::result::Result<T, Box<dyn std::error::Error + Send + Sync>>;

// 简单的 URL 解析，提取 scheme 和 host
fn parse_base_url(url: &str) -> Result<(String, String)> {
    // 简单解析：https://api.z.ai/api/anthropic -> (https, api.z.ai)
    if let Some(rest) = url.strip_prefix("http://") {
        if let Some(host_end) = rest.find('/') {
            let host = &rest[..host_end];
            return Ok(("http".to_string(), host.to_string()));
        }
        return Ok(("http".to_string(), rest.to_string()));
    }
    if let Some(rest) = url.strip_prefix("https://") {
        if let Some(host_end) = rest.find('/') {
            let host = &rest[..host_end];
            return Ok(("https".to_string(), host.to_string()));
        }
        return Ok(("https".to_string(), rest.to_string()));
    }
    Err("Invalid URL format".into())
}

// ANSI 颜色代码
const COLOR_RESET: &str = "\x1b[0m";
const COLOR_BOLD: &str = "\x1b[1m";

// 预定义颜色
const COLOR_MODEL: &str = "\x1b[38;2;255;180;80m";      // 橙色 - 模型名
const COLOR_DIR: &str = "\x1b[38;2;150;180;255m";        // 蓝色 - 目录
const COLOR_GOOD: &str = "\x1b[38;2;100;200;100m";       // 绿色 - 使用量正常
const COLOR_WARNING: &str = "\x1b[38;2;255;200;50m";     // 黄色 - 使用量警告
const COLOR_DANGER: &str = "\x1b[38;2;255;100;100m";     // 红色 - 使用量危险
const COLOR_INFO: &str = "\x1b[38;2;150;150;180m";       // 灰蓝 - 分隔符

// Claude Code 输入的 JSON 结构
#[derive(Debug, Deserialize)]
struct StatusInput {
    model: Option<ModelInfo>,
    workspace: Option<WorkspaceInfo>,
    #[serde(default)]
    context_window: Option<ContextWindow>,
    #[serde(flatten)]
    _other: serde_json::Value,
}

#[derive(Debug, Deserialize)]
struct ModelInfo {
    _id: Option<String>,
    display_name: Option<String>,
}

#[derive(Debug, Deserialize)]
struct CurrentUsage {
    #[serde(default)]
    input_tokens: u64,
    #[serde(default)]
    output_tokens: u64,
    #[serde(default)]
    cache_creation_input_tokens: u64,
    #[serde(default)]
    cache_read_input_tokens: u64,
}

#[derive(Debug, Deserialize)]
struct ContextWindow {
    #[serde(default)]
    current_usage: Option<CurrentUsage>,
    #[serde(default)]
    context_window_size: u64,
    #[serde(default)]
    _total_input_tokens: Option<u64>,
    #[serde(default)]
    _total_output_tokens: Option<u64>,
}

#[derive(Debug, Deserialize)]
struct WorkspaceInfo {
    current_dir: Option<String>,
    _project_dir: Option<String>,
}

// API 响应结构
#[derive(Debug, Deserialize)]
struct ApiResponse<T> {
    data: T,
    _code: Option<i32>,
    _message: Option<String>,
}

// 配额限制响应
#[derive(Debug, Deserialize)]
struct QuotaLimit {
    limits: Vec<LimitItem>,
}

#[derive(Debug, Deserialize, Clone)]
struct LimitItem {
    #[serde(rename = "type")]
    limit_type: String,
    percentage: f64,
    // 当前使用量（可能是当天总量）
    #[serde(default, alias = "currentValue")]
    current_value: f64,
    #[serde(default)]
    _usage_details: Option<serde_json::Value>,
}

// 使用量信息（同时包含总量和百分比）
struct UsageInfo {
    total_tokens: f64,    // 当天使用的 token 总量
    percentage: f64,      // 配额百分比
}

// 格式化 token 数量（例如：1500000 -> 1.5M）
fn format_tokens(tokens: f64) -> String {
    if tokens >= 1_000_000_000.0 {
        format!("{:.1}B", tokens / 1_000_000_000.0)
    } else if tokens >= 1_000_000.0 {
        format!("{:.1}M", tokens / 1_000_000.0)
    } else if tokens >= 1_000.0 {
        format!("{:.1}K", tokens / 1_000.0)
    } else {
        format!("{:.0}", tokens)
    }
}

// 计算上下文窗口使用信息
fn calculate_context_usage(context_window: &ContextWindow) -> Option<(UsageInfo, u64)> {
    let current = context_window.current_usage.as_ref()?;

    // 总使用量 = input + cache_creation + cache_read + output
    let total_used = current.input_tokens
        + current.cache_creation_input_tokens
        + current.cache_read_input_tokens
        + current.output_tokens;

    let window_size = context_window.context_window_size;

    if window_size == 0 {
        return None;
    }

    let percentage = (total_used as f64 / window_size as f64) * 100.0;

    Some((UsageInfo {
        total_tokens: total_used as f64,
        percentage,
    }, window_size))
}

// 创建上下文窗口进度条可视化（详细型）
fn create_context_visual(info: &(UsageInfo, u64)) -> String {
    let (usage_info, window_size) = info;
    let width: usize = 15;
    let filled = (usage_info.percentage / 100.0 * width as f64).round() as usize;
    let empty = width.saturating_sub(filled);

    let color = if usage_info.percentage >= 90.0 {
        COLOR_DANGER
    } else if usage_info.percentage >= 70.0 {
        COLOR_WARNING
    } else {
        COLOR_GOOD
    };

    // 显示：进度条 + 百分比 + 当前使用量/窗口大小
    format!(
        "{}[{}{}{}]{} {:>5.1}% {}{}/{}{}",
        color,
        "█".repeat(filled),
        COLOR_RESET,
        "░".repeat(empty),
        color,
        usage_info.percentage,
        COLOR_BOLD,
        format_tokens(usage_info.total_tokens),
        format_tokens(*window_size as f64),
        COLOR_RESET
    )
}

// 创建紧凑上下文窗口可视化（无进度条）
fn create_context_visual_compact(info: &(UsageInfo, u64)) -> String {
    let (usage_info, window_size) = info;

    let color = if usage_info.percentage >= 90.0 {
        COLOR_DANGER
    } else if usage_info.percentage >= 70.0 {
        COLOR_WARNING
    } else {
        COLOR_GOOD
    };

    // 显示：百分比 + 当前使用量/窗口大小（无进度条）
    format!(
        "{}{:>5.1}% {}{}/{}{}",
        color,
        usage_info.percentage,
        COLOR_BOLD,
        format_tokens(usage_info.total_tokens),
        format_tokens(*window_size as f64),
        COLOR_RESET
    )
}

// 创建进度条可视化
fn create_progress_visual(info: &UsageInfo) -> String {
    let width: usize = 15;
    let filled = (info.percentage / 100.0 * width as f64).round() as usize;
    let empty = width.saturating_sub(filled);

    let color = if info.percentage >= 90.0 {
        COLOR_DANGER
    } else if info.percentage >= 70.0 {
        COLOR_WARNING
    } else {
        COLOR_GOOD
    };

    // 显示：进度条 + 百分比 + 当天总量
    format!(
        "{}[{}{}{}]{} {:>5.1}% {}{}{}",
        color,
        "█".repeat(filled),
        COLOR_RESET,
        "░".repeat(empty),
        color,
        info.percentage,
        COLOR_BOLD,
        format_tokens(info.total_tokens),
        COLOR_RESET
    )
}

// 创建紧凑进度条可视化（无进度条）
fn create_progress_visual_compact(info: &UsageInfo) -> String {
    let color = if info.percentage >= 90.0 {
        COLOR_DANGER
    } else if info.percentage >= 70.0 {
        COLOR_WARNING
    } else {
        COLOR_GOOD
    };

    // 显示：百分比 + 当天总量（无进度条）
    format!(
        "{}{:>5.1}% {}{}{}",
        color,
        info.percentage,
        COLOR_BOLD,
        format_tokens(info.total_tokens),
        COLOR_RESET
    )
}

// 查询配额限制
async fn query_quota_limit(base_url: &str, auth_token: &str) -> Result<QuotaLimit> {
    let (scheme, host) = parse_base_url(base_url)?;
    let base_domain = format!("{}://{}", scheme, host);
    let quota_url = format!("{}/api/monitor/usage/quota/limit", base_domain);

    let client = reqwest::Client::builder()
        .timeout(Duration::from_secs(2))
        .build()?;

    let response = timeout(
        Duration::from_millis(1500),
        client
            .get(&quota_url)
            .header(AUTHORIZATION, auth_token)
            .header(CONTENT_TYPE, "application/json")
            .header("Accept-Language", "en-US,en")
            .send()
    )
    .await
    .map_err(|_| Box::<dyn std::error::Error + Send + Sync>::from("API 请求超时"))?
    .map_err(|e| Box::<dyn std::error::Error + Send + Sync>::from(format!("API 请求失败: {}", e)))?;

    if !response.status().is_success() {
        return Err(Box::<dyn std::error::Error + Send + Sync>::from(
            format!("API 返回错误: {}", response.status())
        ));
    }

    let api_response: ApiResponse<QuotaLimit> = response.json().await?;
    Ok(api_response.data)
}

// 获取使用量摘要（同时获取总量和百分比）
async fn get_usage_summary() -> Result<(Option<UsageInfo>, Option<UsageInfo>)> {
    let base_url = env::var("ANTHROPIC_BASE_URL").unwrap_or_default();
    let auth_token = env::var("ANTHROPIC_AUTH_TOKEN").unwrap_or_default();

    if base_url.is_empty() || auth_token.is_empty() {
        return Ok((None, None));
    }

    match query_quota_limit(&base_url, &auth_token).await {
        Ok(quota) => {
            let token_usage = quota.limits.iter()
                .find(|l| l.limit_type == "TOKENS_LIMIT")
                .map(|l| UsageInfo {
                    total_tokens: l.current_value,
                    percentage: l.percentage,
                });

            let time_usage = quota.limits.iter()
                .find(|l| l.limit_type == "TIME_LIMIT")
                .map(|l| UsageInfo {
                    total_tokens: l.current_value,
                    percentage: l.percentage,
                });

            Ok((token_usage, time_usage))
        }
        Err(_) => {
            Ok((None, None))
        }
    }
}

// 主函数
#[tokio::main]
async fn main() -> Result<()> {
    // 从 stdin 读取 JSON
    let mut input_str = String::new();
    let reader = BufReader::new(tokio::io::stdin());
    let mut lines = reader.lines();
    while let Ok(Some(line)) = lines.next_line().await {
        input_str.push_str(&line);
        if input_str.trim().len() > 10000 {
            break;
        }
    }

    // 解析 JSON
    let input: StatusInput = serde_json::from_str(&input_str)
        .unwrap_or_else(|_| StatusInput {
            model: None,
            workspace: None,
            context_window: None,
            _other: serde_json::json!({}),
        });

    // 获取模型名
    let model_name = input.model
        .and_then(|m| m.display_name)
        .unwrap_or_else(|| "Claude".to_string());

    // 读取紧凑模式配置
    let compact_mode = env::var("GLMSTATUS_COMPACT")
        .map(|v| v == "1" || v.eq_ignore_ascii_case("true"))
        .unwrap_or(false);

    // 获取当前目录名
    let dir_name = input.workspace
        .and_then(|w| w.current_dir)
        .and_then(|p| std::path::PathBuf::from(p)
            .file_name()
            .map(|n| n.to_string_lossy().to_string()))
        .unwrap_or_else(|| "unknown".to_string());

    // 计算上下文窗口使用量
    let context_usage = input.context_window
        .as_ref()
        .and_then(|cw| calculate_context_usage(cw));

    // 查询使用量
    let (token_usage, time_usage) = get_usage_summary().await.unwrap_or((None, None));

    // 构建状态行
    let mut parts = vec![];

    // 模型名（橙色加粗）
    parts.push(format!("{}{}[{}]{}",
        COLOR_BOLD, COLOR_MODEL, model_name, COLOR_RESET));

    // 目录名（蓝色）
    parts.push(format!("{}📁 {}{}",
        COLOR_DIR, dir_name, COLOR_RESET));

    // Token 使用量进度条
    if let Some(usage) = token_usage {
        let bar = if compact_mode {
            create_progress_visual_compact(&usage)
        } else {
            create_progress_visual(&usage)
        };
        let label = if usage.percentage >= 90.0 {
            format!("{}⚠{} ", COLOR_DANGER, COLOR_RESET)
        } else {
            "🔹 ".to_string()
        };
        parts.push(format!("{}Tokens: {}{}", label, bar, COLOR_RESET));
    }

    // MCP 使用量进度条
    if let Some(usage) = time_usage {
        let bar = if compact_mode {
            create_progress_visual_compact(&usage)
        } else {
            create_progress_visual(&usage)
        };
        let label = if usage.percentage >= 90.0 {
            format!("{}⚠{} ", COLOR_DANGER, COLOR_RESET)
        } else {
            "🔸 ".to_string()
        };
        parts.push(format!("{}MCP: {}{}", label, bar, COLOR_RESET));
    }

    // 上下文窗口使用量进度条
    if let Some(usage) = context_usage {
        let bar = if compact_mode {
            create_context_visual_compact(&usage)
        } else {
            create_context_visual(&usage)
        };
        let label = if usage.0.percentage >= 90.0 {
            format!("{}⚠{} ", COLOR_DANGER, COLOR_RESET)
        } else {
            "🪟 ".to_string()
        };
        parts.push(format!("{}Ctx: {}{}", label, bar, COLOR_RESET));
    }

    // 分隔符和输出
    let status_line = format!("{} │ {}",
        parts.join(&format!("{}│{} ", COLOR_INFO, COLOR_RESET)),
        COLOR_INFO
    );

    println!("{}", status_line);

    Ok(())
}

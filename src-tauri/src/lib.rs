use serde::{Deserialize, Serialize};
use serde_json::Value;
use tauri::{
    menu::{CheckMenuItem, Menu, MenuItem, PredefinedMenuItem, Submenu},
    tray::TrayIconBuilder,
    Emitter, LogicalPosition, LogicalSize, Manager, Position, Size, WebviewWindow,
};
use tauri_plugin_autostart::ManagerExt as AutostartManagerExt;
use tauri_plugin_opener::OpenerExt;

#[derive(Clone, Serialize)]
struct Window {
    used_percent: f64,
    remaining_percent: f64,
    reset_after_seconds: i64,
    reset_at: Option<Value>,
}
#[derive(Clone, Serialize)]
struct CodexUsage {
    weekly: Window,
    plan_type: String,
    plan_multiplier: Option<String>,
    reset_credits: Option<i64>,
    reset_credit_expires_at: Option<Value>,
    credit_balance: Option<f64>,
    has_credits: bool,
}
#[derive(Clone, Serialize)]
struct ClaudeExtraUsage {
    enabled: bool,
    monthly_limit: Option<f64>,
    used_credits: Option<f64>,
    utilization: Option<f64>,
}
#[derive(Clone, Serialize)]
struct ClaudeUsage {
    five_hour: Option<Window>,
    seven_day: Option<Window>,
    weekly_scoped: Option<Window>,
    weekly_scoped_label: Option<String>,
    seven_day_opus: Option<Window>,
    seven_day_sonnet: Option<Window>,
    plan_type: String,
    extra_usage: Option<ClaudeExtraUsage>,
}
#[derive(Clone, Serialize)]
struct TrafficUsage {
    used_gb: f64,
    remaining_gb: f64,
    quota_gb: f64,
    reset_date: String,
    estimated: bool,
    fetched_at: Option<String>,
}
#[derive(Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
struct TrafficState {
    #[serde(default)]
    service_name: String,
    #[serde(default)]
    plan: String,
    #[serde(rename = "quotaGB")]
    quota_gb: f64,
    #[serde(rename = "officialUsedGB")]
    official_used_gb: f64,
    #[serde(default)]
    #[serde(rename = "officialRemainingGB")]
    official_remaining_gb: f64,
    #[serde(default)]
    official_checked_at: Option<String>,
    #[serde(rename = "estimatedUsedGB")]
    estimated_used_gb: f64,
    #[serde(default)]
    last_counter_bytes: Option<u64>,
    #[serde(default)]
    last_rx_bytes: Option<u64>,
    #[serde(default)]
    last_tx_bytes: Option<u64>,
    #[serde(default)]
    last_updated: Option<String>,
    reset_date: String,
    #[serde(default)]
    last_error: Option<String>,
    #[serde(default)]
    reboot_detected_at: Option<String>,
    #[serde(default)]
    ssh_target: Option<String>,
    #[serde(default)]
    ssh_key_path: Option<String>,
    #[serde(default)]
    interface: Option<String>,
    #[serde(flatten)]
    extra: serde_json::Map<String, Value>,
}
#[derive(Clone, Serialize)]
struct ProviderErrors {
    codex: Option<String>,
    claude: Option<String>,
    traffic: Option<String>,
}
#[derive(Clone, Serialize)]
struct Usage {
    codex: Option<CodexUsage>,
    claude: Option<ClaudeUsage>,
    traffic: Option<TrafficUsage>,
    errors: ProviderErrors,
    fetched_at: String,
}
#[derive(Deserialize)]
struct Auth {
    tokens: Tokens,
}
#[derive(Deserialize)]
struct Tokens {
    access_token: String,
    account_id: Option<String>,
}
#[derive(Serialize, Deserialize)]
struct SavedWindowPosition {
    x: f64,
    y: f64,
    #[serde(default)]
    user_moved: bool,
}
#[derive(Serialize)]
struct ImmersiveState {
    active: bool,
}
#[derive(Default)]
struct UsageState {
    cache: std::sync::Mutex<Option<Usage>>,
    refresh_lock: tokio::sync::Mutex<()>,
}

fn position_file() -> Option<std::path::PathBuf> {
    dirs::config_dir().map(|dir| dir.join("codex-island").join("window-position.json"))
}
fn language_file() -> Option<std::path::PathBuf> {
    dirs::config_dir().map(|dir| dir.join("codex-island").join("language.txt"))
}
fn read_language() -> String {
    language_file()
        .and_then(|path| std::fs::read_to_string(path).ok())
        .map(|value| {
            value
                .trim_matches(|character: char| {
                    character.is_whitespace() || character == '\u{feff}'
                })
                .to_owned()
        })
        .filter(|value| {
            [
                "zh-CN", "zh-TW", "en", "ja", "ko", "es", "fr", "de", "pt-BR", "ru",
            ]
            .contains(&value.as_str())
        })
        .unwrap_or_else(|| "zh-CN".to_owned())
}
fn write_language(language: &str) {
    if let Some(path) = language_file() {
        if let Some(parent) = path.parent() {
            let _ = std::fs::create_dir_all(parent);
        }
        let _ = std::fs::write(path, language);
    }
}
#[tauri::command]
fn get_app_language() -> String {
    read_language()
}
fn sync_language_to_windows(app: &tauri::AppHandle, language: &str) {
    let payload = serde_json::to_string(language).unwrap_or_else(|_| "\"zh-CN\"".to_owned());
    let script = format!("window.dispatchEvent(new CustomEvent('codex-island-language-dom-change', {{ detail: {payload} }}));");
    for label in ["main", "panel"] {
        let _ = app.emit_to(label, "codex-island-language-change", language.to_owned());
        if let Some(window) = app.get_webview_window(label) {
            let _ = window.eval(&script);
        }
    }
}
struct TrayLabels {
    show: &'static str,
    refresh: &'static str,
    autostart: &'static str,
    language: &'static str,
    github: &'static str,
    toolbox: &'static str,
    quit: &'static str,
}
fn tray_labels(language: &str) -> TrayLabels {
    match language {
        "en" => TrayLabels {
            show: "Show Codex Island",
            refresh: "Refresh now",
            autostart: "Launch at startup",
            language: "Language",
            github: "GitHub repository",
            toolbox: "Feige Toolbox",
            quit: "Quit Codex Island",
        },
        "ja" => TrayLabels {
            show: "Codex Island を表示",
            refresh: "今すぐ更新",
            autostart: "起動時に実行",
            language: "言語",
            github: "GitHub リポジトリ",
            toolbox: "非哥ツールボックス",
            quit: "Codex Island を終了",
        },
        "ko" => TrayLabels {
            show: "Codex Island 표시",
            refresh: "지금 새로고침",
            autostart: "시작 시 실행",
            language: "언어",
            github: "GitHub 저장소",
            toolbox: "非哥 도구 상자",
            quit: "Codex Island 종료",
        },
        "zh-TW" => TrayLabels {
            show: "顯示 Codex Island",
            refresh: "立即重新整理",
            autostart: "開機時啟動",
            language: "語言",
            github: "GitHub 儲存庫",
            toolbox: "非哥工具箱",
            quit: "結束 Codex Island",
        },
        "es" => TrayLabels {
            show: "Mostrar Codex Island",
            refresh: "Actualizar ahora",
            autostart: "Iniciar con el sistema",
            language: "Idioma",
            github: "Repositorio de GitHub",
            toolbox: "Feige Toolbox",
            quit: "Salir de Codex Island",
        },
        "fr" => TrayLabels {
            show: "Afficher Codex Island",
            refresh: "Actualiser maintenant",
            autostart: "Lancer au démarrage",
            language: "Langue",
            github: "Dépôt GitHub",
            toolbox: "Feige Toolbox",
            quit: "Quitter Codex Island",
        },
        "de" => TrayLabels {
            show: "Codex Island anzeigen",
            refresh: "Jetzt aktualisieren",
            autostart: "Beim Start ausführen",
            language: "Sprache",
            github: "GitHub-Repository",
            toolbox: "Feige Toolbox",
            quit: "Codex Island beenden",
        },
        "pt-BR" => TrayLabels {
            show: "Mostrar Codex Island",
            refresh: "Atualizar agora",
            autostart: "Iniciar com o sistema",
            language: "Idioma",
            github: "Repositório GitHub",
            toolbox: "Feige Toolbox",
            quit: "Sair do Codex Island",
        },
        "ru" => TrayLabels {
            show: "Показать Codex Island",
            refresh: "Обновить сейчас",
            autostart: "Запускать при старте",
            language: "Язык",
            github: "Репозиторий GitHub",
            toolbox: "Feige Toolbox",
            quit: "Выйти из Codex Island",
        },
        _ => TrayLabels {
            show: "显示 Codex Island",
            refresh: "立即刷新",
            autostart: "开机时启动",
            language: "语言",
            github: "GitHub 仓库",
            toolbox: "非哥工具箱",
            quit: "退出 Codex Island",
        },
    }
}

fn parse_codex_window(v: &Value) -> Result<Window, String> {
    let used = v
        .get("used_percent")
        .and_then(Value::as_f64)
        .unwrap_or(0.0)
        .clamp(0.0, 100.0);
    Ok(Window {
        used_percent: used,
        remaining_percent: 100.0 - used,
        reset_after_seconds: v
            .get("reset_after_seconds")
            .and_then(Value::as_i64)
            .unwrap_or(0),
        reset_at: v.get("reset_at").cloned(),
    })
}
fn seconds_until(value: &Value) -> i64 {
    value
        .as_str()
        .and_then(|text| chrono::DateTime::parse_from_rfc3339(text).ok())
        .map(|date| (date.timestamp() - chrono::Utc::now().timestamp()).max(0))
        .or_else(|| {
            value
                .as_i64()
                .map(|timestamp| (timestamp - unix_now_seconds() as i64).max(0))
        })
        .unwrap_or(0)
}
fn parse_claude_window(v: Option<&Value>) -> Option<Window> {
    let value = v.filter(|value| !value.is_null())?;
    let used = value
        .get("utilization")
        .and_then(Value::as_f64)?
        .clamp(0.0, 100.0);
    let reset_at = value
        .get("resets_at")
        .or_else(|| value.get("reset_at"))
        .cloned();
    let reset_after_seconds = reset_at.as_ref().map(seconds_until).unwrap_or(0);
    Some(Window {
        used_percent: used,
        remaining_percent: 100.0 - used,
        reset_after_seconds,
        reset_at,
    })
}
fn parse_claude_scoped_window(body: &Value) -> (Option<Window>, Option<String>) {
    let Some(limit) = body
        .get("limits")
        .and_then(Value::as_array)
        .and_then(|limits| {
            limits
                .iter()
                .find(|limit| limit.get("kind").and_then(Value::as_str) == Some("weekly_scoped"))
        })
    else {
        return (None, None);
    };
    let used = limit
        .get("percent")
        .and_then(Value::as_f64)
        .map(|value| value.clamp(0.0, 100.0));
    let reset_at = limit.get("resets_at").cloned();
    let window = used.map(|used| Window {
        used_percent: used,
        remaining_percent: 100.0 - used,
        reset_after_seconds: reset_at.as_ref().map(seconds_until).unwrap_or(0),
        reset_at,
    });
    let label = limit
        .get("scope")
        .and_then(|scope| scope.get("model"))
        .and_then(|model| model.get("display_name"))
        .and_then(Value::as_str)
        .map(|value| {
            if value.eq_ignore_ascii_case("fable") {
                "Fable 5".to_owned()
            } else {
                value.to_owned()
            }
        });
    (window, label)
}
fn weekly_window(limit: &Value) -> Result<&Value, String> {
    [limit.get("primary_window"), limit.get("secondary_window")]
        .into_iter()
        .flatten()
        .filter(|window| !window.is_null())
        .max_by_key(|window| {
            window
                .get("limit_window_seconds")
                .and_then(Value::as_i64)
                .unwrap_or(0)
        })
        .ok_or_else(|| "缺少周额度".to_owned())
}
fn find_expiry(value: &Value) -> Option<Value> {
    match value {
        Value::Object(map) => {
            for key in [
                "expires_at",
                "expiresAt",
                "expiration_time",
                "expirationTime",
                "expires",
            ] {
                if let Some(found) = map.get(key) {
                    return Some(found.clone());
                }
            }
            for key in ["credits", "reset_credits", "items", "available", "grants"] {
                if let Some(found) = map.get(key).and_then(find_expiry) {
                    return Some(found);
                }
            }
            None
        }
        Value::Array(items) => items.iter().find_map(find_expiry),
        _ => None,
    }
}
fn bottom_right_origin(
    area_x: f64,
    area_y: f64,
    area_width: f64,
    area_height: f64,
    window_width: f64,
    window_height: f64,
    margin: f64,
) -> (f64, f64) {
    (
        (area_x + area_width - window_width - margin).max(area_x),
        (area_y + area_height - window_height - margin).max(area_y),
    )
}
fn position_window_on_launch(
    window: &WebviewWindow,
    width: f64,
    height: f64,
) -> Result<(), String> {
    let monitor = window
        .primary_monitor()
        .map_err(|e| e.to_string())?
        .or(window.current_monitor().map_err(|e| e.to_string())?)
        .ok_or("未找到显示器")?;
    let scale = monitor.scale_factor();
    let work_area = monitor.work_area();
    let size = work_area.size.to_logical::<f64>(scale);
    let position = work_area.position.to_logical::<f64>(scale);
    const EDGE_MARGIN: f64 = 18.0;
    let (left, top) = bottom_right_origin(
        position.x,
        position.y,
        size.width,
        size.height,
        width,
        height,
        EDGE_MARGIN,
    );
    window
        .set_size(Size::Logical(LogicalSize::new(width, height)))
        .map_err(|e| e.to_string())?;
    window
        .set_position(Position::Logical(LogicalPosition::new(left, top)))
        .map_err(|e| e.to_string())
}
#[cfg(target_os = "macos")]
fn set_island_window_level(window: &WebviewWindow) -> Result<(), String> {
    window
        .with_webview(|webview| unsafe {
            let native_window: &objc2_app_kit::NSWindow = &*webview.ns_window().cast();
            native_window.setLevel(objc2_app_kit::NSStatusWindowLevel);
        })
        .map_err(|e| e.to_string())
}
#[cfg(not(target_os = "macos"))]
fn set_island_window_level(window: &WebviewWindow) -> Result<(), String> {
    window.set_always_on_top(true).map_err(|e| e.to_string())
}
async fn request_codex_usage() -> Result<CodexUsage, String> {
    let path = dirs::home_dir()
        .ok_or("无法定位用户目录")?
        .join(".codex")
        .join("auth.json");
    let auth: Auth = serde_json::from_str(
        &std::fs::read_to_string(path).map_err(|_| "未找到 Codex 登录态，请先登录 Codex")?,
    )
    .map_err(|_| "Codex 登录态格式无效")?;
    let client = reqwest::Client::new();
    let mut request = client
        .get("https://chatgpt.com/backend-api/wham/usage")
        .bearer_auth(&auth.tokens.access_token)
        .header("User-Agent", "CodexIsland/0.1 (local-only)")
        .header("Cache-Control", "no-cache");
    if let Some(id) = auth.tokens.account_id {
        request = request.header("ChatGPT-Account-ID", id);
    }
    let body: Value = request
        .send()
        .await
        .map_err(|_| "无法连接 OpenAI 额度接口")?
        .error_for_status()
        .map_err(|e| {
            format!(
                "OpenAI 额度接口错误：{}",
                e.status().map(|x| x.as_u16()).unwrap_or(0)
            )
        })?
        .json()
        .await
        .map_err(|_| "OpenAI 返回的额度数据无法解析")?;
    let limit = body.get("rate_limit").ok_or("OpenAI 未返回额度窗口")?;
    let credits = body.get("credits").unwrap_or(&Value::Null);
    let reset = body.get("rate_limit_reset_credits").unwrap_or(&Value::Null);
    let mut reset_request = client
        .get("https://chatgpt.com/backend-api/wham/rate-limit-reset-credits")
        .bearer_auth(&auth.tokens.access_token)
        .header("User-Agent", "CodexIsland/0.1 (local-only)");
    if let Some(id) = body.get("account_id").and_then(Value::as_str) {
        reset_request = reset_request.header("ChatGPT-Account-ID", id);
    }
    let reset_detail = match reset_request.send().await {
        Ok(response) => match response.error_for_status() {
            Ok(response) => response.json::<Value>().await.ok(),
            Err(_) => None,
        },
        Err(_) => None,
    };
    let reset_credit_expires_at = reset_detail
        .as_ref()
        .and_then(find_expiry)
        .or_else(|| find_expiry(reset));
    // Legacy dual-window mapping (restore if the 5-hour quota returns):
    // primary: parse_window(limit.get("primary_window").ok_or("缺少短期额度")?)?,
    // secondary: parse_window(limit.get("secondary_window").ok_or("缺少周额度")?)?,
    Ok(CodexUsage {
        weekly: parse_codex_window(weekly_window(limit)?)?,
        plan_type: body
            .get("plan_type")
            .and_then(Value::as_str)
            .unwrap_or("unknown")
            .to_owned(),
        plan_multiplier: body
            .get("promo")
            .and_then(|p| {
                p.get("multiplier")
                    .or_else(|| p.get("rate_limit_multiplier"))
            })
            .and_then(Value::as_str)
            .map(str::to_owned),
        reset_credits: ["available_count", "availableCount", "remaining", "count"]
            .iter()
            .find_map(|key| reset.get(*key).and_then(Value::as_i64)),
        reset_credit_expires_at,
        credit_balance: credits.get("balance").and_then(Value::as_f64),
        has_credits: credits
            .get("has_credits")
            .and_then(Value::as_bool)
            .unwrap_or(false),
    })
}

#[derive(Debug)]
struct ClaudeCredential {
    access_token: String,
    subscription_type: Option<String>,
}

fn parse_claude_credential(raw: &str) -> Result<ClaudeCredential, String> {
    let body: Value = serde_json::from_str(raw.trim_matches(char::from(0)))
        .map_err(|_| "Claude Code 登录态格式无效")?;
    let oauth = body.get("claudeAiOauth").unwrap_or(&body);
    let access_token = oauth
        .get("accessToken")
        .or_else(|| oauth.get("access_token"))
        .and_then(Value::as_str)
        .filter(|value| !value.is_empty())
        .ok_or("Claude Code 登录态缺少 access token")?
        .to_owned();
    let subscription_type = oauth
        .get("subscriptionType")
        .or_else(|| oauth.get("subscription_type"))
        .and_then(Value::as_str)
        .map(str::to_owned);
    Ok(ClaudeCredential {
        access_token,
        subscription_type,
    })
}

fn claude_credentials_file() -> Option<std::path::PathBuf> {
    std::env::var_os("CLAUDE_CONFIG_DIR")
        .map(std::path::PathBuf::from)
        .map(|dir| dir.join(".credentials.json"))
        .or_else(|| dirs::home_dir().map(|dir| dir.join(".claude").join(".credentials.json")))
}

#[cfg(target_os = "windows")]
fn read_claude_native_credential() -> Option<String> {
    use windows::{
        core::HSTRING,
        Win32::Security::Credentials::{CredFree, CredReadW, CREDENTIALW, CRED_TYPE_GENERIC},
    };
    unsafe {
        let mut credential: *mut CREDENTIALW = std::ptr::null_mut();
        CredReadW(
            &HSTRING::from("Claude Code-credentials"),
            CRED_TYPE_GENERIC,
            None,
            &mut credential,
        )
        .ok()?;
        if credential.is_null() {
            return None;
        }
        let item = &*credential;
        let bytes =
            std::slice::from_raw_parts(item.CredentialBlob, item.CredentialBlobSize as usize)
                .to_vec();
        CredFree(credential.cast());
        String::from_utf8(bytes.clone())
            .ok()
            .filter(|value| value.trim_start().starts_with('{'))
            .or_else(|| {
                if bytes.len() % 2 != 0 {
                    return None;
                }
                let words = bytes
                    .chunks_exact(2)
                    .map(|chunk| u16::from_le_bytes([chunk[0], chunk[1]]))
                    .collect::<Vec<_>>();
                String::from_utf16(&words)
                    .ok()
                    .map(|value| value.trim_matches(char::from(0)).to_owned())
            })
    }
}

#[cfg(target_os = "macos")]
fn read_claude_native_credential() -> Option<String> {
    std::process::Command::new("security")
        .args([
            "find-generic-password",
            "-s",
            "Claude Code-credentials",
            "-w",
        ])
        .output()
        .ok()
        .filter(|output| output.status.success())
        .and_then(|output| String::from_utf8(output.stdout).ok())
}

#[cfg(all(not(target_os = "windows"), not(target_os = "macos")))]
fn read_claude_native_credential() -> Option<String> {
    None
}

fn read_claude_credential() -> Result<ClaudeCredential, String> {
    if let Ok(token) = std::env::var("CLAUDE_CODE_OAUTH_TOKEN") {
        if !token.trim().is_empty() {
            return Ok(ClaudeCredential {
                access_token: token,
                subscription_type: None,
            });
        }
    }
    let file_value = claude_credentials_file().and_then(|path| std::fs::read_to_string(path).ok());
    let raw = file_value
        .or_else(read_claude_native_credential)
        .ok_or("未找到 Claude Code 登录态，请先在 Claude Code 中执行 /login")?;
    parse_claude_credential(&raw)
}

fn parse_claude_usage(body: &Value, plan_type: String) -> Result<ClaudeUsage, String> {
    let five_hour = parse_claude_window(body.get("five_hour"));
    let seven_day = parse_claude_window(body.get("seven_day"));
    let (weekly_scoped, weekly_scoped_label) = parse_claude_scoped_window(body);
    let seven_day_opus = parse_claude_window(body.get("seven_day_opus"));
    let seven_day_sonnet = parse_claude_window(body.get("seven_day_sonnet"));
    if five_hour.is_none()
        && seven_day.is_none()
        && weekly_scoped.is_none()
        && seven_day_opus.is_none()
        && seven_day_sonnet.is_none()
    {
        return Err("Anthropic 未返回额度窗口".to_owned());
    }
    let extra_usage = body
        .get("extra_usage")
        .filter(|value| !value.is_null())
        .map(|value| ClaudeExtraUsage {
            enabled: value
                .get("is_enabled")
                .or_else(|| value.get("enabled"))
                .and_then(Value::as_bool)
                .unwrap_or(false),
            monthly_limit: value.get("monthly_limit").and_then(Value::as_f64),
            used_credits: value.get("used_credits").and_then(Value::as_f64),
            utilization: value.get("utilization").and_then(Value::as_f64),
        });
    Ok(ClaudeUsage {
        five_hour,
        seven_day,
        weekly_scoped,
        weekly_scoped_label,
        seven_day_opus,
        seven_day_sonnet,
        plan_type,
        extra_usage,
    })
}

async fn request_claude_usage() -> Result<ClaudeUsage, String> {
    let credential = read_claude_credential()?;
    let response = reqwest::Client::new()
        .get("https://api.anthropic.com/api/oauth/usage")
        .bearer_auth(&credential.access_token)
        .header("anthropic-beta", "oauth-2025-04-20")
        .header("User-Agent", "CodexIsland/1.0 (local-only)")
        .header("Cache-Control", "no-cache")
        .send()
        .await
        .map_err(|_| "无法连接 Anthropic 额度接口")?
        .error_for_status()
        .map_err(|error| {
            format!(
                "Anthropic 额度接口错误：{}",
                error.status().map(|status| status.as_u16()).unwrap_or(0)
            )
        })?;
    let body: Value = response
        .json()
        .await
        .map_err(|_| "Anthropic 返回的额度数据无法解析")?;
    parse_claude_usage(
        &body,
        credential
            .subscription_type
            .unwrap_or_else(|| "Claude".to_owned()),
    )
}

fn traffic_state_file() -> Option<std::path::PathBuf> {
    if let Some(path) = std::env::var_os("CODEX_ISLAND_TRAFFIC_STATE") {
        return Some(std::path::PathBuf::from(path));
    }
    dirs::config_dir().map(|dir| dir.join("codex-island").join("traffic-state.json"))
}

fn read_traffic_state(path: &std::path::Path) -> Result<TrafficState, String> {
    let raw =
        std::fs::read_to_string(path).map_err(|_| format!("未找到流量配置：{}", path.display()))?;
    serde_json::from_str(&raw).map_err(|_| "流量配置格式无效".to_owned())
}

fn traffic_usage_from_state(state: &TrafficState) -> TrafficUsage {
    let used = state.estimated_used_gb.max(0.0);
    TrafficUsage {
        used_gb: used,
        remaining_gb: (state.quota_gb - used).max(0.0),
        quota_gb: state.quota_gb,
        reset_date: state.reset_date.clone(),
        estimated: true,
        fetched_at: state.last_updated.clone(),
    }
}

fn validate_network_interface(value: &str) -> Result<(), String> {
    if value.is_empty()
        || !value
            .chars()
            .all(|character| character.is_ascii_alphanumeric() || "_.-".contains(character))
    {
        return Err("流量配置中的网卡名称无效".to_owned());
    }
    Ok(())
}

fn read_remote_counters(state: &TrafficState) -> Result<(u64, u64), String> {
    let target = state
        .ssh_target
        .as_deref()
        .filter(|value| !value.trim().is_empty())
        .ok_or("流量配置缺少 sshTarget")?;
    let key = state
        .ssh_key_path
        .as_deref()
        .filter(|value| !value.trim().is_empty())
        .ok_or("流量配置缺少 sshKeyPath")?;
    let interface = state.interface.as_deref().unwrap_or("eth0");
    validate_network_interface(interface)?;
    if !std::path::Path::new(key).is_file() {
        return Err("流量 SSH 私钥不存在".to_owned());
    }
    let remote_command = format!(
        "cat /sys/class/net/{interface}/statistics/rx_bytes /sys/class/net/{interface}/statistics/tx_bytes"
    );
    let mut command = std::process::Command::new(if cfg!(target_os = "windows") {
        "ssh.exe"
    } else {
        "ssh"
    });
    #[cfg(target_os = "windows")]
    {
        use std::os::windows::process::CommandExt;
        const CREATE_NO_WINDOW: u32 = 0x0800_0000;
        command.creation_flags(CREATE_NO_WINDOW);
    }
    let output = command
        .args([
            "-i",
            key,
            "-o",
            "BatchMode=yes",
            "-o",
            "ConnectTimeout=8",
            "-o",
            "StrictHostKeyChecking=yes",
            target,
            &remote_command,
        ])
        .output()
        .map_err(|_| "无法启动 SSH 流量读取")?;
    if !output.status.success() {
        return Err("暂时无法连接 VPS 读取流量".to_owned());
    }
    let values = String::from_utf8_lossy(&output.stdout)
        .split_whitespace()
        .map(str::parse::<u64>)
        .collect::<Result<Vec<_>, _>>()
        .map_err(|_| "VPS 返回的流量计数无法解析")?;
    if values.len() != 2 {
        return Err("VPS 返回的流量计数不完整".to_owned());
    }
    Ok((values[0], values[1]))
}

fn advance_traffic_reset_date(state: &mut TrafficState) -> bool {
    let today = chrono::Local::now().date_naive();
    let Ok(mut reset) = chrono::NaiveDate::parse_from_str(&state.reset_date, "%Y-%m-%d") else {
        return false;
    };
    let mut advanced = false;
    while reset < today {
        let Some(next) = reset.checked_add_months(chrono::Months::new(1)) else {
            break;
        };
        reset = next;
        advanced = true;
    }
    if advanced {
        state.reset_date = reset.format("%Y-%m-%d").to_string();
    }
    advanced
}

fn apply_traffic_counters(state: &mut TrafficState, rx: u64, tx: u64) {
    let total = rx.saturating_add(tx);
    let previous = state.last_counter_bytes.unwrap_or(total);
    let delta = if total >= previous {
        total - previous
    } else {
        state.reboot_detected_at = Some(chrono::Utc::now().to_rfc3339());
        total
    };
    if advance_traffic_reset_date(state) {
        state.estimated_used_gb = delta as f64 / 1_000_000_000.0;
    } else {
        state.estimated_used_gb += delta as f64 / 1_000_000_000.0;
    }
    state.estimated_used_gb = (state.estimated_used_gb * 10_000.0).round() / 10_000.0;
    state.last_counter_bytes = Some(total);
    state.last_rx_bytes = Some(rx);
    state.last_tx_bytes = Some(tx);
    state.last_updated = Some(chrono::Utc::now().to_rfc3339());
    state.last_error = None;
}

fn refresh_traffic_state() -> Result<TrafficUsage, String> {
    let path = traffic_state_file().ok_or("无法确定流量配置位置")?;
    let mut state = read_traffic_state(&path)?;
    let (rx, tx) = read_remote_counters(&state)?;
    apply_traffic_counters(&mut state, rx, tx);
    let payload = serde_json::to_vec_pretty(&state).map_err(|_| "无法保存流量状态")?;
    std::fs::write(&path, payload).map_err(|_| "无法保存流量状态")?;
    Ok(traffic_usage_from_state(&state))
}

fn read_traffic_snapshot() -> Result<TrafficUsage, String> {
    let path = traffic_state_file().ok_or("无法确定流量配置位置")?;
    read_traffic_state(&path).map(|state| traffic_usage_from_state(&state))
}

async fn request_traffic_usage() -> Result<TrafficUsage, String> {
    tokio::task::spawn_blocking(refresh_traffic_state)
        .await
        .map_err(|_| "流量刷新任务异常".to_owned())?
}

async fn request_usage() -> Result<Usage, String> {
    let (codex_result, claude_result, traffic_result) = tokio::join!(
        request_codex_usage(),
        request_claude_usage(),
        request_traffic_usage()
    );
    let codex_error = codex_result.as_ref().err().cloned();
    let claude_error = claude_result.as_ref().err().cloned();
    let traffic_error = traffic_result.as_ref().err().cloned();
    let traffic = traffic_result.ok().or_else(|| read_traffic_snapshot().ok());
    if codex_result.is_err() && claude_result.is_err() && traffic.is_none() {
        return Err(format!(
            "Codex：{}；Claude：{}；流量：{}",
            codex_error.as_deref().unwrap_or("不可用"),
            claude_error.as_deref().unwrap_or("不可用"),
            traffic_error.as_deref().unwrap_or("不可用")
        ));
    }
    Ok(Usage {
        codex: codex_result.ok(),
        claude: claude_result.ok(),
        traffic,
        errors: ProviderErrors {
            codex: codex_error,
            claude: claude_error,
            traffic: traffic_error,
        },
        fetched_at: chrono_like_now(),
    })
}
async fn refresh_usage(app: &tauri::AppHandle) -> Result<Usage, String> {
    let state = app.state::<UsageState>();
    let _guard = state.refresh_lock.lock().await;
    let usage = request_usage().await?;
    if let Ok(mut slot) = state.cache.lock() {
        *slot = Some(usage.clone());
    }
    let _ = app.emit("codex-island-usage-change", usage.clone());
    Ok(usage)
}
fn retry_delay_seconds(failures: u32) -> u64 {
    if failures == 0 {
        return 60;
    }
    30_u64
        .saturating_mul(1_u64 << failures.saturating_sub(1).min(6))
        .min(30 * 60)
}
#[cfg(test)]
mod usage_refresh_tests {
    use super::{
        apply_traffic_counters, bottom_right_origin, parse_claude_credential, parse_claude_usage,
        retry_delay_seconds, TrafficState,
    };
    use serde_json::json;

    #[test]
    fn refresh_delay_recovers_and_caps_backoff() {
        assert_eq!(retry_delay_seconds(0), 60);
        assert_eq!(retry_delay_seconds(1), 30);
        assert_eq!(retry_delay_seconds(2), 60);
        assert_eq!(retry_delay_seconds(3), 120);
        assert_eq!(retry_delay_seconds(20), 30 * 60);
    }

    #[test]
    fn places_launch_window_inside_bottom_right_work_area() {
        assert_eq!(
            bottom_right_origin(0.0, 0.0, 1920.0, 1040.0, 176.0, 88.0, 18.0),
            (1726.0, 934.0)
        );
        assert_eq!(
            bottom_right_origin(-1280.0, 0.0, 1280.0, 720.0, 176.0, 88.0, 18.0),
            (-194.0, 614.0)
        );
    }

    #[test]
    fn parses_claude_code_credential_without_exposing_refresh_token() {
        let credential = parse_claude_credential(r#"{"claudeAiOauth":{"accessToken":"oauth-test","refreshToken":"secret","subscriptionType":"max"}}"#).unwrap();
        assert_eq!(credential.access_token, "oauth-test");
        assert_eq!(credential.subscription_type.as_deref(), Some("max"));
    }

    #[test]
    fn parses_claude_rate_limit_windows() {
        let usage = parse_claude_usage(&json!({
            "five_hour": { "utilization": 24.5, "resets_at": "2099-01-01T00:00:00Z" },
            "seven_day": { "utilization": 58.0, "resets_at": "2099-01-03T00:00:00Z" },
            "limits": [{ "kind": "weekly_scoped", "percent": 4.0, "resets_at": "2099-01-04T00:00:00Z", "scope": { "model": { "display_name": "Fable" } } }],
            "seven_day_opus": null,
            "extra_usage": { "is_enabled": true, "monthly_limit": 50.0, "used_credits": 3.5, "utilization": 7.0 }
        }), "max".to_owned()).unwrap();
        assert_eq!(usage.five_hour.unwrap().remaining_percent, 75.5);
        assert_eq!(usage.seven_day.unwrap().remaining_percent, 42.0);
        assert_eq!(usage.weekly_scoped.unwrap().remaining_percent, 96.0);
        assert_eq!(usage.weekly_scoped_label.as_deref(), Some("Fable 5"));
        assert!(usage.extra_usage.unwrap().enabled);
    }

    #[test]
    fn adds_bidirectional_traffic_delta_to_official_baseline() {
        let mut state: TrafficState = serde_json::from_value(json!({
            "quotaGB": 1000.0,
            "officialUsedGB": 1.25,
            "estimatedUsedGB": 1.25,
            "lastCounterBytes": 2_000_000_000_u64,
            "resetDate": "2099-09-13"
        }))
        .unwrap();
        apply_traffic_counters(&mut state, 1_500_000_000, 1_000_000_000);
        assert!((state.estimated_used_gb - 1.75).abs() < 0.0001);
        assert_eq!(state.last_counter_bytes, Some(2_500_000_000));
    }
}
async fn run_usage_refresh_loop(app: tauri::AppHandle) {
    let mut failures = 0_u32;
    let mut next_attempt = unix_now_seconds().saturating_add(60);
    loop {
        tokio::time::sleep(std::time::Duration::from_secs(5)).await;
        let now = unix_now_seconds();
        if now < next_attempt {
            continue;
        }
        match refresh_usage(&app).await {
            Ok(_) => failures = 0,
            Err(error) => {
                failures = failures.saturating_add(1);
                let _ = app.emit("codex-island-usage-error", error);
            }
        }
        next_attempt = unix_now_seconds().saturating_add(retry_delay_seconds(failures));
    }
}
#[tauri::command]
async fn fetch_usage(
    window: WebviewWindow,
    app: tauri::AppHandle,
    force: Option<bool>,
) -> Result<Usage, String> {
    // The hidden detail WebView normally reads the shared snapshot. Its explicit
    // refresh button passes force=true and performs a real network refresh.
    if window.label() == "panel" && !force.unwrap_or(false) {
        if let Some(usage) = app
            .state::<UsageState>()
            .cache
            .lock()
            .ok()
            .and_then(|slot| slot.clone())
        {
            return Ok(usage);
        }
    }
    refresh_usage(&app).await
}
fn unix_now_seconds() -> u64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap_or_default()
        .as_secs()
}
fn chrono_like_now() -> String {
    unix_now_seconds().to_string()
}
#[tauri::command]
fn set_expanded(
    window: WebviewWindow,
    expanded: bool,
    immersive: bool,
    content_width: Option<f64>,
    content_height: Option<f64>,
) -> Result<(), String> {
    // Resize tightly around the actual visible island while preserving its visual center.
    // Immersive mode only changes the inner visual capsule. Keeping the native window
    // at the collapsed size preserves the island's screen anchor and avoids a left shift.
    let (width, height) = if immersive {
        // The immersive window is click-through, so keep its full visual canvas intact.
        (520.0, 64.0)
    } else {
        let (fallback_width, fallback_height) = if expanded {
            (520.0, 397.0)
        } else {
            (236.0, 46.0)
        };
        (
            content_width
                .filter(|value| *value >= 100.0)
                .unwrap_or(fallback_width),
            content_height
                .filter(|value| *value >= 30.0)
                .unwrap_or(fallback_height),
        )
    };
    // The React layout uses CSS pixels. Logical sizing keeps that layout stable
    // at 100%, 125%, 150%, and 200% Windows DPI scaling.
    set_island_window_level(&window)?;
    // Immersive mode is display-only: every pointer event goes to the app underneath.
    window
        .set_ignore_cursor_events(immersive)
        .map_err(|e| e.to_string())?;
    let scale = window.scale_factor().map_err(|e| e.to_string())?;
    let old_size = window
        .outer_size()
        .map_err(|e| e.to_string())?
        .to_logical::<f64>(scale);
    let old_position = window
        .outer_position()
        .map_err(|e| e.to_string())?
        .to_logical::<f64>(scale);
    if (old_size.width - width).abs() > 0.5 || (old_size.height - height).abs() > 0.5 {
        // Separate position and size calls create two compositor frames on Windows.
        // Apply both together so the island never visibly jumps while resizing.
        #[cfg(target_os = "windows")]
        {
            use windows::Win32::UI::WindowsAndMessaging::{
                SetWindowPos, SWP_DEFERERASE, SWP_NOACTIVATE, SWP_NOOWNERZORDER, SWP_NOZORDER,
            };
            let new_position = LogicalPosition::new(
                old_position.x + (old_size.width - width) / 2.0,
                old_position.y,
            );
            let physical_position = new_position.to_physical::<i32>(scale);
            let physical_size = LogicalSize::new(width, height).to_physical::<u32>(scale);
            unsafe {
                SetWindowPos(
                    window.hwnd().map_err(|e| e.to_string())?,
                    None,
                    physical_position.x,
                    physical_position.y,
                    physical_size.width as i32,
                    physical_size.height as i32,
                    // Keep the existing WebView frame while its bounds change;
                    // otherwise transparent windows may briefly erase the bar text.
                    SWP_DEFERERASE | SWP_NOACTIVATE | SWP_NOOWNERZORDER | SWP_NOZORDER,
                )
                .map_err(|e| e.to_string())?;
            }
        }
        #[cfg(not(target_os = "windows"))]
        {
            let new_position = LogicalPosition::new(
                old_position.x + (old_size.width - width) / 2.0,
                old_position.y,
            );
            window
                .set_position(Position::Logical(new_position))
                .map_err(|e| e.to_string())?;
            window
                .set_size(Size::Logical(LogicalSize::new(width, height)))
                .map_err(|e| e.to_string())?;
        }
    }
    Ok(())
}
#[cfg(target_os = "windows")]
#[tauri::command]
fn get_immersive_state(_window: WebviewWindow) -> Result<ImmersiveState, String> {
    use windows::Win32::{
        Foundation::{POINT, RECT},
        Graphics::Gdi::{
            ClientToScreen, GetMonitorInfoW, MonitorFromWindow, MONITORINFO,
            MONITOR_DEFAULTTONEAREST,
        },
        System::Threading::GetCurrentProcessId,
        UI::WindowsAndMessaging::{
            GetClassNameW, GetClientRect, GetForegroundWindow, GetWindowLongW, GetWindowRect,
            GetWindowTextW, GetWindowThreadProcessId, IsZoomed, GWL_STYLE, WS_CAPTION,
        },
    };
    unsafe {
        let foreground = GetForegroundWindow();
        if foreground.0.is_null() {
            return Ok(ImmersiveState { active: false });
        }
        let mut foreground_pid = 0;
        GetWindowThreadProcessId(foreground, Some(&mut foreground_pid));
        if foreground_pid == GetCurrentProcessId() {
            return Ok(ImmersiveState { active: false });
        }
        let mut title_buffer = [0u16; 256];
        let mut class_buffer = [0u16; 256];
        let title_len = GetWindowTextW(foreground, &mut title_buffer).max(0) as usize;
        let class_len = GetClassNameW(foreground, &mut class_buffer).max(0) as usize;
        let window_identity = format!(
            "{} {}",
            String::from_utf16_lossy(&title_buffer[..title_len]),
            String::from_utf16_lossy(&class_buffer[..class_len])
        )
        .to_ascii_lowercase();
        // Desktop shells and desktop-fence overlays can own the foreground while a user
        // works normally. They are not immersive application surfaces.
        if [
            "progman",
            "workerw",
            "desktop",
            "fence",
            "textinputhost",
            "windows 输入体验",
        ]
        .iter()
        .any(|term| window_identity.contains(term))
        {
            return Ok(ImmersiveState { active: false });
        }
        let mut foreground_rect = RECT::default();
        if GetWindowRect(foreground, &mut foreground_rect).is_err() {
            return Ok(ImmersiveState { active: false });
        }
        let monitor = MonitorFromWindow(foreground, MONITOR_DEFAULTTONEAREST);
        let mut monitor_info = MONITORINFO {
            cbSize: std::mem::size_of::<MONITORINFO>() as u32,
            ..Default::default()
        };
        if !GetMonitorInfoW(monitor, &mut monitor_info).as_bool() {
            return Ok(ImmersiveState { active: false });
        }
        let screen = monitor_info.rcMonitor;
        // A maximized framed window is still normal work. Full-screen means either an
        // unmaximized borderless surface or a maximized surface with its caption removed.
        let tolerance = 2;
        let fills_monitor = foreground_rect.left <= screen.left + tolerance
            && foreground_rect.top <= screen.top + tolerance
            && foreground_rect.right >= screen.right - tolerance
            && foreground_rect.bottom >= screen.bottom - tolerance;
        let style = GetWindowLongW(foreground, GWL_STYLE) as u32;
        let is_frameless = (style & WS_CAPTION.0) == 0;
        // Chromium, Electron, and some players keep WS_CAPTION while in full
        // screen. Their client area still fills the monitor, unlike a normal
        // maximized window whose client area excludes chrome or the taskbar.
        let mut client_rect = RECT::default();
        let client_fills_monitor = if GetClientRect(foreground, &mut client_rect).is_ok() {
            let mut client_top_left = POINT {
                x: client_rect.left,
                y: client_rect.top,
            };
            let mut client_bottom_right = POINT {
                x: client_rect.right,
                y: client_rect.bottom,
            };
            ClientToScreen(foreground, &mut client_top_left).as_bool()
                && ClientToScreen(foreground, &mut client_bottom_right).as_bool()
                && client_top_left.x <= screen.left + tolerance
                && client_top_left.y <= screen.top + tolerance
                && client_bottom_right.x >= screen.right - tolerance
                && client_bottom_right.y >= screen.bottom - tolerance
        } else {
            false
        };
        let is_full_screen = fills_monitor
            && (!IsZoomed(foreground).as_bool() || is_frameless || client_fills_monitor);
        // Normal maximized and topmost windows must never hide the island.
        // Immersive mode is reserved for a genuine foreground full-screen surface.
        Ok(ImmersiveState {
            active: is_full_screen,
        })
    }
}
#[cfg(target_os = "macos")]
#[tauri::command]
fn get_immersive_state(window: WebviewWindow) -> Result<ImmersiveState, String> {
    use core_foundation::{
        array::CFArray,
        base::{CFType, TCFType},
        dictionary::CFDictionary,
        number::CFNumber,
    };
    use core_graphics::{
        geometry::CGRect,
        window::{
            kCGWindowBounds, kCGWindowLayer, kCGWindowListExcludeDesktopElements,
            kCGWindowListOptionOnScreenOnly, kCGWindowOwnerPID, CGWindowListCopyWindowInfo,
        },
    };
    use std::ffi::c_void;

    fn value(dict: &CFDictionary, key: *const c_void) -> Option<CFType> {
        let raw = *dict.find(key)?;
        if raw.is_null() {
            return None;
        }
        Some(unsafe { CFType::wrap_under_get_rule(raw as _) })
    }

    let scale = window.scale_factor().map_err(|e| e.to_string())?;
    let island_position = window
        .outer_position()
        .map_err(|e| e.to_string())?
        .to_logical::<f64>(scale);
    let island_size = window
        .outer_size()
        .map_err(|e| e.to_string())?
        .to_logical::<f64>(scale);
    // The native main window widens to 520px while details or immersive visuals
    // are active. Coverage must follow the actual resident capsule, not those
    // transparent side gutters, so keep a stable 236x46 target around its center.
    let capsule_left = island_position.x + (island_size.width - 236.0) / 2.0;
    let capsule_top = island_position.y;
    let capsule_right = capsule_left + 236.0;
    let capsule_bottom = capsule_top + 46.0;

    let options = kCGWindowListOptionOnScreenOnly | kCGWindowListExcludeDesktopElements;
    let raw_windows = unsafe { CGWindowListCopyWindowInfo(options, 0) };
    if raw_windows.is_null() {
        return Ok(ImmersiveState { active: false });
    }
    let windows: CFArray<CFDictionary> = unsafe { TCFType::wrap_under_create_rule(raw_windows) };
    let owner_key = unsafe { kCGWindowOwnerPID as *const c_void };
    let layer_key = unsafe { kCGWindowLayer as *const c_void };
    let bounds_key = unsafe { kCGWindowBounds as *const c_void };
    let own_pid = std::process::id() as f64;

    // Quartz is ordered front-to-back. Pick the first foreign layer-zero owner
    // that has a window large enough to contain the whole capsule. This skips
    // cursor/automation helper overlays while still allowing a small ordinary
    // app window to trigger once it genuinely covers the capsule. Then consider
    // all of that owner's windows because its first entry can be a title helper.
    let foreground_pid = windows.iter().find_map(|candidate| {
        let owner_pid = value(&candidate, owner_key)?
            .downcast::<CFNumber>()?
            .to_f64()?;
        if (owner_pid - own_pid).abs() < 0.5 {
            return None;
        }
        let layer = value(&candidate, layer_key)?
            .downcast::<CFNumber>()?
            .to_f64()?;
        if layer.abs() > 0.5 {
            return None;
        }
        let bounds = value(&candidate, bounds_key)?.downcast::<CFDictionary>()?;
        let rect = CGRect::from_dict_representation(&bounds)?;
        if rect.size.width < 236.0 || rect.size.height < 46.0 {
            return None;
        }
        Some(owner_pid)
    });
    let Some(foreground_pid) = foreground_pid else {
        return Ok(ImmersiveState { active: false });
    };

    let tolerance = 1.5;
    let active = windows.iter().any(|candidate| {
        let Some(owner_pid) = value(&candidate, owner_key)
            .and_then(|item| item.downcast::<CFNumber>())
            .and_then(|item| item.to_f64())
        else {
            return false;
        };
        if (owner_pid - foreground_pid).abs() >= 0.5 {
            return false;
        }
        let Some(layer) = value(&candidate, layer_key)
            .and_then(|item| item.downcast::<CFNumber>())
            .and_then(|item| item.to_f64())
        else {
            return false;
        };
        if layer.abs() > 0.5 {
            return false;
        }
        let Some(bounds) =
            value(&candidate, bounds_key).and_then(|item| item.downcast::<CFDictionary>())
        else {
            return false;
        };
        let Some(rect) = CGRect::from_dict_representation(&bounds) else {
            return false;
        };
        let right = rect.origin.x + rect.size.width;
        let bottom = rect.origin.y + rect.size.height;
        rect.origin.x <= capsule_left + tolerance
            && rect.origin.y <= capsule_top + tolerance
            && right >= capsule_right - tolerance
            && bottom >= capsule_bottom - tolerance
    });

    Ok(ImmersiveState { active })
}
#[cfg(all(not(target_os = "windows"), not(target_os = "macos")))]
#[tauri::command]
fn get_immersive_state() -> Result<ImmersiveState, String> {
    Ok(ImmersiveState { active: false })
}
#[tauri::command]
fn save_window_position(window: WebviewWindow) -> Result<(), String> {
    let scale = window.scale_factor().map_err(|e| e.to_string())?;
    let position = window
        .outer_position()
        .map_err(|e| e.to_string())?
        .to_logical::<f64>(scale);
    let path = position_file().ok_or("无法定位应用设置目录")?;
    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent).map_err(|e| e.to_string())?;
    }
    std::fs::write(
        path,
        serde_json::to_string(&SavedWindowPosition {
            x: position.x,
            y: position.y,
            user_moved: true,
        })
        .map_err(|e| e.to_string())?,
    )
    .map_err(|e| e.to_string())
}
#[tauri::command]
fn show_detail_panel(window: WebviewWindow) -> Result<(), String> {
    let panel = window
        .app_handle()
        .get_webview_window("panel")
        .ok_or("未找到详情窗口")?;
    position_detail_panel(&window, &panel)?;
    panel.show().map_err(|e| e.to_string())?;
    let _ = panel.eval("window.dispatchEvent(new Event('codex-island-panel-shown')); ");
    // The details webview spends most of its lifetime hidden. Re-sync its
    // locale whenever it becomes visible so a missed background event can
    // never leave the pill and panel in different languages.
    sync_language_to_windows(window.app_handle(), &read_language());
    Ok(())
}
fn position_detail_panel(window: &WebviewWindow, panel: &WebviewWindow) -> Result<(), String> {
    let scale = window.scale_factor().map_err(|e| e.to_string())?;
    let main_position = window
        .outer_position()
        .map_err(|e| e.to_string())?
        .to_logical::<f64>(scale);
    let main_size = window
        .outer_size()
        .map_err(|e| e.to_string())?
        .to_logical::<f64>(scale);
    let width = 520.0;
    // Start the native hit area directly below the pill. The visible panel keeps
    // its 9px breathing gap inside this window, but the pointer never falls
    // through an unhandled gap while travelling from pill to details.
    let position = LogicalPosition::new(
        main_position.x + (main_size.width - width) / 2.0,
        main_position.y + 46.0,
    );
    set_island_window_level(&panel)?;
    panel
        .set_ignore_cursor_events(false)
        .map_err(|e| e.to_string())?;
    panel
        .set_position(Position::Logical(position))
        .map_err(|e| e.to_string())?;
    panel
        .set_size(Size::Logical(LogicalSize::new(width, 397.0)))
        .map_err(|e| e.to_string())
}
#[tauri::command]
fn hide_detail_panel(app: tauri::AppHandle) -> Result<(), String> {
    if let Some(panel) = app.get_webview_window("panel") {
        panel.hide().map_err(|e| e.to_string())?;
    }
    Ok(())
}
#[cfg(target_os = "windows")]
#[tauri::command]
fn is_cursor_over_island(app: tauri::AppHandle) -> Result<bool, String> {
    use windows::Win32::{
        Foundation::{POINT, RECT},
        UI::WindowsAndMessaging::{GetCursorPos, GetWindowRect},
    };
    unsafe {
        let mut cursor = POINT::default();
        GetCursorPos(&mut cursor).map_err(|e| e.to_string())?;
        for label in ["main", "panel"] {
            let Some(window) = app.get_webview_window(label) else {
                continue;
            };
            if !window.is_visible().unwrap_or(false) {
                continue;
            }
            let mut rect = RECT::default();
            GetWindowRect(window.hwnd().map_err(|e| e.to_string())?, &mut rect)
                .map_err(|e| e.to_string())?;
            if cursor.x >= rect.left
                && cursor.x < rect.right
                && cursor.y >= rect.top
                && cursor.y < rect.bottom
            {
                return Ok(true);
            }
        }
        Ok(false)
    }
}
#[cfg(target_os = "macos")]
#[tauri::command]
fn is_cursor_over_island(app: tauri::AppHandle) -> Result<bool, String> {
    use core_graphics::{
        event::CGEvent,
        event_source::{CGEventSource, CGEventSourceStateID},
    };
    let source = CGEventSource::new(CGEventSourceStateID::CombinedSessionState)
        .map_err(|_| "无法读取 macOS 鼠标状态")?;
    let cursor = CGEvent::new(source)
        .map_err(|_| "无法读取 macOS 鼠标状态")?
        .location();
    for label in ["main", "panel"] {
        let Some(window) = app.get_webview_window(label) else {
            continue;
        };
        if !window.is_visible().unwrap_or(false) {
            continue;
        }
        let scale = window.scale_factor().map_err(|e| e.to_string())?;
        let position = window
            .outer_position()
            .map_err(|e| e.to_string())?
            .to_logical::<f64>(scale);
        let size = window
            .outer_size()
            .map_err(|e| e.to_string())?
            .to_logical::<f64>(scale);
        // When expanded, the main native window is widened to center the
        // separate details window. Only the visible 236x46 capsule should
        // keep the island open; its transparent side gutters must not count
        // as a hover target on macOS.
        let (left, top, width, height) = if label == "main" && size.width > 300.0 {
            (
                position.x + (size.width - 236.0) / 2.0,
                position.y,
                236.0,
                46.0,
            )
        } else {
            (position.x, position.y, size.width, size.height)
        };
        if cursor.x >= left && cursor.x < left + width && cursor.y >= top && cursor.y < top + height
        {
            return Ok(true);
        }
    }
    Ok(false)
}
#[cfg(all(not(target_os = "windows"), not(target_os = "macos")))]
#[tauri::command]
fn is_cursor_over_island() -> Result<bool, String> {
    Ok(false)
}
#[tauri::command]
fn start_window_drag(window: WebviewWindow) -> Result<(), String> {
    window.start_dragging().map_err(|e| e.to_string())
}
#[tauri::command]
fn exit_app(app: tauri::AppHandle) {
    app.exit(0);
}
fn show_main_window(app: &tauri::AppHandle) {
    if let Some(window) = app.get_webview_window("main") {
        let _ = window.show();
        let _ = window.set_focus();
    }
}
pub fn run() {
    tauri::Builder::default()
        .manage(UsageState::default())
        .plugin(tauri_plugin_opener::init())
        .plugin(tauri_plugin_autostart::init(
            tauri_plugin_autostart::MacosLauncher::LaunchAgent,
            None,
        ))
        .setup(|app| {
            #[cfg(target_os = "macos")]
            app.set_activation_policy(tauri::ActivationPolicy::Accessory);
            if let Some(window) = app.get_webview_window("main") {
                let _ = set_island_window_level(&window);
                let _ = position_window_on_launch(&window, 176.0, 88.0);
                let app_handle = app.handle().clone();
                window.on_window_event(move |event| {
                    if matches!(event, tauri::WindowEvent::Moved(_)) {
                        if let (Some(main), Some(panel)) = (
                            app_handle.get_webview_window("main"),
                            app_handle.get_webview_window("panel"),
                        ) {
                            if panel.is_visible().unwrap_or(false) {
                                let _ = position_detail_panel(&main, &panel);
                            }
                        }
                    }
                });
            }
            let language = read_language();
            tauri::async_runtime::spawn(run_usage_refresh_loop(app.handle().clone()));
            let labels = tray_labels(&language);
            let show = CheckMenuItem::with_id(app, "show", labels.show, true, true, None::<&str>)?;
            let refresh = MenuItem::with_id(app, "refresh", labels.refresh, true, None::<&str>)?;
            let autostart = CheckMenuItem::with_id(
                app,
                "autostart",
                labels.autostart,
                true,
                app.autolaunch().is_enabled().unwrap_or(false),
                None::<&str>,
            )?;
            let lang_zh = CheckMenuItem::with_id(
                app,
                "lang-zh-CN",
                "简体中文",
                true,
                language == "zh-CN",
                None::<&str>,
            )?;
            let lang_en = CheckMenuItem::with_id(
                app,
                "lang-en",
                "English",
                true,
                language == "en",
                None::<&str>,
            )?;
            let lang_ja = CheckMenuItem::with_id(
                app,
                "lang-ja",
                "日本語",
                true,
                language == "ja",
                None::<&str>,
            )?;
            let lang_ko = CheckMenuItem::with_id(
                app,
                "lang-ko",
                "한국어",
                true,
                language == "ko",
                None::<&str>,
            )?;
            let lang_zh_tw = CheckMenuItem::with_id(
                app,
                "lang-zh-TW",
                "繁體中文",
                true,
                language == "zh-TW",
                None::<&str>,
            )?;
            let lang_es = CheckMenuItem::with_id(
                app,
                "lang-es",
                "Español",
                true,
                language == "es",
                None::<&str>,
            )?;
            let lang_fr = CheckMenuItem::with_id(
                app,
                "lang-fr",
                "Français",
                true,
                language == "fr",
                None::<&str>,
            )?;
            let lang_de = CheckMenuItem::with_id(
                app,
                "lang-de",
                "Deutsch",
                true,
                language == "de",
                None::<&str>,
            )?;
            let lang_pt = CheckMenuItem::with_id(
                app,
                "lang-pt-BR",
                "Português (Brasil)",
                true,
                language == "pt-BR",
                None::<&str>,
            )?;
            let lang_ru = CheckMenuItem::with_id(
                app,
                "lang-ru",
                "Русский",
                true,
                language == "ru",
                None::<&str>,
            )?;
            let language_menu = Submenu::with_items(
                app,
                labels.language,
                true,
                &[
                    &lang_zh,
                    &lang_zh_tw,
                    &lang_en,
                    &lang_ja,
                    &lang_ko,
                    &lang_es,
                    &lang_fr,
                    &lang_de,
                    &lang_pt,
                    &lang_ru,
                ],
            )?;
            let github = MenuItem::with_id(app, "github", labels.github, true, None::<&str>)?;
            let toolbox = MenuItem::with_id(app, "toolbox", labels.toolbox, true, None::<&str>)?;
            let quit = MenuItem::with_id(app, "quit", labels.quit, true, None::<&str>)?;
            let separator_one = PredefinedMenuItem::separator(app)?;
            let separator_two = PredefinedMenuItem::separator(app)?;
            let separator_three = PredefinedMenuItem::separator(app)?;
            let menu = Menu::with_items(
                app,
                &[
                    &show,
                    &refresh,
                    &separator_one,
                    &autostart,
                    &language_menu,
                    &separator_two,
                    &github,
                    &toolbox,
                    &separator_three,
                    &quit,
                ],
            )?;
            let mut tray = TrayIconBuilder::with_id("codex-island-tray")
                .tooltip("Codex Island")
                .menu(&menu);
            tray = tray.icon(tauri::image::Image::from_bytes(include_bytes!(
                "../icons/tray-avatar.png"
            ))?);
            let show_item = show.clone();
            let autostart_item = autostart.clone();
            let language_menu_item = language_menu.clone();
            let refresh_item = refresh.clone();
            let github_item = github.clone();
            let toolbox_item = toolbox.clone();
            let quit_item = quit.clone();
            let zh_item = lang_zh.clone();
            let zh_tw_item = lang_zh_tw.clone();
            let en_item = lang_en.clone();
            let ja_item = lang_ja.clone();
            let ko_item = lang_ko.clone();
            let es_item = lang_es.clone();
            let fr_item = lang_fr.clone();
            let de_item = lang_de.clone();
            let pt_item = lang_pt.clone();
            let ru_item = lang_ru.clone();
            tray.on_menu_event(move |app, event| match event.id.as_ref() {
                "show" => {
                    if show_item.is_checked().unwrap_or(true) {
                        show_main_window(app);
                    } else {
                        if let Some(window) = app.get_webview_window("main") {
                            let _ = window.hide();
                        }
                        if let Some(panel) = app.get_webview_window("panel") {
                            let _ = panel.hide();
                        }
                    }
                }
                "refresh" => {
                    let _ = app.emit("codex-island-refresh", ());
                }
                "autostart" => {
                    let enabled = autostart_item.is_checked().unwrap_or(false);
                    let result = if enabled {
                        app.autolaunch().enable()
                    } else {
                        app.autolaunch().disable()
                    };
                    if result.is_err() {
                        let _ = autostart_item.set_checked(!enabled);
                    }
                }
                id if id.starts_with("lang-") => {
                    let language = event.id.as_ref().trim_start_matches("lang-");
                    let _ = zh_item.set_checked(language == "zh-CN");
                    let _ = zh_tw_item.set_checked(language == "zh-TW");
                    let _ = en_item.set_checked(language == "en");
                    let _ = ja_item.set_checked(language == "ja");
                    let _ = ko_item.set_checked(language == "ko");
                    let _ = es_item.set_checked(language == "es");
                    let _ = fr_item.set_checked(language == "fr");
                    let _ = de_item.set_checked(language == "de");
                    let _ = pt_item.set_checked(language == "pt-BR");
                    let _ = ru_item.set_checked(language == "ru");
                    write_language(language);
                    let labels = tray_labels(language);
                    let _ = show_item.set_text(labels.show);
                    let _ = refresh_item.set_text(labels.refresh);
                    let _ = autostart_item.set_text(labels.autostart);
                    let _ = language_menu_item.set_text(labels.language);
                    let _ = github_item.set_text(labels.github);
                    let _ = toolbox_item.set_text(labels.toolbox);
                    let _ = quit_item.set_text(labels.quit);
                    sync_language_to_windows(app, language);
                }
                "github" => {
                    let _ = app
                        .opener()
                        .open_url("https://github.com/s840207702/codex-island", None::<&str>);
                }
                "toolbox" => {
                    let _ = app
                        .opener()
                        .open_url("https://www.feige177.com", None::<&str>);
                }
                "quit" => app.exit(0),
                _ => {}
            })
            .build(app)?;
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            fetch_usage,
            get_app_language,
            set_expanded,
            get_immersive_state,
            save_window_position,
            show_detail_panel,
            hide_detail_panel,
            is_cursor_over_island,
            start_window_drag,
            exit_app
        ])
        .run(tauri::generate_context!())
        .expect("error while running Codex Island");
}

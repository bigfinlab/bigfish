//! Yggdrasil 外置登录（皮肤站）支持
//!
//! 皮肤站（LittleSkin、红石皮肤站、Ely.by 等）通过 authlib-injector 提供「外置登录」：
//! - 启动器用 Yggdrasil 协议登录，拿到 accessToken 和角色档案
//! - 启动游戏时加 JVM 参数 `-javaagent:authlib-injector.jar=<API 地址>`，
//!   游戏内的 authlib 会被替换成皮肤站的验证服务，自定义皮肤/披风直接生效
//!
//! 规范：https://yushijinhun.github.io/authlib-injector/

use serde::{Deserialize, Serialize};
use std::time::Duration;

/// 内置的 authlib-injector（v1.2.8，Apache-2.0 / GPL-3.0 双许可）
/// 首次启动游戏时写到 ~/.bigfish/authlib-injector.jar，避免依赖外部下载
const AUTHLIB_JAR: &[u8] = include_bytes!("../assets/authlib-injector.jar");

/// 保存的皮肤站账号
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct YggdrasilAccount {
    /// 规范化后的 Yggdrasil API 根地址（如 https://littleskin.cn/api/yggdrasil）
    pub api_root: String,
    pub access_token: String,
    pub client_token: String,
    /// 无横线 32 位 UUID
    pub uuid: String,
    pub name: String,
}

fn agent() -> ureq::Agent {
    ureq::Agent::new_with_config(
        ureq::Agent::config_builder()
            .timeout_global(Some(Duration::from_secs(30)))
            // 4xx/5xx 不抛错，方便读取 Yggdrasil 的错误响应体（errorMessage）
            .http_status_as_error(false)
            .user_agent("BigFishLauncher/0.2 (Minecraft launcher)")
            .build(),
    )
}

/// 补全协议头并去掉末尾斜杠
fn normalize_base(input: &str) -> String {
    let s = input.trim();
    if s.is_empty() {
        return String::new();
    }
    let s = if s.starts_with("http://") || s.starts_with("https://") {
        s.to_string()
    } else {
        format!("https://{s}")
    };
    s.trim_end_matches('/').to_string()
}

/// 拼接相对 URL（用于 ALI 返回相对路径的情况）
fn join_relative(base: &str, loc: &str) -> String {
    if loc.starts_with("http://") || loc.starts_with("https://") {
        return loc.trim_end_matches('/').to_string();
    }
    if let Some(pos) = base.find("://") {
        let after = &base[pos + 3..];
        let host_end = after.find('/').unwrap_or(after.len());
        if loc.starts_with('/') {
            return format!("{}{}", &base[..pos + 3 + host_end], loc)
                .trim_end_matches('/')
                .to_string();
        }
    }
    format!("{}/{}", base, loc.trim_start_matches('/'))
        .trim_end_matches('/')
        .to_string()
}

/// 解析用户输入的认证服务器地址，支持 ALI（API 地址指示）：
/// 用户只填 `littleskin.cn` 时，请求首页并读取 `X-Authlib-Injector-API-Location`
/// 响应头，找到真正的 API 根地址（如 `https://littleskin.cn/api/yggdrasil`）。
pub fn resolve_api_root(input: &str) -> Result<String, String> {
    let base = normalize_base(input);
    if base.is_empty() {
        return Err("请填写认证服务器地址，例如 littleskin.cn".to_string());
    }
    match agent().get(&format!("{base}/")).call() {
        Ok(resp) => {
            // 1) 优先读 ALI 响应头
            if let Some(loc) = resp
                .headers()
                .get("x-authlib-injector-api-location")
                .and_then(|v| v.to_str().ok())
            {
                let loc = loc.trim();
                if !loc.is_empty() {
                    let full = join_relative(&base, loc);
                    // ALI 指向自身时忽略（规范要求）
                    if full.trim_end_matches('/') != base.trim_end_matches('/') {
                        return Ok(full);
                    }
                }
            }
            // 2) 没有 ALI：看响应体是不是 Yggdrasil 元数据
            let text = resp.into_body().read_to_string().unwrap_or_default();
            if text.contains("skinDomains") || text.contains("signaturePublickey") {
                return Ok(base);
            }
            // 3) 兜底：用户填的大概率就是 API 根
            Ok(base)
        }
        Err(e) => Err(format!("无法访问认证服务器 {base}：{e}")),
    }
}

/// 生成随机 clientToken（32 位 hex）
fn gen_client_token() -> String {
    use std::time::{SystemTime, UNIX_EPOCH};
    let now = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_nanos())
        .unwrap_or(0);
    // 简单混合：时间戳纳秒 + 进程号 + 地址随机性，不用于安全加密，够当请求标识
    let mix = now ^ ((std::process::id() as u128) << 64) ^ (now << 32);
    format!("{mix:032x}")
}

/// 登录皮肤站：邮箱/用户名 + 密码 → Yggdrasil 账号
pub fn authenticate(api_root: &str, username: &str, password: &str) -> Result<YggdrasilAccount, String> {
    let username = username.trim();
    if username.is_empty() || password.is_empty() {
        return Err("请填写邮箱/用户名和密码".to_string());
    }
    let api_root = api_root.trim_end_matches('/');
    let client_token = gen_client_token();
    let body = serde_json::json!({
        "agent": { "name": "Minecraft", "version": 1 },
        "username": username,
        "password": password,
        "clientToken": client_token,
        "requestUser": false
    });
    let url = format!("{api_root}/authserver/authenticate");
    let resp = agent()
        .post(&url)
        .header("Content-Type", "application/json")
        .header("Accept", "application/json")
        .send(body.to_string())
        .map_err(|e| format!("连接认证服务器失败：{e}"))?;
    let status = resp.status().as_u16();
    let text = resp
        .into_body()
        .read_to_string()
        .map_err(|e| format!("读取响应失败：{e}"))?;
    let v: serde_json::Value = serde_json::from_str(&text).unwrap_or(serde_json::Value::Null);
    if status != 200 {
        let msg = v["errorMessage"]
            .as_str()
            .map(String::from)
            .unwrap_or_else(|| format!("登录失败（HTTP {status}）"));
        return Err(msg);
    }
    let access_token = v["accessToken"]
        .as_str()
        .ok_or("服务器响应缺少 accessToken")?
        .to_string();
    let client_token = v["clientToken"]
        .as_str()
        .map(String::from)
        .unwrap_or(client_token);
    let prof = &v["selectedProfile"];
    let name = prof["name"]
        .as_str()
        .ok_or_else(|| "该账号还没有 Minecraft 角色，请先在皮肤站创建角色".to_string())?
        .to_string();
    let uuid = prof["id"].as_str().ok_or("角色缺少 UUID")?.to_string();
    Ok(YggdrasilAccount {
        api_root: api_root.to_string(),
        access_token,
        client_token,
        uuid,
        name,
    })
}

/// 用 refreshToken 刷新（accessToken 过期时）
pub fn refresh(acc: &YggdrasilAccount) -> Result<YggdrasilAccount, String> {
    let api_root = acc.api_root.trim_end_matches('/');
    let body = serde_json::json!({
        "accessToken": acc.access_token,
        "clientToken": acc.client_token,
        "requestUser": false
    });
    let url = format!("{api_root}/authserver/refresh");
    let resp = agent()
        .post(&url)
        .header("Content-Type", "application/json")
        .send(body.to_string())
        .map_err(|e| format!("刷新请求失败：{e}"))?;
    let status = resp.status().as_u16();
    let text = resp.into_body().read_to_string().unwrap_or_default();
    if status != 200 {
        return Err("登录已过期，请重新登录皮肤站".to_string());
    }
    let v: serde_json::Value = serde_json::from_str(&text).map_err(|e| format!("响应解析失败：{e}"))?;
    Ok(YggdrasilAccount {
        api_root: acc.api_root.clone(),
        access_token: v["accessToken"].as_str().unwrap_or(&acc.access_token).to_string(),
        client_token: v["clientToken"]
            .as_str()
            .map(String::from)
            .unwrap_or_else(|| acc.client_token.clone()),
        uuid: v["selectedProfile"]["id"]
            .as_str()
            .map(String::from)
            .unwrap_or_else(|| acc.uuid.clone()),
        name: v["selectedProfile"]["name"]
            .as_str()
            .map(String::from)
            .unwrap_or_else(|| acc.name.clone()),
    })
}

fn account_path() -> std::path::PathBuf {
    crate::home_dir().join(".bigfish").join("yggdrasil.json")
}

/// 读取已保存的皮肤站账号
pub fn load_account() -> Option<YggdrasilAccount> {
    let text = std::fs::read_to_string(account_path()).ok()?;
    serde_json::from_str(&text).ok()
}

/// 保存皮肤站账号
pub fn save_account(acc: &YggdrasilAccount) -> Result<(), String> {
    let p = account_path();
    if let Some(dir) = p.parent() {
        std::fs::create_dir_all(dir).map_err(|e| format!("创建配置目录失败：{e}"))?;
    }
    let text = serde_json::to_string_pretty(acc).map_err(|e| e.to_string())?;
    std::fs::write(&p, text).map_err(|e| format!("保存皮肤站账号失败：{e}"))
}

/// 清除皮肤站账号（退出登录）
pub fn clear_account() -> Result<(), String> {
    let p = account_path();
    if p.exists() {
        std::fs::remove_file(&p).map_err(|e| format!("清除皮肤站账号失败：{e}"))?;
    }
    Ok(())
}

/// 把内置的 authlib-injector.jar 写到 ~/.bigfish/（已存在且大小一致则复用），
/// 返回 jar 的绝对路径供 `-javaagent:` 使用
pub fn ensure_jar() -> Result<std::path::PathBuf, String> {
    let dir = crate::home_dir().join(".bigfish");
    std::fs::create_dir_all(&dir).map_err(|e| format!("创建配置目录失败：{e}"))?;
    let p = dir.join("authlib-injector.jar");
    let up_to_date = std::fs::metadata(&p)
        .map(|m| m.len() == AUTHLIB_JAR.len() as u64)
        .unwrap_or(false);
    if !up_to_date {
        std::fs::write(&p, AUTHLIB_JAR).map_err(|e| format!("写入 authlib-injector.jar 失败：{e}"))?;
    }
    Ok(p)
}

//! Modrinth API —— 模组搜索、版本查询、下载安装
//!
//! 只依赖 ureq + serde_json，不引入额外 crate。
//! API 文档：https://docs.modrinth.com/api/

use serde::Serialize;
use std::path::Path;

use crate::{fetch_bytes, make_agent, Progress};

const API: &str = "https://api.modrinth.com/v2";
const UA: &str = "BigFish/0.3.0 (github.com/bigfinlab/bigfish)";

// ---------- 数据结构 ----------

#[derive(Debug, Clone, Serialize)]
pub struct SearchHit {
    pub project_id: String,
    pub slug: String,
    pub title: String,
    pub description: String,
    pub icon_url: String,
    pub downloads: u64,
    pub categories: Vec<String>,
    pub versions: Vec<String>,
}

#[derive(Debug, Clone, Serialize)]
pub struct SearchResult {
    pub total: u64,
    pub hits: Vec<SearchHit>,
}

#[derive(Debug, Clone, Serialize)]
pub struct ModFile {
    pub url: String,
    pub filename: String,
    pub size: u64,
    pub primary: bool,
    pub sha1: String,
}

#[derive(Debug, Clone, Serialize)]
pub struct ModDependency {
    pub project_id: String,
    pub version_id: String,
    pub dependency_type: String,
}

#[derive(Debug, Clone, Serialize)]
pub struct ModVersion {
    pub id: String,
    pub name: String,
    pub version_number: String,
    pub game_versions: Vec<String>,
    pub loaders: Vec<String>,
    pub files: Vec<ModFile>,
    pub dependencies: Vec<ModDependency>,
    pub downloads: u64,
}

// ---------- 工具 ----------

/// URL 保留字符的最小转义（够用于 query / JSON 参数）
fn enc(s: &str) -> String {
    let mut out = String::with_capacity(s.len() * 3);
    for b in s.bytes() {
        match b {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'_' | b'.' | b'~' => {
                out.push(b as char)
            }
            b' ' => out.push_str("%20"),
            _ => out.push_str(&format!("%{b:02X}")),
        }
    }
    out
}

fn get_json(url: &str) -> Result<serde_json::Value, String> {
    let agent = make_agent(20);
    let mut resp = agent
        .get(url)
        .header("User-Agent", UA)
        .call()
        .map_err(|e| format!("请求失败: {e}"))?;
    let text = resp
        .body_mut()
        .read_to_string()
        .map_err(|e| format!("读取失败: {e}"))?;
    serde_json::from_str(&text).map_err(|e| format!("解析响应失败: {e}"))
}

fn as_str(v: &serde_json::Value, key: &str) -> String {
    v[key].as_str().unwrap_or("").to_string()
}

fn as_u64(v: &serde_json::Value, key: &str) -> u64 {
    v[key].as_u64().unwrap_or(0)
}

fn as_str_vec(v: &serde_json::Value, key: &str) -> Vec<String> {
    v[key]
        .as_array()
        .map(|a| a.iter().filter_map(|x| x.as_str().map(String::from)).collect())
        .unwrap_or_default()
}

// ---------- 搜索 ----------

/// 搜索模组。
/// - `query`：关键词，空字符串表示浏览全部
/// - `mc_version`：按游戏版本过滤（如 "1.20.1"）
/// - `loader`：按加载器过滤（fabric / quilt / forge / neoforge）
pub fn search(
    query: &str,
    mc_version: Option<&str>,
    loader: Option<&str>,
    limit: u32,
    offset: u32,
) -> Result<SearchResult, String> {
    let limit = limit.clamp(1, 50);
    let mut facets: Vec<String> = Vec::new();
    if let Some(v) = mc_version.filter(|s| !s.is_empty()) {
        facets.push(format!("[\"versions:{}\"]", v));
    }
    if let Some(l) = loader.filter(|s| !s.is_empty()) {
        facets.push(format!("[\"categories:{}\"]", l));
    }
    let mut url = format!(
        "{API}/search?query={}&limit={limit}&offset={offset}&index=relevance",
        enc(query)
    );
    if !facets.is_empty() {
        url.push_str(&format!("&facets={}", enc(&format!("[{}]", facets.join(",")))));
    }

    let v = get_json(&url)?;
    let total = as_u64(&v, "total_hits");
    let hits = v["hits"]
        .as_array()
        .map(|arr| {
            arr.iter()
                .map(|h| SearchHit {
                    project_id: as_str(h, "project_id"),
                    slug: as_str(h, "slug"),
                    title: as_str(h, "title"),
                    description: as_str(h, "description"),
                    icon_url: as_str(h, "icon_url"),
                    downloads: as_u64(h, "downloads"),
                    categories: as_str_vec(h, "display_categories"),
                    versions: as_str_vec(h, "versions"),
                })
                .collect()
        })
        .unwrap_or_default();
    Ok(SearchResult { total, hits })
}

// ---------- 版本 ----------

fn parse_version(v: &serde_json::Value) -> ModVersion {
    let files = v["files"]
        .as_array()
        .map(|arr| {
            arr.iter()
                .map(|f| ModFile {
                    url: as_str(f, "url"),
                    filename: as_str(f, "filename"),
                    size: as_u64(f, "size"),
                    primary: f["primary"].as_bool().unwrap_or(false),
                    sha1: f["hashes"]["sha1"].as_str().unwrap_or("").to_string(),
                })
                .collect()
        })
        .unwrap_or_default();
    let dependencies = v["dependencies"]
        .as_array()
        .map(|arr| {
            arr.iter()
                .map(|d| ModDependency {
                    project_id: as_str(d, "project_id"),
                    version_id: as_str(d, "version_id"),
                    dependency_type: as_str(d, "dependency_type"),
                })
                .collect()
        })
        .unwrap_or_default();
    ModVersion {
        id: as_str(v, "id"),
        name: as_str(v, "name"),
        version_number: as_str(v, "version_number"),
        game_versions: as_str_vec(v, "game_versions"),
        loaders: as_str_vec(v, "loaders"),
        files,
        dependencies,
        downloads: as_u64(v, "downloads"),
    }
}

/// 查询某个项目的所有版本（可按游戏版本 / 加载器过滤）
pub fn project_versions(
    project_id: &str,
    mc_version: Option<&str>,
    loader: Option<&str>,
) -> Result<Vec<ModVersion>, String> {
    let mut params: Vec<String> = Vec::new();
    if let Some(v) = mc_version.filter(|s| !s.is_empty()) {
        params.push(format!("game_versions={}", enc(&format!("[\"{v}\"]"))));
    }
    if let Some(l) = loader.filter(|s| !s.is_empty()) {
        params.push(format!("loaders={}", enc(&format!("[\"{l}\"]"))));
    }
    let qs = if params.is_empty() {
        String::new()
    } else {
        format!("?{}", params.join("&"))
    };
    let url = format!("{API}/project/{project_id}/version{qs}");
    let v = get_json(&url)?;
    let mut out: Vec<ModVersion> = v.as_array()
        .map(|arr| arr.iter().map(parse_version).collect())
        .unwrap_or_default();
    // 新的在前
    out.sort_by(|a, b| b.id.cmp(&a.id));
    Ok(out)
}

// ---------- 下载安装 ----------

/// 下载一个版本的主文件到 mods 目录，返回文件名。
/// 若存在同名文件会被覆盖（同版本重装幂等）。
pub fn install_version(
    version: &ModVersion,
    game_dir: &str,
    on_progress: Progress,
) -> Result<String, String> {
    let file = version
        .files
        .iter()
        .find(|f| f.primary)
        .or_else(|| version.files.first())
        .ok_or_else(|| "该版本没有可下载的文件".to_string())?;
    if file.url.is_empty() {
        return Err("下载地址为空".to_string());
    }

    let mods = Path::new(game_dir).join("mods");
    std::fs::create_dir_all(&mods).map_err(|e| format!("创建 mods 目录失败: {e}"))?;
    let dest = mods.join(&file.filename);
    if dest.is_file() {
        on_progress(&format!("{} 已存在，跳过", file.filename));
        return Ok(file.filename.clone());
    }

    on_progress(&format!(
        "下载 {}（{:.1} MB）…",
        file.filename,
        file.size as f64 / 1_048_576.0
    ));
    let agent = make_agent(180);
    let bytes = fetch_bytes(&agent, &file.url)?;
    crate::save_file(&bytes, &dest, &file.sha1)?;
    on_progress(&format!("已安装 {} / {}", version.version_number, file.filename));
    Ok(file.filename.clone())
}

/// 安装指定项目版本（按 project_id + version_id 查 API 后下载）
pub fn install_by_id(
    project_id: &str,
    version_id: &str,
    game_dir: &str,
    on_progress: Progress,
) -> Result<String, String> {
    let url = format!("{API}/version/{version_id}");
    let v = get_json(&url)?;
    let ver = parse_version(&v);
    if ver.id.is_empty() {
        return Err(format!("找不到版本 {version_id}"));
    }
    let _ = project_id;
    install_version(&ver, game_dir, on_progress)
}

/// 拉取项目依赖（required 的 project_id 列表）
pub fn required_dependencies(version: &ModVersion) -> Vec<String> {
    version
        .dependencies
        .iter()
        .filter(|d| d.dependency_type == "required" && !d.project_id.is_empty())
        .map(|d| d.project_id.clone())
        .collect()
}

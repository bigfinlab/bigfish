//! Modrinth 整合包（.mrpack）解析与导入
//!
//! .mrpack 本质是一个 zip：
//! - `modrinth.index.json`：清单（游戏版本、加载器、待下载文件列表）
//! - `overrides/`：要覆盖到游戏目录的文件（config、资源包等）
//!
//! 导入流程：解析 → 确保原版版本已安装 → 安装加载器 → 下载整合包文件 → 解压 overrides

use serde::Serialize;
use std::io::Read;
use std::path::Path;

use crate::{fetch_bytes, make_agent, Progress};

#[derive(Debug, Clone, Serialize)]
pub struct PackInfo {
    pub name: String,
    pub summary: String,
    pub version: String,
    pub mc_version: String,
    /// fabric / quilt / forge / neoforge / ""（无加载器）
    pub loader: String,
    pub loader_version: String,
    pub file_count: usize,
    pub total_size: u64,
}

#[derive(Debug, Clone)]
pub struct PackFile {
    /// 相对游戏目录的路径，如 `mods/sodium.jar`
    pub path: String,
    pub downloads: Vec<String>,
    pub sha1: String,
    pub size: u64,
    /// 客户端用途：required / optional / unsupported
    pub client: String,
}

#[derive(Debug, Clone)]
pub struct PackManifest {
    pub info: PackInfo,
    pub files: Vec<PackFile>,
}

fn read_zip_text(path: &str, entry: &str) -> Result<Option<String>, String> {
    let file = std::fs::File::open(path).map_err(|e| format!("打开整合包失败: {e}"))?;
    let mut zip = zip::ZipArchive::new(file).map_err(|e| format!("不是有效的 zip 文件: {e}"))?;
    let mut out = String::new();
    match zip.by_name(entry) {
        Ok(mut f) => {
            f.read_to_string(&mut out)
                .map_err(|e| format!("读取 {entry} 失败: {e}"))?;
            Ok(Some(out))
        }
        Err(_) => Ok(None),
    }
}

/// 解析 .mrpack 清单（不下载任何东西）
pub fn parse(path: &str) -> Result<PackManifest, String> {
    let text = read_zip_text(path, "modrinth.index.json")?
        .ok_or_else(|| "不是有效的 Modrinth 整合包（缺少 modrinth.index.json）".to_string())?;
    let v: serde_json::Value =
        serde_json::from_str(&text).map_err(|e| format!("整合包清单解析失败: {e}"))?;

    let fmt = v["formatVersion"].as_u64().unwrap_or(0);
    if fmt != 1 {
        return Err(format!("不支持的整合包格式版本: {fmt}"));
    }

    let deps = &v["dependencies"];
    let mc_version = deps["minecraft"].as_str().unwrap_or("").to_string();
    if mc_version.is_empty() {
        return Err("整合包清单缺少 minecraft 版本".to_string());
    }
    let (loader, loader_version) = ["fabric-loader", "quilt-loader", "neoforge", "forge"]
        .iter()
        .find_map(|key| {
            deps[*key].as_str().map(|ver| {
                let kind = key.trim_end_matches("-loader").to_string();
                (kind, ver.to_string())
            })
        })
        .unwrap_or_default();
    // find_map 返回 Option<(String, String)>，unwrap_or_default 得到 ("", "")

    let files: Vec<PackFile> = v["files"]
        .as_array()
        .map(|arr| {
            arr.iter()
                .filter_map(|f| {
                    let path = f["path"].as_str().unwrap_or("");
                    if path.is_empty() {
                        return None;
                    }
                    let downloads = f["downloads"]
                        .as_array()
                        .map(|d| {
                            d.iter()
                                .filter_map(|x| x.as_str().map(String::from))
                                .collect::<Vec<_>>()
                        })
                        .unwrap_or_default();
                    let client = f["env"]["client"].as_str().unwrap_or("required");
                    Some(PackFile {
                        path: path.replace('\\', "/"),
                        downloads,
                        sha1: f["hashes"]["sha1"].as_str().unwrap_or("").to_string(),
                        size: f["fileSize"].as_u64().unwrap_or(0),
                        client: client.to_string(),
                    })
                })
                .collect()
        })
        .unwrap_or_default();

    let total_size = files.iter().map(|f| f.size).sum();
    let info = PackInfo {
        name: v["name"].as_str().unwrap_or("未命名整合包").to_string(),
        summary: v["summary"].as_str().unwrap_or("").to_string(),
        version: v["versionId"].as_str().unwrap_or("").to_string(),
        mc_version,
        loader,
        loader_version,
        file_count: files.len(),
        total_size,
    };
    Ok(PackManifest { info, files })
}

/// 检查某个版本是否已安装
fn is_installed(game_dir: &str, version_id: &str) -> bool {
    crate::list_installed_versions(game_dir)
        .iter()
        .any(|v| v.id == version_id)
}

/// 下载整合包里的所有模组文件到游戏目录
fn download_files(
    manifest: &PackManifest,
    game_dir: &str,
    on_progress: Progress,
) -> Result<(), String> {
    let agent = make_agent(180);
    let total = manifest.files.len();
    let mut done = 0usize;
    let mut skipped = 0usize;

    for (i, f) in manifest.files.iter().enumerate() {
        // 服务端专用模组不装
        if f.client == "unsupported" {
            skipped += 1;
            continue;
        }
        let dest = Path::new(game_dir).join(&f.path);
        if dest.is_file() {
            skipped += 1;
            done += 1;
            continue;
        }
        let Some(url) = f.downloads.first() else {
            on_progress(&format!("跳过（无下载地址）：{}", f.path));
            skipped += 1;
            continue;
        };
        if let Some(parent) = dest.parent() {
            std::fs::create_dir_all(parent).map_err(|e| format!("创建目录失败: {e}"))?;
        }
        if i % 5 == 0 || i == total - 1 {
            on_progress(&format!("下载整合包文件 {}/{total}…", i + 1));
        }
        let bytes = fetch_bytes(&agent, url)
            .map_err(|e| format!("下载 {} 失败: {e}", f.path))?;
        crate::save_file(&bytes, &dest, &f.sha1)
            .map_err(|e| format!("保存 {} 失败: {e}", f.path))?;
        done += 1;
    }
    on_progress(&format!(
        "整合包文件完成：{done} 个（其中跳过 {skipped} 个）"
    ));
    Ok(())
}

/// 把 overrides/ 解压覆盖到游戏目录
fn extract_overrides(path: &str, game_dir: &str, on_progress: Progress) -> Result<usize, String> {
    let file = std::fs::File::open(path).map_err(|e| format!("打开整合包失败: {e}"))?;
    let mut zip = zip::ZipArchive::new(file).map_err(|e| format!("读取 zip 失败: {e}"))?;
    let mut count = 0usize;
    for i in 0..zip.len() {
        let mut entry = zip
            .by_index(i)
            .map_err(|e| format!("读取压缩包条目失败: {e}"))?;
        let name = entry.name().to_string();
        let Some(rel) = name.strip_prefix("overrides/") else {
            continue;
        };
        if rel.is_empty() || entry.is_dir() {
            continue;
        }
        let dest = Path::new(game_dir).join(rel);
        if let Some(parent) = dest.parent() {
            std::fs::create_dir_all(parent).map_err(|e| format!("创建目录失败: {e}"))?;
        }
        let mut buf = Vec::new();
        entry
            .read_to_end(&mut buf)
            .map_err(|e| format!("解压 {rel} 失败: {e}"))?;
        std::fs::write(&dest, &buf).map_err(|e| format!("写入 {rel} 失败: {e}"))?;
        count += 1;
    }
    on_progress(&format!("已覆盖 overrides 文件 {count} 个"));
    Ok(count)
}

/// 导入整合包到指定游戏目录
pub fn import(path: &str, game_dir: &str, on_progress: Progress) -> Result<PackInfo, String> {
    let manifest = parse(path)?;
    let info = manifest.info.clone();
    on_progress(&format!(
        "整合包：{}（Minecraft {} / {} {}）",
        info.name,
        info.mc_version,
        if info.loader.is_empty() { "原版" } else { &info.loader },
        info.loader_version
    ));

    std::fs::create_dir_all(game_dir).map_err(|e| format!("创建游戏目录失败: {e}"))?;

    // 1) 确保原版版本已安装
    if is_installed(game_dir, &info.mc_version) {
        on_progress(&format!("Minecraft {} 已安装", info.mc_version));
    } else {
        on_progress(&format!("安装原版 Minecraft {}…", info.mc_version));
        crate::download_version(&info.mc_version, game_dir, on_progress)?;
    }

    // 2) 安装加载器
    match info.loader.as_str() {
        "" => {}
        "fabric" => {
            on_progress(&format!("安装 Fabric {}…", info.loader_version));
            crate::loader::install_fabric(
                game_dir,
                &info.mc_version,
                &info.loader_version,
                on_progress,
            )?;
        }
        "quilt" => {
            on_progress(&format!("安装 Quilt {}…", info.loader_version));
            crate::loader::install_quilt(
                game_dir,
                &info.mc_version,
                &info.loader_version,
                on_progress,
            )?;
        }
        "forge" => {
            on_progress(&format!("安装 Forge {}…", info.loader_version));
            crate::loader::install_forge(game_dir, &info.loader_version, on_progress)?;
        }
        "neoforge" => {
            return Err(
                "暂不支持 NeoForge 整合包（BigFish 还没有 NeoForge 安装能力），请用官方启动器或 Prism 导入".to_string(),
            );
        }
        other => return Err(format!("未知的加载器类型: {other}")),
    }

    // 3) 下载模组文件
    download_files(&manifest, game_dir, on_progress)?;

    // 4) 解压 overrides
    extract_overrides(path, game_dir, on_progress)?;

    on_progress(&format!("整合包「{}」导入完成", info.name));
    Ok(info)
}

## 0.4.0 — 2026-12-12

- **新增模组市场（Modrinth 集成）**：在「模组」页直接搜索 Modrinth 上的模组
  - 自动按当前选中的游戏版本 + 加载器（Fabric / Quilt / Forge / NeoForge）筛选
  - 显示模组图标、简介、下载量与标签，一键下载安装到 `mods/` 目录
  - 安装过程有实时进度日志
- **新增整合包一键导入**：支持 Modrinth 官方整合包格式（`.mrpack`）
  - 自动解析 `modrinth.index.json`，识别 Minecraft 版本、加载器与全部文件清单
  - 自动安装对应版本的 Fabric 加载器（Quilt / NeoForge 暂提示不支持）
  - 批量下载整合包内全部模组（带进度），并解压覆盖 `overrides/` 配置文件
  - 导入完成后版本列表直接出现可启动的整合包版本

### 构建

- 新增 `src/modrinth.rs`：Modrinth v2 API 客户端（搜索 / 版本查询 / 文件下载 / 依赖解析）
- 新增 `src/modpack.rs`：`.mrpack` 解析与导入引擎（Manifest 解析、加载器安装、批量下载、overrides 解压）
- 新增后端命令 `search_mods` / `get_mod_versions` / `install_mod` / `import_modpack`
- 前端新增「模组市场」与「整合包导入」两张卡片

## 0.3.0 — 2026-12-05

- **新外观：全平台「液态玻璃」窗口效果**（本次大版本核心）
  - **macOS 26+**：原生 Liquid Glass（系统级液态玻璃材质，带交互高光）
  - **macOS 10.14–25**：原生毛玻璃（NSVisualEffectView，HUD 深色质感）
  - **Windows 11**：Mica 云母；**Windows 10 1809+**：Acrylic 亚克力
  - **Linux / 旧系统**：CSS 渐变磨砂兜底，观感统一、不会黑屏
  - macOS 隐藏系统标题栏、红绿灯浮在自绘页头上；页头空白处可直接拖动窗口
  - 面板半透明 + 细高光 + 柔和阴影，窗口后面的桌面透过面板被系统真实模糊
- **修复 Quilt 加载器无法安装**：原来界面写着「手动填写版本号」却没有输入框，等于死路；现在和 Fabric 一样自动列出可用 Quilt Loader 版本（Quilt Meta v3），可直接点选安装
- 启动参数里的 `launcher_version` 改为跟随应用版本号（原来硬编码 0.1.0），并清理启动参数组装里一处无用变量

### 构建

- `src-tauri` 新增依赖 `window-vibrancy 0.8`（只在 macOS / Windows 目标引入）
- 新增 `src-tauri/src/glass.rs`：按平台依次尝试液态玻璃 → 毛玻璃 / Mica → Acrylic → Blur，逐级降级；结果通过新命令 `glass_kind` 告知前端
- 窗口配置：`transparent: true` + macOS `titleBarStyle: Overlay` / `hiddenTitle` / `trafficLightPosition`
- 前端：`<html data-glass>` 驱动「原生玻璃 / CSS 兜底」两套样式；页头使用 Tauri `data-tauri-drag-region` 拖动窗口
- 新增后端命令 `list_quilt_loaders`

## 0.2.4 — 2026-12-05

- **配置安全加固**（修复审查发现的高危问题）
  - 配置改为原子写入：先写 `config.json.tmp` 再 rename，避免写到一半崩溃/断电导致配置截断
  - 配置损坏不再静默重置：解析失败时自动备份为 `config.json.corrupt-<时间戳>` 并打印告警，用户设置不再无声丢失
- **前端 XSS 加固**：版本名、版本类型、加载器、游戏目录名/路径、Java 路径等用户可控数据渲染前统一 `escapeHtml` 转义（防止恶意目录名注入脚本）
- 修正 `extract_natives` 中未使用的 HTTP agent 死代码

### 构建

- `lib.rs` 配置层：`load_config` 损坏备份 + `save_config` 原子写

## 0.2.3 — 2026-11-29

- **皮肤站外置登录（Yggdrasil）**：支持 LittleSkin、红石皮肤站等基于 authlib-injector 的皮肤站
  - 只填域名即可自动识别 API 地址（读取 ALI 响应头，如 `littleskin.cn` → `https://littleskin.cn/api/yggdrasil`）
  - 内置 authlib-injector v1.2.8（341KB），启动游戏时自动释放并注入 `-javaagent`，无需另装
  - 登录后启动游戏自动使用皮肤站角色和皮肤；未登录时按原方式（微软 / 离线）启动
  - 启动优先级：皮肤站 > 微软正版 > 离线
- 设置页新增「🌐 皮肤站登录（外置登录）」卡片：服务器地址 / 邮箱 / 密码，登录状态与退出按钮
- 新增后端命令：`yggdrasil_resolve` / `yggdrasil_login` / `yggdrasil_state` / `yggdrasil_logout` / `launch_game_yggdrasil`

### 构建

- 新增 `src/yggdrasil.rs`（ALI 解析、Yggdrasil 登录/刷新、账号持久化到 `~/.bigfish/yggdrasil.json`、authlib-injector 释放）
- 新增 `assets/authlib-injector.jar`（v1.2.8，Apache-2.0 / GPL-3.0 双许可）
- `LaunchAuth` 增加 `api_root` 字段与 `LaunchAuth::yggdrasil()` 构造（user_type=`mojang`）
- `launch_version_with_auth` 在 main_class 前注入 `-javaagent:<jar>=<API地址>`

## Android v0.2.3 — 2026-11-27

- **模组管理界面**：列出当前版本 `mods` 文件夹里的全部模组（`.jar` / `.jar.disabled`），点击可停用/启用（重命名）、删除、打开文件夹
- **离线用户解锁功能**：没有微软账号也能用「安装 JAR」和「打开游戏文件夹」了（原来会被「需要正版账号」弹窗拦住）
- 主界面新增「模组管理」入口（原 WIKI 按钮位置）
- 版本号 0.2.3（versionCode 5）

### 构建

- 新增 `ui/fragments/BigFishModManagerFragment.java`（模组管理 Fragment）+ `ui/layout/fragment_bigfish_mod_manager.xml` / `item_bigfish_mod.xml`
- `patch-ui.py` 扩到 7 步：复制新 Fragment/布局 + MainMenuFragment 接入模组管理入口 + 去掉 `hasOnlineProfile` 对「安装 JAR / 打开文件夹」的限制

## Android v0.2.2 — 2026-11-27

- **横屏两栏布局**：左侧「已安装版本」列表（ListView，直接点击切换，当前版本高亮）+ 右侧功能面板，对齐桌面版布局
- 竖屏保持单列；手机横屏 / 平板自动切换两栏
- 版本号 0.2.2（versionCode 4）

### 构建

- 新增 `ui/layout-land/fragment_launcher.xml`（横屏两栏布局）
- `patch-ui.py` 增加 MainMenuFragment 版本列表绑定（ProfileAdapter + 点击切换）

## Android v0.2.1 — 2026-11-27

- **全新 BigFish 风格主界面**：深蓝星空渐变背景、BF logo 品牌区、圆角卡片按钮、绿色启动键（与桌面版视觉统一）
- **离线登录修复**：不再强制要求微软正版账号——`SelectAuthFragment` 放开本地登录按钮、`LocalLoginFragment` 去掉「没有微软账号就踢回主菜单」检查
- 版本号 0.2.1（versionCode 3）

### 构建

- 新增 `.github/android/ui/`（布局/颜色/星空背景/logo 资源）+ `.github/android/patch-ui.py`（构建时应用界面补丁）
- `brand.sh` 增加 [7/7] 界面补丁步骤

## Android v0.2.0 — 2026-11-27

安卓版新增内置 Vulkan 渲染支持。

### 新增

- 内置 Vulkan 渲染后端 ArtVK（MC 26.2+ 原生 Vulkan 渲染）：启动对应版本时自动注入到该版本的 mods 目录，无需手动下载
- 视频设置新增「Vulkan 渲染引擎」选项：自动（推荐，仅 26.2+ 启用）/ 强制开启（所有版本注入）/ 关闭（只用 OpenGL）
- 说明：Mojang 从 MC 26.4 起将 Vulkan 设为默认渲染后端（26.2 起可选），移动端依靠 ArtVK mod 启用原生 Vulkan

### 说明

- 仍基于 Amethyst-Android（LGPL-3.0），保留上游版权声明
- debug 签名 Beta 版，ArtVK 兼容性需真机验证

### 构建

- 通过 GitHub Actions 云端构建（`android.yml`），产物 `BigFish-android-debug.apk`（debug 签名）
- Release: https://github.com/bigfinlab/bigfish/releases/tag/android-v0.2.0

## Android v0.1.0 — 2026-11-22

首个安卓版（Beta）发布 —— 基于 Amethyst-Android（PojavLauncher 后继，LGPL-3.0）品牌化构建的完整 Minecraft Java 版启动器。

### 功能

- 完整启动 Minecraft Java 版（版本下载 / Forge / Fabric / Quilt 安装 / 微软与离线登录 / 触屏操作 / 内置 JRE）
- 应用名「大肥鱼」、黑白 BF 全套图标（mdpi ~ xxxhdpi，方形 + 圆形）
- 版本号 0.1.0（BigFish Android 首发版）
- 保留 Amethyst / PojavLauncher 上游版权声明（LGPL-3.0 要求）

### 构建

- 通过 GitHub Actions 云端构建（`android.yml`），产物 `BigFish-android-debug.apk`（160.7 MB，debug 签名）
- Release: https://github.com/bigfinlab/bigfish/releases/tag/android-v0.1.0

### 已知限制

- Beta 测试版（debug 签名），未在真机充分验证
- 独立 Amethyst 品牌化构建，不含桌面版 Tauri 界面

## 0.2.2 — 2026-11-21

Windows 安装包改为中文：安装向导界面为简体中文，文件名不再带 `en-US` 后缀。

### Windows 安装包

- MSI 安装程序语言设置为简体中文（zh-CN），安装向导全中文
- 文件名从 `BigFish_0.2.2_x64_en-US.msi` 变为 `BigFish_0.2.2_x64_zh-CN.msi`
- 其他平台（macOS / Linux）产物不变

## 0.2.1 — 2026-11-21

全新品牌标识：黑白配色，更简洁、更专业。

### 新 logo

- 应用图标（macOS icns / Windows ico / 通用 png）全部更新为新的黑白「BF」标识
- 启动器界面左上角标题栏 logo 同步更新（不再使用 emoji 🐟，改为官方 logo 图片）
- 说明：logo 从原先的卡通鲸鱼改为「BF」字母标——参考 PCL2、HMCL 等同类启动器，字母标识在不同尺寸下都更清晰、更易识别

### 其他

- 版本号 0.2.0 → 0.2.1

## 0.2.0 — 2026-11-21

加载器自动化：不用再手装 Forge / Fabric，模组也能在启动器里管理。

### 加载器自动安装

- **Fabric / Quilt**：走官方 Meta API 生成版本 JSON 并下载依赖库（纯 Rust，不需要 Java）
- **Forge**：下载官方 installer jar，用本机 Java 执行 headless 安装
- 缺原版时自动先下载原版，再装加载器
- 入口：版本详情页 →「🧩 安装加载器」

### 版本继承合并

- 新增 `resolve_version`：递归解析 `inheritsFrom`，合并父版本的 libraries / arguments / jar / assetIndex
- 修复 `build_classpath` 不认 maven 坐标格式的库（Fabric profile 没有 `downloads` 字段）
- 效果：Forge / Fabric / NeoForge 版本可以正确组装 classpath 并启动（实测 Fabric 0.20.1 + 1.20.1 进主菜单）

### 模组管理

- 入口：版本详情页 →「📦 模组」
- 解析 `fabric.mod.json`（Fabric / Quilt）、`META-INF/mods.toml`、`META-INF/neoforge.mods.toml`、`mcmod.info`（旧版 Forge）
- 显示名称、版本、加载器、大小、简介
- 启用 / 禁用（重命名 `.jar` ↔ `.jar.disabled`）、删除、打开 mods 目录

### 微软正版登录（协议层）

- 完整实现：设备码 OAuth → Xbox Live → XSTS → Minecraft → 玩家档案
- token 持久化在 `~/.bigfish/auth.json`，过期自动刷新
- 设置页新增「🎮 微软正版登录」，设备码直接显示在启动器里
- **需要 `client_id`**：个人 Microsoft 账号无法注册 Azure 应用，需要有 Azure 订阅 / 学校邮箱 / M365 开发者计划之一；没有时仍可正常离线登录

### 其他

- 配置新增 `auth_client_id` / `auth_username` 字段（旧配置自动兼容）
- 新增依赖 `zip`（读取模组 jar 元数据）

### 已知问题

- 微软登录缺 `client_id`，暂时只能用离线登录
- 整合包（Modpack）管理尚未实现
- 启动器自动更新尚未实现

## 0.1.0 — 2026-11-15

首个可用版本，核心链路「下载 → 安装 → 登录 → 启动 → 管理」全部打通。

### 启动

- 版本下载：官方清单 + BMCLAPI 镜像回退，libraries / assets / natives 全自动
- 离线登录：正版 UUID 算法（`MD5("OfflinePlayer:" + 名字)`）
- Forge 实例启动：解析 `arguments.jvm` / `arguments.game`，支持 BootstrapLauncher
- 修正 features 条件参数，不再误加 `--demo` 进试玩模式

### Java

- 按版本 JSON 的 `javaVersion` 自动匹配 Java（1.16 及更早 → 8，1.17~1.20.4 → 17，1.20.5+ → 21）
- 扫描系统 / Homebrew / BigFish 三处 Java 安装
- 缺失时从 Adoptium 一键下载 JRE（实测 Java 8：42MB / 16 秒）

### 界面

- 左栏改为「已安装版本」，标 `local` + 加载器（forge / fabric / neoforge / vanilla）
- 下载页：搜索 + 全部 / 远古版 / 正式版 / 快照版分类，行内进度条
- 版本管理：批量勾选、导出（支持符号链接）、两步确认删除
- 内存分配滑块，自动检测物理内存并给推荐值
- 暗色主题，macOS 原生 .app 打包（双击启动）

### 存档

- NBT 解析 `level.dat`
- 扫描官方 / HMCL / PCL2 目录，一键导入存档

### 已知问题

- 仅支持离线登录，正版账号登录尚未实现
- 只能在 macOS 上运行，Windows / Linux 未验证
- 启动器自身不会自动更新

## 说明

本项目是非官方 Minecraft 启动器，不包含、也不分发任何游戏文件。
使用需要你自己拥有正版的 Minecraft: Java Edition。

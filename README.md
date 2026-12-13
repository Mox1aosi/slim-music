# SlimMusic

自用的精简音乐播放器：**本地音乐 + 网易云（每日推荐 / 搜索 / 我的歌单）**。
Tauri 2 + Rust + Vue 3，支持 **macOS、Windows、Android** 三端（Windows 构建已实测；Android 工程已同步，当前版本未生成 APK）。没有 Node 侧车，也不打包 NeteaseCloudMusicApi，网易云接口直接在 Rust 里调用。

> 作者：[Yuhua Zhang](https://github.com/Delture)（Delture）。本项目在 **Grok Bot** 辅助下开发完成。

## 最近更新（0.1.4）

- 新增单实例运行：重复点击桌面或开始菜单快捷方式时，不再启动第二个后台进程，而是恢复、显示并聚焦已经打开的 SlimMusic 窗口。
- Windows、macOS 均启用单实例保护；隐藏到托盘或最小化后，再次从快捷方式打开也会回到原窗口。

### 0.1.3

- 修复桌面侧栏收起 / 展开时，导航文字、分组标题和歌单列表瞬间跳位的问题。
- 侧栏宽度、品牌文字、导航标签和歌单列表改为同一套缓动同步过渡，连续快速切换也保持顺滑。

### 0.1.2

- 沉浸模式改为真全屏；自动读取 Windows 当前桌面壁纸，叠加磨砂玻璃层作为歌词背景，壁纸不可用时回退封面背景。
- 沉浸模式提供 5 套视觉主题：磨砂、极光、极简、卡片、霓虹；主题与歌词形式都会记忆。
- 歌词形式不再只有滚动：新增聚焦、逐句、双行、流光、影院、波浪，以及逐字打字、逐词弹入、RGB 故障三种文字出现动画。
- 修复沉浸模式快捷键失效；`空格` 播放暂停、`←/→` 快退快进、`↑/↓` 音量、`Esc` 退出。
- 全新黑白扁平 logo；全局主色改为单色体系，顶栏移除 SVIP 标识。
- 侧栏、内容区、播放条改为一体化磨砂布局；歌词页整页（含底部进度条）统一磨砂；桌面侧栏支持收起，并记忆收起状态。
- 个人主页歌单支持「大图网格 / 单行列表」切换；启动页、每日推荐和歌单加载增加骨架/加载设计。
- 接入 GitHub Releases 自动更新：启动后台静默检查，设置页可手动检查；0.1.2 需要手动安装一次，从后续版本开始自动升级。

## 功能

| 页面 | 说明 |
|---|---|
| 每日推荐 | 需要登录 |
| 搜索 | 单曲搜索，可加载更多 |
| 播放页 | 点底部封面进入：从下往上滑出、盖住顶栏和侧边栏，左边黑胶唱片 + 唱臂（播放时唱片转、唱臂落下），右边歌词（含翻译、点击跳转），顶部显示专辑 / 歌手 / 来源；点「沉浸」或按 `F` 进入全屏歌词舞台 |
| 个人主页 | 参考网易云个人页：大图背景 + 大头像 + 等级 + 云龄/听歌时长；三个页签「音乐 / 关注 / 粉丝」。音乐页歌单支持大图网格 / 单行列表切换（创建 / 收藏，可展开听、可一键播放）；关注页把歌手和普通用户分两栏；点任意条目可进对方主页，歌手主页有「单曲 / 专辑」两页 |
| 本地音乐 | 扫描设置里的文件夹（mp3/flac/m4a/aac/wav/ogg/opus/aiff/ape/wma/wv），lofty 读标签，同名 .lrc 作歌词，可筛选 |
| 播放列表 | 本机 Walkman 式列表，可混本地+网易云；与播放队列独立；JSON 持久化 |
| 正在播放 | 当前播放队列 |
| 顶栏 | 常驻自绘标题栏：黑白 logo、侧栏收起按钮、全局搜索（回车跳到搜索页）、个人主页入口、私信入口、最小化/最大化/关闭（关闭仍是隐藏到托盘） |
| 设置 | 扫码登录 / 退出、网易云音质（standard / higher / exhigh / lossless / hires）、本地文件夹、歌单/音频缓存、手动检查更新 |

- **红心 / 取消喜欢**、**取消收藏歌单**、**删除自建歌单**
- **播放页**：点底部栏封面进入，左侧大封面 + 右侧滚动歌词（含翻译，歌词有磁盘缓存）
- **沉浸模式**：桌面壁纸磨砂 / 极光 / 极简 / 卡片 / 霓虹主题；滚动、聚焦、逐句、双行、流光、影院、波浪、打字、逐词、故障歌词形式；空格播放/暂停，方向键快进/快退/调音量，`Esc` 退出
- **自动更新**：启动后静默检查 GitHub Releases，发现新版本自动下载安装并重启；设置页可手动检查
- **记忆**：音量、随机、循环模式持久化；启动时恢复上次队列和进度（保持暂停）
- **缓存**：歌单元数据 + 音频磁盘缓存（LRU），设置里可调
- **关窗不停播**：点红灯隐藏窗口，托盘/菜单栏继续；托盘右键：显示、播放/暂停、上下首、退出。macOS 菜单栏可显示当前歌词
- **Android**：后台播放、通知栏/锁屏媒体控制、耳机按键、读取系统媒体库中的本地音乐、手机专用布局、登录二维码可保存到相册或直接在网易云音乐中打开
- 进度条用 rAF 写 DOM，拖动时不跟 timeupdate 抢

播放规则：**双击行**、**单击序号 ▶ 或封面**、右键 **「从这首开始播放」**，都会把当前整张列表设为播放队列，从该曲开始往后播。
右键「添加到播放队列末尾」可以把本地和网易云歌曲混在一个队列里。
支持上一首 / 下一首 / 进度拖动 / 音量 / 随机 / 循环（列表、单曲）。每首歌在列表和播放条上都带「本地 / 网易云」来源标记。

## 下载 / 安装

到 [GitHub Releases](https://github.com/Mox1aosi/slim-music/releases) 下载对应安装包：

- **macOS**（Apple Silicon）：`.dmg`。应用未签名，首次打开请在「应用程序」里右键 →「打开」，或执行 `xattr -cr /Applications/SlimMusic.app`
- **Windows**（x64）：`-setup.exe`。若出现 SmartScreen 提示，点「更多信息」→「仍要运行」
- **Android**（arm64）：`.apk`。当前 0.1.4 未生成 APK，源码和 Android 工程版本已同步；安装时需允许「安装未知来源应用」

## 开发与构建

### 准备环境

**macOS**
```bash
xcode-select --install
curl https://sh.rustup.rs -sSf | sh      # Rust
brew install node                        # Node 20+
```

**Windows**
- 安装 [Visual Studio Build Tools](https://visualstudio.microsoft.com/visual-cpp-build-tools/)，勾选「使用 C++ 的桌面开发」
- 安装 [Rust](https://rustup.rs/)（msvc 工具链）和 Node 20+
- WebView2：Windows 10/11 一般已自带

### 运行
```bash
npm install
npm run tauri dev        # 开发模式（Vite 热更新 + Rust）
npm run tauri build      # 打包：macOS 生成 .app/.dmg，Windows 生成 NSIS 安装包
```
Android 打包（需 Android SDK/NDK，并先 `npx tauri android init`）：`npx tauri android build --apk`

其他命令：`npm run typecheck`（前端类型检查）；`cd src-tauri && cargo check`；`cargo test -- --ignored`（联网冒烟测试：匿名搜索 + 获取二维码 key）。

数据保存在系统应用数据目录（identifier `dev.slimmusic.app`）：
- `settings.json`：音质、文件夹、音量、缓存设置
- `cookie.txt`：网易云登录 cookie，明文保存，仅限自用

## 架构

```
src/                      前端 (Vue 3 + TS，无路由/状态库)
  App.vue                 侧边栏 + 页面注册表（增删页面只改这里）
  lib/types.ts            Track / Playlist / Settings 类型（与 Rust model.rs 对应）
  lib/api.ts              所有 invoke 调用
  lib/player.ts           播放器：单个 <audio> + 队列/顺序/随机/循环
  lib/session.ts          登录态、设置
  lib/palette.ts          沉浸模式封面取色与回退配色
  lib/wallpaper.ts        读取 Windows 桌面壁纸（本地处理，不上传）
  lib/nav.ts              侧栏当前页 + 顶栏搜索关键词（模块级状态）
  lib/updater.ts          检查/下载 GitHub Releases 更新
  components/TopBar.vue   常驻顶栏（自绘标题栏：logo / 搜索 / 个人入口 / 窗口按钮）
  components/BrandMark.vue 黑白扁平品牌标
  components/Icon.vue     线性图标（lucide-vue-next，统一描边）
  components/ImmersivePlayer.vue 沉浸播放舞台（全屏歌词 / 取色背景 / 悬浮控制条）
  components/TrackList.vue  通用歌曲列表（播放入口、右键菜单）
  components/PlayerBar.vue  底部播放条
  views/*.vue             页面视图 + 播放页 + 歌手页（ArtistPane）；歌单在个人主页查看
src-tauri/src/
  lib.rs                  #[tauri::command] 注册、AppState（cookie、设置）
  ncm.rs                  网易云接口（基于 ncm-api-rs）→ 统一 Track
  local.rs                本地扫描（walkdir + lofty）
  settings.rs             设置 / cookie 的 JSON 持久化
  model.rs                Track { source: Local | Netease, ... }
  wallpaper.rs            Windows 壁纸路径读取、缩放与 JPEG data URL 转换
```

- 本地歌曲：`convertFileSrc(path)` 走 Tauri asset 协议，交给 `<audio>` 播放。`tauri.conf.json` 里 assetProtocol 的 scope 是 `**`，自用够了，想收紧可以改成你的音乐目录。
- 网易云歌曲：播放时才调用 `song_url`，按设置里的音质取直链；取不到（无版权 / 需要 VIP）就自动跳过。
- 用到的网易云接口（ncm-api-rs 方法）：`login_qr_key`、`login_qr_check`、`user_account`、`recommend_songs`、`cloudsearch`、`user_playlist`、`playlist_track_all`、`song_url_v1`。

## TODO

已完成：扫码登录、每日推荐、搜索、我的歌单（取消收藏 / 删除自建）、红心、本地扫描（mp3/flac/m4a/aac/wav/ogg/opus/aiff/aif/ape/wma/wv）+ 同名 .lrc、本机播放列表 +「正在播放」、从某首开始播放、播放页歌词 + 翻译 + 歌词缓存、沉浸式播放（壁纸磨砂 / 多主题 / 多歌词形式 / 文字动画）、托盘与右键菜单、关窗不停播、歌单/音频磁盘缓存（可在设置中调整）、音量/随机/循环持久化、恢复上次队列和进度（恢复后保持暂停）、封面/歌曲地址 https 修正、自绘进度条/音量条、黑白扁平应用图标、Windows 实测、Android 版（后台播放 / 通知栏与锁屏控制 / 耳机按键）、个人主页（歌单网格/列表 + 关注/粉丝/听歌时长/等级，歌手与用户分栏，可在站内浏览别人和歌手的主页：歌手页有单曲与专辑）、GitHub Releases 自动更新。

- [ ] wma 等格式可扫描，但 WebView 未必能解码播放
- [ ] 本地歌曲内嵌封面
- [ ] 歌曲地址过期后的重取；列表循环空播上限
- [ ] 解灰（可参考 Yokaze unm；GPL-3.0）
- [ ] 浏览并收藏别人的歌单

## 许可

本项目代码：MIT。
依赖 `ncm-api-rs` 0.1.0（crates.io，WTFPL），作者 SPlayer-Dev，移植自 NeteaseCloudMusicApiEnhanced。
沉浸模式的视觉概念参考了 [Folia](https://github.com/chthollyphile/folia-major)（AGPL-3.0）；本项目未复制其源代码，按 MIT 独立实现。
本项目没有复制 Yokaze 的代码。仅供学习自用，与网易云音乐官方无关。

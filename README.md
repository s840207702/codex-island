<div align="center">

<img src="src-tauri/icons/app-icon.png" width="104" alt="Codex Island 的图标">

# Codex Island

**把 Codex 周额度放在桌面顶部。**

直接用本机已经登录的 Codex，不用再登录一次。<br>
平时是屏幕顶上的一颗小胶囊，鼠标移上去就展开套餐、剩余额度和重置时间。

<sub>Windows · macOS · Linux　·　Tauri 2 + Rust + React　·　MIT 开源</sub>

[下载](https://github.com/s840207702/codex-island/releases/latest) · [能做什么](#能做什么) · [怎么用](#怎么用) · [工作方式](#工作方式) · [自己编译](#自己编译)

<br>

<img src="docs/screenshots/codex-island-capsule-rounded.png" width="236" alt="收起时：顶部胶囊显示剩余 68%、5 天 21 小时后重置">

<br>
<br>

<img src="docs/screenshots/codex-island-dashboard-rounded.png" width="520" alt="展开后：本周剩余 68%，以及重置时间">

</div>

## 能做什么

| 功能 | 说明 |
| :--- | :--- |
| **顶部胶囊** | 剩余额度和倒计时常驻屏幕顶部中间，鼠标移入展开、移开收起 |
| **认准周额度** | 从服务端给的额度窗口里挑周期最长的那个，不会把 7 天额度标成短周期额度 |
| **快用完会提醒** | 颜色随余量变化，额度低时给一个克制但明确的提醒 |
| **摆得顺手** | 可以锁定常驻、拖到别的位置、调窗口透明度，也有全屏沉浸状态 |
| **系统里的小事** | 托盘菜单、开机启动、立即刷新、切换语言 |
| **登录信息不外传** | 登录令牌只在 Rust 后端的内存里用来请求，不交给界面，也不交给第三方 |

## 下载

到[发布页](https://github.com/s840207702/codex-island/releases/latest)按电脑选一个：

| 你的电脑 | 下载哪个 |
| :--- | :--- |
| Windows x64 | 名字带 `x64-setup.exe` 的安装程序 |
| Mac（M 系列和 Intel 都能用） | 名字带 `universal.dmg` 的 |
| Linux x64 | `AppImage` 或 `deb` |

Mac 版只做了 ad-hoc 签名，没有经过苹果公证。第一次打开被拦住时，到“系统设置 → 隐私与安全性”里手动允许。

## 怎么用

先在本机登录过 Codex（也就是有 `~/.codex/auth.json` 这个文件），然后打开 Codex Island：它会出现在当前显示器的顶部中间。鼠标移到胶囊上展开详情；托盘菜单里可以显示、刷新、开机启动、切换语言和退出。

> [!NOTE]
> Codex Island 只是把 OpenAI 服务端返回的额度显示出来，不会绕过或修改平台限额。服务端同步有延迟时，界面显示的是当时能读到的数据。

### 额度怎么算

现在 OpenAI 的额度接口只返回周额度。Codex Island 会在返回的窗口里挑周期最长的那个当作周额度，所以不会把 7 天额度误标成以前的 5 小时额度。如果以后又有了短周期窗口，项目里还留着同时显示两种额度的实现，可以直接恢复。

## 工作方式

```text
本机 ~/.codex/auth.json → Tauri / Rust 后端 → OpenAI 额度接口 → React 动态岛界面
```

| 部分 | 负责什么 |
| :--- | :--- |
| React / TypeScript | 胶囊、详情面板、交互状态和多语言文案 |
| Tauri / Rust | 读登录信息、请求额度、原生窗口和系统托盘 |
| OpenAI 额度接口 | 套餐、额度窗口和重置时间的来源 |

**隐私**：`~/.codex/auth.json` 只由本地的 Rust 后端读取。访问令牌不会进到 React 的状态里，不会写进项目配置，除了 `chatgpt.com` 也不会发给任何服务。

## 自己编译

需要 Node.js 20 或更新、Rust stable；Windows 10 / 11 要有 WebView2，Mac 要 macOS 11 或更新。

开发时运行：

```powershell
pnpm install --frozen-lockfile
pnpm tauri dev
```

<details>
<summary><b>打安装包</b></summary>
<br>

Windows：

```powershell
npm run tauri build
```

装好的包在 `src-tauri/target/release/bundle/nsis/`。

Mac：

```bash
pnpm install --frozen-lockfile
pnpm tauri:mac
```

M 系列和 Intel 通用的 Universal 2 安装包：

```bash
pnpm tauri:mac:universal
```

Mac 的环境、签名和公证见 [docs/macos-build.md](docs/macos-build.md)。

</details>

<details>
<summary><b>用 GitHub Actions 发版</b></summary>
<br>

仓库里自带跨平台发布工作流：

- 在 Actions 里手动运行“跨平台构建与发布”，可以只验证 Windows、macOS、Linux 三个安装包，不会创建公开 Release。
- 推送 `v*` 标签后，三个系统各自在 GitHub 的云端原生环境里构建。
- 三个平台都成功后，安装包自动放进同一个 GitHub Release。

构建逻辑都在本仓库的 `.github/workflows` 里，不依赖任何外部私有工作流。

</details>

<details>
<summary><b>代码怎么分的</b></summary>
<br>

```text
codex-island/
├─ src/                    # React 界面与交互
├─ src-tauri/src/lib.rs    # 额度接口与桌面能力
├─ src-tauri/icons/        # 应用与托盘图标
├─ docs/                   # 平台构建说明
└─ _codex/                 # 项目上下文与维护决策
```

技术栈：Tauri 2 · Rust · React 18 · TypeScript · Vite

</details>

## 反馈

显示不对、额度字段变了、某个系统上用不了，都欢迎到 [Issues](https://github.com/s840207702/codex-island/issues) 说一声，附上系统版本和复现步骤。

## 许可证

[MIT](LICENSE) © 2026 非哥

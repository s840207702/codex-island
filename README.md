<div align="center">
  <img src="docs/screenshots/codex-island-dashboard.jpg" alt="Codex Island 真实运行界面" width="620" />

  <p><strong>把 Codex 与 Claude Code 额度放在桌面最顺手的位置。</strong></p>
  <p>复用本机登录态，无需重复登录；轻触胶囊即可切换查看套餐、剩余额度与重置时间。</p>

  <p>
    <a href="https://github.com/s840207702/codex-island/releases/latest">下载最新版</a> ·
    <a href="#快速开始">快速开始</a> ·
    <a href="#产品能力">产品能力</a> ·
    <a href="#工作方式">工作方式</a> ·
    <a href="#构建">构建</a>
  </p>
</div>

## 产品能力

| | 能力 | 体验 |
| --- | --- | --- |
| **01** | 桌面额度悬浮窗 | Codex 与流量余量常驻桌面右下角，启动后仍可自由拖动 |
| **02** | 双平台额度 | 同时读取 Codex 周额度，以及 Claude Code 的 5 小时、全局周额度与 Fable 5 专属周额度 |
| **03** | 渐进式提醒 | 额度颜色随余量变化；低额度时提供克制但明确的视觉提醒 |
| **04** | 创作流交互 | 支持锁定常驻、拖动定位、窗口透明度与全屏沉浸状态 |
| **05** | 系统级能力 | 系统托盘、开机启动、立即刷新和多语言切换 |
| **06** | 本地优先 | 登录令牌只在 Rust 后端内存中参与请求，不交给前端或第三方 |

## 快速开始

### 下载预编译版

- [Windows x64（NSIS 安装程序）](https://github.com/s840207702/codex-island/releases/latest)
- [macOS Universal 2（Apple Silicon + Intel）](https://github.com/s840207702/codex-island/releases/latest)
- [Linux x64（AppImage / deb）](https://github.com/s840207702/codex-island/releases/latest)

当前 macOS Release 使用 ad-hoc 签名，尚未经过 Apple Developer ID 公证。首次运行若被 Gatekeeper 拦截，请前往“系统设置 → 隐私与安全性”手动允许。

### 运行要求

- 已在本机登录 Codex 和/或 Claude Code（至少登录一个即可）
- Node.js 20+
- Rust stable
- Windows 10/11（WebView2）或 macOS 11+

### 启动开发版

```powershell
pnpm install --frozen-lockfile
pnpm tauri dev
```

启动后，Codex Island 默认出现在主显示器工作区右下角，并避开任务栏；本次运行中仍可自由拖动。托盘菜单提供显示、刷新、开机启动、语言切换和退出操作。

> [!NOTE]
> Codex Island 读取 OpenAI 与 Anthropic 服务端返回的额度状态，不会绕过或修改平台限额。服务端存在同步延迟时，界面会展示当时可读取的数据。

## 当前额度策略

当前 OpenAI 额度接口响应中只包含周额度窗口。Codex Island 会从服务端返回的可用窗口中选择周期最长者作为周额度，因此不会把 7 天额度误标成原来的 5 小时额度。

Claude Code 使用订阅登录时显示 5 小时、全局周额度，以及服务端返回的模型专属周额度（例如 Fable 5）；API Key 计费模式没有同类订阅额度窗口。两个平台独立同步，其中一个未登录或暂时失败不会影响另一个。

## 工作方式

```mermaid
flowchart LR
    A["本机 ~/.codex/auth.json"] --> B["Tauri / Rust 后端"]
    E["Claude Code 本机凭据"] --> B
    B --> C["OpenAI usage 接口"]
    B --> F["Anthropic usage 接口"]
    C --> B
    F --> B
    B --> D["React 动态岛界面"]
```

| 模块 | 边界 |
| --- | --- |
| React / TypeScript | 胶囊、详情面板、交互状态与多语言文案 |
| Tauri / Rust | 登录态读取、额度请求、原生窗口与系统托盘 |
| OpenAI / Anthropic usage | 套餐、额度窗口和重置时间的数据来源 |

### 隐私边界

Codex 与 Claude Code 的本机凭据只由 Rust 后端读取。访问令牌不会进入 React 状态或写入项目配置，只会发送给各自对应的 OpenAI / Anthropic 服务。

## 构建

### Windows

```powershell
npm run tauri build
```

构建产物位于 `src-tauri/target/release/bundle/nsis/`。

### macOS

```bash
pnpm install --frozen-lockfile
pnpm tauri:mac
```

同时支持 Apple Silicon 与 Intel Mac 的 Universal 2 安装包：

```bash
pnpm tauri:mac:universal
```

macOS 的环境、签名与公证说明见 [docs/macos-build.md](docs/macos-build.md)。

### GitHub Actions 自动发布

仓库已内置跨平台发布工作流：

- 在 Actions 中手动运行“跨平台构建与发布”，可以按需验证 Windows、macOS、Linux 安装包，不会创建公开 Release。
- 推送 `v*` 标签后，三个系统会在各自的 GitHub 云端原生环境中构建。
- 所有平台成功后，安装包会自动进入同一个 GitHub Release。

三平台构建逻辑直接维护在本仓库的 `.github/workflows` 中，公开项目不依赖外部私有工作流即可独立完成发布。

## 项目结构

```text
codex-island/
├─ src/                    # React 界面与交互
├─ src-tauri/src/lib.rs    # 额度接口与桌面能力
├─ src-tauri/icons/        # 应用与托盘图标
├─ docs/                   # 平台构建说明
└─ _codex/                 # 项目上下文与维护决策
```

技术栈：`Tauri 2` · `Rust` · `React 18` · `TypeScript` · `Vite`

## 反馈

发现显示异常、额度字段变化或平台兼容问题，可以通过 [GitHub Issues](https://github.com/s840207702/codex-island/issues) 提交反馈，并附上系统版本和可复现步骤。

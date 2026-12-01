# Windows 编译与打包

需要 Windows x64、PowerShell 7、Node.js 22、Rust 1.88、Visual Studio 2022 C++ 构建工具与 Windows SDK。

| 模式 | 命令 | 默认产物 |
|---|---|---|
| Dev | `./scripts/build.ps1 -Mode Dev` | `target/debug/bax-app.exe` |
| Portable | `./scripts/build.ps1 -Mode Portable` | `target/release/bundle/portable/BAX_<版本>_x64-portable.zip` |
| Installer | `./scripts/build.ps1 -Mode Installer` | `target/release/bundle/nsis/BAX_<版本>_x64-setup.exe` |

默认构建 Dev。独立 Debug 程序内置前端，复制时请一并复制同目录的 `bax-game-watch.exe`。可用 `CARGO_TARGET_DIR` 指定构建目录。脚本默认执行 `npm ci`，依赖与锁文件一致时可加 `-SkipNpmInstall`。

`scripts/build-installer.ps1` 也可构建安装包。签名发布使用 `-Mode Installer -SignUpdate`，详见[发布指南](releases.md)。

## Portable 使用方法

ZIP 内有一层版本目录，包含 `bax-app.exe`、`bax-game-watch.exe`、`start.cmd`、使用说明和许可证。解压到可写目录后，通过 **start.cmd** 启动，BAX 的数据库、设置和诊断日志写入启动器旁边的 `data/`。支持从其他工作目录启动，也支持包含空格、中文的解压路径。

直接双击 EXE 仍使用 `BAX_DATA_DIR` 或默认 `%LOCALAPPDATA%\BAX`。ZIP 不包含已有用户数据；更新时退出 BAX，保留旧 `data/` 并复制到新版本目录。构建仅打包程序与资源，不扫描或覆盖用户解压后的目录。

目标电脑需要已安装 WebView2 Runtime，便携包不会自动补装；WebView2 自身缓存不保证随 `data/` 搬迁。便携版与安装版共用应用身份，切换前退出已运行的 BAX。

## 热更新开发

Dev 构建是独立 Debug EXE；需要前端热更新时仍使用 Tauri 开发服务器：

交付可直接双击的 Debug 版必须使用 `scripts/build.ps1 -Mode Dev`，它通过 `tauri build --debug` 构建前端并启用内置资源协议。直接执行 `cargo build -p bax-app` 生成的程序仍使用 `devUrl`（`http://localhost:1420`），关闭 Vite 后就会连接失败；即使此前执行过 `npm run build`，也不能据此作为独立版本交付。同一输出目录里的 `cargo build` / `tauri dev` 会覆盖独立 Debug EXE，交付前应重新运行统一脚本。

```powershell
$env:CARGO_TARGET_DIR = "$PWD/target/editions/lite"
npx tauri dev

# Full 先准备原生 OCR，再启动：
$env:CARGO_TARGET_DIR = "$PWD/target"
npx tauri dev --features ocr --config src-tauri/tauri.ocr.conf.json
```

普通 Tauri build 默认是 Lite。手动构建 Full 必须同时传 `--features ocr --config src-tauri/tauri.ocr.conf.json`。开发模式优先读取输出目录的资源，缺少时回退到源码目录 `.local/ocr-dist/bax-ocr`；Release 只读取 EXE 旁边的安装资源。

## 数据与支持范围

用户数据继续使用 `%LOCALAPPDATA%\BAX`，也支持 `BAX_DATA_DIR`。已有 v5 直接打开；v4 自动备份并升级。两版保持相同的产品名 BAX 和应用标识，覆盖安装切换，共用原有记录和设置，不支持并行运行。旧安装目录可能保留 OCR 文件，但 Lite 没有 OCR 工作进程代码，旧开关不能启用它；两版安装包本身的资源分别核查。

OCR 仅在 Broken Arrow 窗口可见且未最小化、日志显示赛前连接正常且正式名单未知时采集。布局是约 16:9 的双侧五行卡片；不覆盖其他等候大厅布局或超宽屏。最低接受 1280×720，低分辨率可能只识别部分卡片；不确定的名字或等级会被拒绝，日志 ID 到达后替换候选。字体中的缺字方框、同形异码字符无法仅凭截图确定账号。

OCR 无网络请求和模型下载路径。玩家资料与战报的数据源查询仍需联网。安装器若发现 WebView2 缺失，会联网补装。

## 验证

```powershell
cargo test --workspace
cargo test --workspace --features bax-app/ocr
cargo clippy --workspace --all-targets -- -D warnings
cargo clippy --workspace --all-targets --features bax-app/ocr -- -D warnings
npm run test:ui
& .local/ocr-dist/bax-ocr/bax-ocr.exe --unit-test
& .local/ocr-dist/bax-ocr/bax-ocr.exe .local/ocr-dist/bax-ocr/models --self-test
```

图片回归是开发验证，不属于安装依赖。需要 Python、Pillow，以及 Windows 微软雅黑和 Arial 字体：

```powershell
python scripts/test-ocr-native.py
python scripts/test-ocr-native.py --screenshot 'C:/path/to/screenshot.png'
```

虚构四语卡片、空白、单侧、缺少黄色等级标签、不支持比例、模型缺失进行断言；可选真实截图测量四档分辨率，每档预热后 10 次采样。真实昵称和截图仅保存在 `.local/native-validation`。这不替代真实俄日文截图、多布局和游戏帧时间验收。

# 2026-12-08 · 未发布代码验收

基线为 v0.6.3；验收内容含回放标签配色、历史空军预测、Windows 窗口修复和每 45 分钟战损雷达。版本号维持 0.6.3。以下是 Windows 上的源码检查，签名安装包与自动更新留到正式发布流程验证。

| 检查 | 结果 |
| --- | --- |
| `cargo fmt --all --check`、`git diff --check` | 通过 |
| `cargo test --workspace --locked --features bax-app/installed-updater` | 406 项通过，4 项按配置忽略（需要本机归档或录制帧）。包括独立临时库升级、战报分数回填、替换战报后的重算，以及私有桌面的悬浮窗焦点与穿透回归。 |
| `cargo clippy --workspace --all-targets --locked --features bax-app/installed-updater -- -D warnings` | 通过 |
| `npm run test:ui` | 原工作区 138 项通过。三个回放 SSR 测试已关闭文件监听与 WebSocket，沿用原有断言。 |
| `npm run build` | Vue 类型检查和 Vite 生产构建通过；回放分块触发 800 kB 体积提示。空军挂载的产物只含引用的图集。 |
| `cargo check -p bax-app --tests --locked --features installed-updater,legacy-window-capture` | 可选采集配置编译通过；常规安装配置仍关闭采集。 |

工具链：Rust 1.88.0、Node 22.16.0。窗口测试使用私有 Windows 桌面；迁移测试使用临时数据库。真实对局中的偶发卡死及输入法反馈仍按[实机对照步骤](desktop-startup-and-capture.md)跟踪。

## 0.6.4 最终候选

补充提交 `632523d` 将击毁与生存两轴限定为至少 15 分钟的排位，回归样本覆盖 899 秒与 900 秒。所有版本字段同步至 0.6.4 后重跑：Rust 406 项通过、4 项按配置忽略；前端 139 项通过；格式、严格 Clippy、类型检查及前端生产构建均通过。

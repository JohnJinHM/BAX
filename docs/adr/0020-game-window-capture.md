# ADR-0020：通过 Windows 合成器读取游戏计分栏

- 日期：2026-12-08
- 状态：已采纳；仅供启用 `legacy-window-capture` 的构建使用，常规构建暂停画面采集。

[兼容性反馈 #16](https://github.com/JohnJinHM/BAX/issues/16) 描述了入局后偶发卡死。旧采集路径用 [PrintWindow](https://learn.microsoft.com/en-us/windows/win32/api/winuser/nf-winuser-printwindow) 同步请求游戏绘制；调用返回后退避，仍会发出第一次请求。

战况线程改用 [Windows.Graphics.Capture](https://learn.microsoft.com/en-us/windows/apps/develop/media-authoring-processing/screen-capture) 接收指定游戏窗口的帧，通过 D3D11 只读回 OCR 需要的客户区行。沿用游戏进程之外的采集方式；保留系统采集指示边框。切出游戏、离开对局或关闭采集时释放会话。系统不支持窗口采集或设备出错时保留日志功能，不回退到同步绘制，也不采集整张桌面。

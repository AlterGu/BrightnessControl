# BrightnessControl Rust 实现

本目录包含 Windows x64 GDI 版本的全部 Rust 源码、图标资源和 Cargo 配置。

## 构建

从项目根目录运行：

```powershell
.\scripts\build-rust.ps1
```

脚本会自动寻找 `KTC_RUST_ROOT`、本机便携工具链或 PATH 中的 Rust/MinGW，然后：

1. 使用 `windres` 编译 `rust\assets\app.rc` 和 `rust\assets\app.ico`；
2. 使用 `--release --locked --target x86_64-pc-windows-gnu` 构建；
3. 启用 `opt-level = "z"`、fat LTO、单 codegen unit、strip symbols 和 `panic = "abort"`；
4. 将结果复制到 `artifacts\rust-gdi\BrightnessControl-GDI.exe`。

项目没有第三方 Cargo 依赖。构建脚本只会在当前 PowerShell 进程中设置 `CARGO_HOME`、`RUSTUP_HOME` 和 `PATH`，不会修改系统环境变量。

运行测试：

```powershell
Push-Location rust
cargo test --target x86_64-pc-windows-gnu
Pop-Location
```

## 模块

- `src/main.rs`：托盘图标、右键菜单、窗口消息、快捷键、单实例和亮度工作线程。
- `src/gdi.rs`：32 位自顶向下 DIB、Rust 圆角/滑块绘制、GDI 文字和 `BitBlt` 输出。
- `src/display_name.rs`：通过 `GetMonitorInfoW`、`QueryDisplayConfig` 和 `DisplayConfigGetDeviceInfo` 读取主显示器型号。
- `src/cpu_policy.rs`：尝试为进程启用 Windows EcoQoS（效率模式）；识别 Windows CPU Set 效率等级，将大小核机器的进程和主线程指定到更节能的低 `EfficiencyClass` 核心，并设为 `IDLE_PRIORITY_CLASS`。
- `src/monitor.rs`：运行时加载 `dxva2.dll`，调用亮度 API，失败时回退到 VCP `0x10`。
- `src/win32.rs`：Win32 API 声明和辅助函数。

## 运行机制

- 程序启动后创建托盘图标，主窗口和托盘面板保持隐藏。
- 单击托盘图标时，在任务栏工作区上方显示亮度面板；面板失焦或点击其他位置后隐藏。
- 亮度请求由独立工作线程串行处理，连续快捷键和拖动操作会合并。
- 显示器名称只在连接、重新检测、显示配置变化或唤醒时查询；查询失败不会阻止亮度控制。
- 渲染资源只在窗口实际绘制时创建，隐藏或最小化后释放。
- 工作集在冷启动空闲和窗口隐藏后执行一次裁剪，不运行定时裁剪任务。
- 启动时尝试通过 `SetProcessInformation(ProcessPowerThrottling)` 开启 EcoQoS（Windows 效率模式），只控制 `EXECUTION_SPEED` 节能策略；API 不存在或系统拒绝时不影响启动。EcoQoS 在所有 CPU 拓扑上尝试启用。
- 异构 CPU 上，进程默认 CPU Set 和启动线程选择更节能的低 `EfficiencyClass` 核心，后续创建的线程继承进程默认 CPU Set；进程优先级设为最低的 `IDLE_PRIORITY_CLASS`。同构 CPU 不修改亲和性或优先级。CPU Set 与系统电源管理兼容；核心被系统停放或独占分配时，Windows 仍可将线程安排到其他核心。所需 Windows API 不可用时自动保持默认行为。
- 已在 Intel Core i5-14490F 上验证：系统返回效率等级 0 和 1，进程默认 CPU Set 为 4 个等级 0 逻辑处理器，进程优先级为 `0x40`；18 项 Rust 单元测试全部通过。

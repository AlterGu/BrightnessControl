# BrightnessControl

轻量的 Windows x64 主显示器亮度控制工具，使用 Rust 和 GDI 自绘界面，通过 DDC/CI 调节硬件亮度。程序启动后静默驻留系统托盘，不依赖 .NET 运行时或 WebView。

![主窗口](docs/screenshots/main.png)

![托盘亮度面板](docs/screenshots/popup.png)

## 功能

- 启动后静默驻留托盘；`--show` 可直接显示完整窗口。
- 单击托盘图标，在任务栏通知区域上方弹出紧凑亮度控制条。
- 托盘右键菜单：打开完整窗口、增加/降低亮度、重新检测主显示器、退出。
- 全局快捷键 `Ctrl+Alt+↑` / `Ctrl+Alt+↓`，默认每次调节 1%，支持 `--step 1..20`。
- 托盘面板和完整窗口均支持拖动滑块，将主屏幕亮度设置为 0–100%。
- 自动读取当前主显示器的硬件型号，适配不同品牌和组装机；无法唯一识别时回退到物理显示器描述或“主显示器”。
- 启动时尝试开启 Windows EcoQoS（效率模式），让系统对该后台托盘进程采用更节能的调度；系统/API 不支持时自动跳过。另在大小核 CPU 上，将进程默认 CPU 集和主线程指定到更节能核心（最低 `EfficiencyClass`），并将进程优先级设为 Windows 最低档（IDLE）；普通同构 CPU 保持默认亲和性和优先级。CPU Set 兼容系统电源管理，系统保留核心时仍可能由 Windows 调度到其他核心。
- 单实例运行；再次启动会唤回已有窗口。
- 关闭或“隐藏到托盘”后保留快捷键；最小化时正常进入任务栏。
- 无定时器、无后台轮询、无网络访问，亮度操作在独立工作线程执行并合并连续请求。

## 下载

前往 [Releases](../../releases) 下载 `BrightnessControl-GDI.exe`。程序为 Windows x64 原生程序，包含静态 CRT 和内嵌图标，不需要额外运行库。

要求：

- Windows 10 / 11 x64
- 显示器支持并开启 DDC/CI

不同显示器、转接器或连接链路对 DDC/CI 的支持情况不同。能够读取显示器型号，并不代表该显示器一定允许通过 DDC/CI 调节亮度。出现无法调节时，请先检查显示器菜单中的 DDC/CI 设置，再点击托盘菜单里的“重新检测主显示器”。

## 使用

直接运行 `BrightnessControl-GDI.exe` 即可静默启动。

命令行参数：

```text
--show                    启动后显示完整窗口
--step N                  设置快捷键和菜单的亮度步长（1–20，默认 1）
--probe --output PATH     只读检测主显示器并写出报告
--version                 立即退出
```

只读检查当前主显示器：

```powershell
Start-Process .\BrightnessControl-GDI.exe -ArgumentList @('--probe','--output','monitor-probe.txt') -Wait
Get-Content .\monitor-probe.txt
```

## 构建

构建环境需要：

- Rust stable（支持 edition 2024）
- `x86_64-pc-windows-gnu` 目标
- MinGW-w64：`x86_64-w64-mingw32-gcc.exe`、`dlltool.exe`、`windres.exe`

项目没有第三方 Cargo 依赖。若 Rust/MinGW 工具链安装在自定义目录，可设置 `KTC_RUST_ROOT` 指向该目录；脚本会使用其中的 `cargo`、`rustup` 和 `mingw64`。

从项目根目录构建：

```powershell
.\scripts\build-rust.ps1
```

脚本会编译图标资源、以静态 CRT 和 `opt-level = "z"` 构建 Release，并输出：

```text
artifacts\rust-gdi\BrightnessControl-GDI.exe
```

运行单元测试：

```powershell
Push-Location rust
cargo test --target x86_64-pc-windows-gnu
Pop-Location
```

## 实现概览

| 文件 | 作用 |
| --- | --- |
| `rust/src/main.rs` | 托盘、窗口、快捷键、单实例和亮度工作线程 |
| `rust/src/gdi.rs` | 32 位 DIB、Rust 像素绘制、GDI 文字和整帧输出 |
| `rust/src/display_name.rs` | 通过 DisplayConfig 读取主显示器友好型号 |
| `rust/src/cpu_policy.rs` | 尝试启用 Windows EcoQoS，并检测大小核 CPU Set 效率等级和应用低优先级策略 |
| `rust/src/monitor.rs` | DXVA2 亮度读写和 VCP `0x10` 回退 |
| `rust/src/win32.rs` | Win32 FFI 封装 |

大小核 CPU 策略已在 Intel Core i5-14490F 上实测：Windows 报告效率等级 0 和 1，程序默认 CPU 集包含 4 个等级 0 逻辑处理器，优先级查询为 `0x40`（IDLE）。EcoQoS 通过 `SetProcessInformation(ProcessPowerThrottling)` 在进程启动时单独启用；18 项 Rust 单元测试通过。

界面由 Rust 直接绘制圆角、滑块和背景，GDI 负责文字与画面输出。主窗口和托盘面板按需创建渲染资源，隐藏或最小化时释放。程序不加载 Direct2D、DirectWrite、WebView 或 WebView2。

本机测量样本（单位 MiB，非占用上限）：

| 状态 | 工作集 | 私有提交 |
| --- | ---: | ---: |
| 冷启动静默驻留 | 约 0.22 | 约 1.69 |
| 托盘面板打开 | 约 7.16 | 约 2.23 |
| 完整窗口打开 | 约 3.16 | 约 2.64 |
| 面板收起后 | 约 0.38 | 约 2.09 |

实际占用会随 Windows 版本、显卡驱动、DPI 和显示器驱动变化。

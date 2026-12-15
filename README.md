# Zak Daily 2.0 · 原生日程与待办

在电脑上按快捷键记一件事，出门后拿手机勾掉，回到桌面继续安排。Windows 和 macOS 由 Rust 与 egui 直接绘制界面，Android 采用系统原生控件，通过 JNI 复用同一个 Rust 日程引擎。安装包无需浏览器或额外运行时。

[下载原生版 v2.0.0](https://gitee.com/EasonZYC/zak-daily/releases/tag/v2.0.0) · [多端同步](#多端同步) · [使用 AI](#使用-ai) · [Android 说明](mobile/README.md) · [历史版本](https://gitee.com/EasonZYC/zak-daily/releases)

> **从 1.x 升级前，先在旧版设置中导出普通 JSON 备份，确认文件可读后再安装。** 2.0 使用新的数据目录，旧版数据不会自动出现。桌面版可把备份拖到窗口中，Android 在「更多工具」里导入 JSON。确认恢复会替换当前数据。两台设备各有日程时，请先分别备份。

![原生日程界面，左边是月历和清单，中间是当日待办，右边是完成率和趋势](docs/native/main.png)

## 选择安装包

| 设备 | 发行附件 | 启动方式 |
| --- | --- | --- |
| Windows 10 / 11，x64 | [Zak-Daily-2.0.0-Windows-x64.7z.001](https://gitee.com/EasonZYC/zak-daily/releases/download/v2.0.0/Zak-Daily-2.0.0-Windows-x64.7z.001) 和 [Zak-Daily-2.0.0-Windows-x64.7z.002](https://gitee.com/EasonZYC/zak-daily/releases/download/v2.0.0/Zak-Daily-2.0.0-Windows-x64.7z.002) | 两个分卷放在同一目录，用 7-Zip 打开 .001，解压后运行 Zak Daily.exe |
| Mac，Apple 芯片 | [Zak-Daily-2.0.0-macOS-arm64.zip](https://gitee.com/EasonZYC/zak-daily/releases/download/v2.0.0/Zak-Daily-2.0.0-macOS-arm64.zip) | 解压后将 Zak Daily.app 移入「应用程序」 |
| Mac，Intel | [Zak-Daily-2.0.0-macOS-x64.zip](https://gitee.com/EasonZYC/zak-daily/releases/download/v2.0.0/Zak-Daily-2.0.0-macOS-x64.zip) | 解压后将 Zak Daily.app 移入「应用程序」 |
| Android 8.0 以上，ARM64 | [Zak-Daily-2.0.0-android-test.apk](https://gitee.com/EasonZYC/zak-daily/releases/download/v2.0.0/Zak-Daily-2.0.0-android-test.apk) | 导出旧数据后安装，沿用 1.1.0 的测试证书 |

Windows 下载需要同时保存两个分卷，保留原文件名。若下载工具自动修改了后缀，请先恢复为表格中的文件名。

Mac 构建目标为 macOS 11.0 以上，使用临时签名，未获 Apple 公证。Windows 包未签名。系统可能提示无法验证开发者或阻止启动。建议核对发行页 SHA-256，只使用可信来源。Android 为测试签名版，尚无 iOS 原生安装包。桌面图形界面依赖可用的 OpenGL 驱动和系统中文字体，网络功能使用系统自带的 curl。

## 从收集到完成

- **随手记**　在「待办库 → 收集箱」新建待办，先记内容，等有空再安排日期。截止日期可以单独填写。按清单、重要性、逾期、临近截止和未来七天筛选，搜索还会匹配标签、子任务和备注。
- **安排时间**　点击左侧月历切换日期。周历可以跨天拖动卡片，时间重叠时会显示冲突。每日、工作日、每周或每月重复的事项在完成时生成下一次。月末遇到短月会自动对齐，后续保留原日号。
- **开始执行**　标记重要、勾选步骤，或从编辑窗口进入 25 分钟专注。桌面提醒依赖程序运行和系统通知权限。Android 提醒还受到省电设置影响。
- **回顾与恢复**　开启习惯打卡，设置每周执行日和数量目标。洞察支持近 7、14、30 天的完成趋势和清单投入。可以撤销最近一次本地修改，误删的待办可从「最近删除」还原。

| 跨日安排 | 集中筛选 |
| :---: | :---: |
| ![按星期排列的日程卡片和冲突信息](docs/native/week.png) | ![待办库与智能视图](docs/native/library.png) |

| 习惯与打卡 | 工作量与趋势 |
| :---: | :---: |
| ![习惯目标和打卡日历](docs/native/habits.png) | ![日程统计和完成率](docs/native/stats.png) |

## 使用 AI

先试「AI 助手 → 本地处理」。本机 Rust 解析器支持中文日期、时间、重复规则、时长和多行录入，还能查询日程、计算空档、调整任务与复盘。可逐条选择建议，确认后写入，随后可撤销。

```text
明天上午九点开会 45 分钟
每月15号交报表 1.5小时
```

也可以单独问「找 45 分钟空档」「把周报移到明天下午三点」「给周报添加步骤：整理、校对」或「平衡本周任务」。

![本地助手预览两项改期建议，可逐条确认](docs/native/assistant.png)

如需在线模型，在「同步与设置」填写可信服务商的 HTTPS Chat Completions 完整地址、模型 ID 和专用密钥。地址使用 443 端口，路径以 `/chat/completions` 结尾。Android 在助手内配置。

只有主动调用在线 AI 时才会发送提问和日期时间等信息。默认不附上待办。勾选共享后会发送从所选日期开始七天内的待办摘要，最多 100 项。调用可能产生服务费。密钥和同步凭据仅保留在应用运行内存中。

## 多端同步

### 通过 WebDAV 持续同步

1. 在自己的 WebDAV 服务端创建一个目录。准备专用的公网 HTTPS 文件地址，例如 `https://dav.example.com/zak/daily.json`。首次使用时文件可以不存在。服务需支持强 ETag、条件写入和回读。请使用 443 端口，勿填写分享链接或含查询参数的地址。
2. 在桌面打开「同步与设置」，Android 打开「更多工具」中的 WebDAV 同步。填写地址、账号和应用密码。再设置独立加密口令，至少 14 个字符，不能与应用密码相同。请妥善保管，遗失后无法找回。
3. 在第一台设备确认合并并同步，等待成功。其余设备填写相同的文件地址和口令，再执行同步。已有内容会合并。先用一条测试待办验证两台设备能相互看到改动。
4. 按需勾选本次运行自动同步。桌面版约每分钟检查，编辑后约 6 秒尝试同步。Android 在前台每分钟检查，编辑或进入后台时暂停。应用重启后需重新输入连接信息。

云端文件上限 6 MiB。加密在设备本地完成，采用 AES-256-GCM，密钥通过 PBKDF2-HMAC-SHA256 和随机盐派生。服务商仍能看到访问时间、文件名和大小。

各设备按记录比较版本。不同记录的更改可以合并，同一条待办发生并行修改时会保留带「冲突副本」的版本。请核对两份内容，再处理重复项。远端文件在写入前变化会触发保护，此时请重新同步。连接中断或校验失败后，请保留本机数据，核对状态后重试。

### 验证两台设备已连通

1. 电脑上新增「测试同步」，手动同步一次。手机上同步后应能找到同一条待办。
2. 在手机上勾选完成，再依次同步手机和电脑。电脑端应能看到完成标记。
3. 如果只在一端出现，核对文件地址和自动同步开关。Android 要保持应用在前台。如果提示远端内容已改变，重新同步让客户端读取最新版本。请勿用恢复备份的方式尝试合并。

### 通过加密文件互传

无需配置服务器。在第一台设备填写两次独立加密口令，导出加密备份文件，通过可信方式传到另一台设备。桌面端先在「同步与设置」填写口令，再将文件拖入窗口。Android 从「更多工具」导入。确认合并后，接收端已有内容会保留。之后的更改需要再次传递文件，或启用 WebDAV。

加密保护同步文件和加密备份。工作目录中的本机日程和普通 JSON 备份为明文，需依靠设备访问权限保护。快捷键、当前专注计时、模型密钥与登录信息不参与同步。

## 桌面快捷键

| 操作 | Windows | macOS |
| --- | --- | --- |
| 全局显示或隐藏 | Ctrl + Shift + Space | ⌘ + Shift + Space |
| 全局快速添加 | Ctrl + Shift + A | ⌘ + Shift + A |
| 搜索待办库 | Ctrl + K | ⌘ + K |
| 保存编辑 | Ctrl + Enter | ⌘ + Enter |
| 撤销 | Ctrl + Z | ⌘ + Z |
| 新建 / 助手 / 今天 | N / A / T | N / A / T |
| 前一天 / 后一天 | ← / → | ← / → |

悬浮球显示今天剩余的待办数，拖动可以调整位置，单击唤出，右键快速添加。开启悬浮球时关闭主窗口后继续运行。彻底退出请点击主窗口右下角的「退出」。快捷键被系统或其他软件占用时可以改用悬浮球。

## 源码构建与验证

使用 Rust 1.90 或更新版本。桌面端在对应操作系统准备 Rust 本机编译工具。Windows 推荐 MSVC 工具链。Mac 打包脚本使用系统的 iconutil、codesign 和 ditto。

```sh
cd native
cargo test --locked --features desktop
cargo run --locked --features desktop
cargo build --locked --release --features desktop --bin zak-daily
```

在仓库根目录运行 `bash native/packaging/mac.sh arm64` 或 `bash native/packaging/mac.sh x64` 可生成 Mac 压缩包。Android 使用 JDK 17、Android SDK 35 和 NDK，见 [Android 构建与数据迁移](mobile/README.md)。

`native/src/lib.rs` 提供两端共用的数据验证和事务逻辑，`sync.rs` 负责加密和版本合并，`assistant.rs` 负责本地解析和模型结果校验。桌面由 `main.rs` 启动，Android 代码位于 `mobile/app`。1.x 历史实现保留在 [v1.1.0 标签](https://gitee.com/EasonZYC/zak-daily/tree/v1.1.0)。

在 `native` 目录运行 `cargo test --locked --test offline_sync` 可以复现 3,000 条待办的三端离线合并测试。它对比六种合并次序，检查 600 项完成记录、三项新增、同一事项的两份并发修改和加密文件往返结果。

本文截图由桌面客户端使用示例数据离屏渲染。可在 `native` 目录运行 `cargo test --locked --features desktop --bin zak-daily gallery::gallery -- --ignored --exact` 重新生成。这些测试覆盖本地逻辑、界面交互、跨设备合并与模拟网络响应，实际设备上的快捷键、提醒、系统签名提示和第三方服务兼容性仍需实机检验。

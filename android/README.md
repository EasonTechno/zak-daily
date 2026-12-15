# Zak Daily 安卓版

应用 ID 为 `com.zakdaily.app`，版本为 1.1.0（版本号 2）。支持 Android 8.0 及以上版本。建议更新 Android System WebView。待办、本地智能解析、排程和复盘可离线使用。

## 构建

用 Android Studio 打开本目录，选择 JDK 17，安装 Android SDK Platform 35 和 Build-Tools 35.0.0。Gradle 会将仓库的 `web/` 目录一并打入 APK，无需复制网页文件或安装 Node.js。首次构建需要联网下载 Gradle 和构建插件。

在本目录执行以下命令之一。

| 系统 | 调试构建命令 |
| --- | --- |
| Linux 或 macOS | `./gradlew :app:assembleDebug` |
| Windows | `.\gradlew.bat :app:assembleDebug` |

调试包位于 `app/build/outputs/apk/debug/app-debug.apk`。如需正式分发，在 Android Studio 的 Build 菜单中选择 Generate Signed Bundle / APK，使用自己的签名密钥。请在仓库外安全保存密钥，后续更新需沿用同一签名。

## 通知与提醒

在待办中设置时间并启用提醒。Android 13 及以上版本会在申请通知权限时弹出系统提示。若已拒绝或已关闭通知，可在系统设置中打开 Zak Daily 的「待办提醒」通知渠道。提醒会在通知中显示待办标题。请根据需要调整锁屏通知隐私设置。

应用将未到期的提醒编号、标题和时间保存在本机应用目录中，用系统闹钟安排下一次通知。设备重启或应用升级后会恢复安排。应用不申请精确闹钟权限，省电策略、休眠和厂商后台限制可能导致延迟。延误超过一小时的通知会跳过。手动强行停止应用或更换时区后，建议重新打开应用，检查提醒。

## 可选的联网 AI

在「AI 助手」的「AI 设置」中填写兼容 OpenAI Chat Completions 的完整 HTTPS 地址、模型名和密钥。安卓仅支持公网域名、标准 HTTPS 端口 443 和以 `/chat/completions` 结尾的路径，地址不带查询参数或片段。网络请求不跟随重定向。超时为 60 秒，响应上限为 768 KiB。

网页视图只加载 APK 内附的页面，禁用网页直接联网。使用联网 AI 时，安卓原生代码将请求发送到你所选的服务商。发送内容包括鉴权密钥、模型名、指令和相应操作列出的数据，可能产生费用。请仅使用自己信任的服务。密钥只保留在本次运行的内存中，切到后台不会自动清除。可在 AI 设置中清除配置。

## 数据与备份

待办和设置保存在本机 WebView 的本地存储中。通过系统文件选择器可导入或导出 JSON 备份，也可导出 ICS 日历文件，无需共享存储权限。请妥善保管文件，其中含有明文待办内容。

不同签名的 APK 无法相互覆盖安装。更换签名、移除应用或清除应用数据前，先导出并确认备份已保存。重新安装后可通过设置页导入 JSON 文件。

## 离线测试

在本目录用 JDK 17 运行以下命令，检查接口地址和 IP 校验、重定向拒绝、响应分块、UTF-8 解码与大小限制。测试不会请求外部服务。

```sh
javac -encoding UTF-8 -d build/tests app/src/main/java/com/zakdaily/app/CompletionTransport.java tests/CompletionTransportTest.java
java -cp build/tests com.zakdaily.app.CompletionTransportTest
```

# Zak Daily 安卓版

应用 ID 为 `com.zakdaily.app`，支持 Android 8.0 及以上版本。建议使用已更新的 Android System WebView。安装后可直接离线使用，无需启动本地服务器。

## 构建

用 Android Studio 打开本目录，选择 JDK 17，安装 Android SDK Platform 35 和 Build-Tools 35.0.0。Gradle 会将仓库的 `web/` 目录一并打入 APK，无需复制网页文件或安装 Node.js。首次构建需要联网下载 Gradle 和构建插件。

在本目录执行以下命令之一。

| 系统 | 调试构建命令 |
| --- | --- |
| Linux 或 macOS | `./gradlew :app:assembleDebug` |
| Windows | `.\gradlew.bat :app:assembleDebug` |

调试包位于 `app/build/outputs/apk/debug/app-debug.apk`。如需正式分发，在 Android Studio 的 Build 菜单中选择 Generate Signed Bundle / APK，使用自己的签名密钥。请在仓库外安全保存密钥，后续更新需沿用同一签名。

## 数据与备份

待办和设置保存在本机 WebView 的本地存储中。应用只加载 APK 内附的页面，无需网络或共享存储权限。通过设置页导出 JSON 时，由系统文件选择器决定保存位置。请妥善保管备份文件，其中包含待办内容。

不同签名的 APK 无法相互覆盖安装。更换签名、移除应用或清除应用数据前，先导出并确认备份已保存。重新安装后可通过设置页导入 JSON 文件。

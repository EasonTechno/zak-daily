# Zak Daily 安卓原生版

版本 2.0.0（3），应用 ID 为 `com.zakdaily.app`。支持 Android 8.0 及以上的 ARM64 设备。界面由 Android 原生控件与 Canvas 绘制，Java 通过 JNI 调用与桌面版共用的 Rust 日程引擎。安装包内包含 `lib/arm64-v8a/libzak_core.so`，无需网页服务器。

## 升级与迁移

**从旧版升级前，请先在旧版设置中导出普通 JSON 备份，并确认文件已保存。** 原生版使用新的私有数据文件，旧版日程不会自动出现。安装同签名的新版本后，点首页的「从旧版 JSON 备份导入」，或打开右上角「更多工具」→「导入 JSON 备份」。核对本机和备份的数量后再确认替换。

普通 JSON 含明文日程和备注，请妥善保管。不同签名的安装包不能直接覆盖安装。移除应用或清除应用数据前，请先备份。

## 日常使用

- 点底部加号添加待办。点圆圈切换完成状态，点标题编辑、设置重复规则和提醒。收件箱适合暂未安排日期的待办。
- 「日历」按月显示每天的完成数量。「待办库」可按清单、重要性和完成状态筛选。「统计」显示每周完成情况。
- 右上角「更多工具」提供习惯打卡、清单管理、恢复最近删除、备份和同步。
- 安卓 13 及以上需允许通知。系统省电策略可能推迟提醒。应用使用非精确闹钟，设备重启或应用升级后会重新安排。通知可能显示待办标题。

## 日程助手

点顶部星形图标，默认由本机 Rust 引擎解析中文提问。可试试「明天有哪些安排」「找 45 分钟空档」或「明天上午九点开会 45 分钟」。建议会列出新增和修改项，勾选并确认后才会写入。

联网 AI 需手动勾选并填写兼容 Chat Completions 的公网 HTTPS 地址、模型和密钥。地址使用 443 端口，以 `/chat/completions` 结尾。服务商将收到问题和日期时间等请求内容，可能产生费用。仅勾选共享日程时才会附上所选日起七天的待办摘要，最多 100 项。连接配置仅保留在运行内存中，可在「更多工具」中清除。

## 加密与同步

两端填写相同的公网 WebDAV 文件地址及独立加密口令。目标文件必须位于现有目录中，以 `.json` 结尾，使用 HTTPS 默认端口 443。账号与应用密码可同时留空。服务器需支持强 ETag 和条件写入。原生层检查 DNS 地址，拒绝内网、网址内的凭据、查询参数和重定向。仅传输不超过 6 MiB 的加密文件。

先预览，再确认合并。冲突内容会保留为副本。确认写入后会再次读取并核验远端文件，再保存合并结果。可选的前台自动同步每分钟检查一次，在编辑或应用退到后台时暂停。遇到新的冲突或同步失败将停止自动同步，请重新打开同步预览。可在「更多工具」停止自动同步并清除连接信息。

独立加密口令至少 14 个字符，请与 WebDAV 应用密码分开保管。口令遗失后无法恢复加密备份。加密适用于同步文件和主动导出的加密备份。本机工作数据由 Android 私有应用目录保护。

## 从源码构建

使用 JDK 17、Android SDK Platform 35、Build-Tools 35.0.0、支持 16 KiB 内存页的 Android NDK 与 Rust 工具链。先设置 `ANDROID_NDK_HOME`。以下命令在仓库根目录的 Linux x64 环境中执行。

```sh
rustup target add aarch64-linux-android
export CARGO_TARGET_AARCH64_LINUX_ANDROID_LINKER="$ANDROID_NDK_HOME/toolchains/llvm/prebuilt/linux-x86_64/bin/aarch64-linux-android26-clang"
cargo build --manifest-path native/Cargo.toml --release --lib --target aarch64-linux-android
cd mobile
./gradlew :app:assembleDebug
```

若 Rust 库放在其他位置，可在 Gradle 命令末尾传入 `-PzakCore=/absolute/path/to/libzak_core.so`。调试包位于 `app/build/outputs/apk/debug/app-debug.apk`。正式分发请使用自己的签名密钥，并在仓库之外保存密钥。

## 离线传输测试

在本目录使用 JDK 17 执行，无需账号或网络。

```sh
javac -encoding UTF-8 -d build/tests app/src/main/java/com/zakdaily/app/CompletionTransport.java app/src/main/java/com/zakdaily/app/SyncEnvelope.java tests/*.java
java -cp build/tests com.zakdaily.app.CompletionTransportTest
java -cp build/tests com.zakdaily.app.WebDavTest
```

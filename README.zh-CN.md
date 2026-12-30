# 码匣（Codecask）

[English](README.md)

码匣是安卓和 iOS 上的身份验证器，用来生成和查看动态验证码。两端共用一套代码，数据只留在手机里，没有服务器。界面用 [nsh](https://github.com/longbridge/nsh/) 写成；nsh 只是依赖，没有改动。

- 扫描二维码（`otpauth://totp`）添加账户，支持 6 至 8 位动态验证码；也可手动输入密钥，按最常见的 6 位、30 秒生成。首页只列账户，点开后才显示验证码。
- 用密码、指纹或面容解锁。全部在本机完成。应用没有获得 nsh 的联网授权，代码中也没有网络请求；nsh 打的安卓包仍会固定声明 `INTERNET` 权限，无法在应用里去掉。新版本在浏览器里查看，版本号不会发给服务器。
- 不支持：服务商自家应用专用的推送登录码、按次数生成的验证码（HOTP）、其他应用的批量导出码。扫到时会说明原因。

## 安全设计

| 内容 | 做法 |
|---|---|
| 账户数据 | 随机数据密钥，AES-256-GCM 加密后存成一个文件 |
| 密码 | Argon2id 推导出的密钥封装数据密钥，再由手机安全存储（Android Keystore / iOS 钥匙串，不可迁移）封装一层 |
| 密码规则 | 至少 10 个字符，包含大小写字母、数字和特殊字符；设置、修改和开启备份迁移时都相同 |
| 指纹或面容 | 数据密钥的另一份副本由系统在验证通过后放出；指纹或面容有变动时失效 |
| 输错密码 | 连错 5 次后等待 30 秒，之后每次翻倍，最长 1 小时 |
| 离开应用 | 默认 60 秒后锁定，可改为立即或 5 分钟 |
| 截屏 | 安卓禁止截屏和录屏；iOS 在切到后台时遮盖画面 |

没有导出功能，忘记密码时需要在各网站重新绑定。

更换手机：在设置里开启“随系统备份迁移”（默认关闭）后，系统备份里的数据可以在新手机上用密码打开。备份里的那一份只靠密码保护，没有手机安全硬件的那一层。不开启时，数据离开这台手机就无法打开。

界面有简体中文、繁體中文和英文，文字都在 `locales/app.yml`；语言和主题默认跟随系统，可在设置里更换。

已经 root 或越狱的手机不在保护范围内：能控制系统的人可以在应用解锁时读到账户，也可以清除输错密码后的等待时间。

代码没有经过独立的安全审计。发现漏洞请通过本仓库的 Security 标签页私下报告。

## 开发

需要 Rust、nsh 0.11 命令行工具；安卓需要 Android SDK（`platforms;android-36`、`build-tools`）、NDK 和 JDK；iOS 需要装有 Xcode 的 Mac。

```sh
nsh check                          # 类型检查
nsh test                           # 界面测试
(cd ext/vault-native && cargo test)   # 加密、动态验证码、二维码解析的测试
nsh package --target android       # 安卓安装包
nsh package --target ios           # iOS（在 Mac 上）
```

改动 `ext/vault-native/android/src` 下的 Java 后，用 `ANDROID_JAR=<android.jar 路径> ext/vault-native/android/build.sh` 重新生成 `authenticator.jar`，加 `test` 参数会同时测试二维码识别。

要在自己的 iPhone 上安装，用你的 Apple 账号签名，并用 `--id` 传入自己的应用标识。免费账号构建的应用 7 天后失效，付费开发者账号最长可用一年。到期后用同一个账号和标识重新构建，直接覆盖安装；先删除应用会清除里面的账户。

在桌面上运行只用于开发：那里没有手机的安全存储，设备密钥是一个普通文件。

## 发布

安卓的正式版本要用自己的密钥签名，以后每个版本都用同一把。换了签名，旧版本无法直接升级，只能卸载重装，账户数据也会一起清除。密钥要离线备份，不要放进仓库。

```sh
keytool -genkeypair -v -keystore release.jks -alias upload -keyalg RSA -keysize 4096 -validity 10000   # 只做一次
NSH_KEYSTORE_PASSWORD=… nsh package --target android --keystore release.jks --key-alias upload
```

每次发布先提高 `nsh.json` 的 `version` 和 `build`。把安装包改名为 `codecask-android.apk`，附在 GitHub Release 上，介绍页的下载按钮就会指向它。

依赖有变动后，运行 `python3 scripts/licenses.py` 更新应用内的开源许可。介绍页在 `website/`，推送到 `main` 后自动部署到 GitHub Pages。

## 许可

Copyright 2026 qhsong1227。[Apache License 2.0](LICENSE)。应用包含的其他开源组件见应用内的“设置 > 开源许可”。

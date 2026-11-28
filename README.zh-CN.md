<h1 align="center">
  <img loading="lazy" src="assets/hero.jpg"/>
</h1>

<p align="center">
  <a href="https://github.com/yanzihan/Skyward-Galaxy/blob/main/LICENSE"><img loading="lazy" src="https://img.shields.io/github/license/yanzihan/Skyward-Galaxy?style=for-the-badge&logo=github"/></a>
  <a href="https://github.com/yanzihan/Skyward-Galaxy/commits/main"><img loading="lazy" src="https://img.shields.io/github/last-commit/yanzihan/Skyward-Galaxy/main?style=for-the-badge"/></a>
  <a href="https://github.com/yanzihan/Skyward-Galaxy/stargazers"><img loading="lazy" src="https://img.shields.io/github/stars/yanzihan/Skyward-Galaxy?style=for-the-badge"/></a>
  <a href="https://github.com/yanzihan/Skyward-Galaxy/releases"><img loading="lazy" src="https://img.shields.io/github/v/release/yanzihan/Skyward-Galaxy?style=for-the-badge"/></a>
</p>

<p align="center"><a href="README.md">English</a> | 简体中文</p>

<p align="center"><b>Skyward-Galaxy</b> —— 一个面向三星 Galaxy 手机的开源恢复模式，用 Rust 编写。</p>

# Skyward-Galaxy 是什么？

Skyward-Galaxy 是一个面向无槽位后缀（A-only）三星 Galaxy 手机的恢复模式。每一页都由程序绘制，尺寸、颜色与动效都是在一台跑着 OneUI9 的手机上逐项实测的：行、卡片、开关、滑条、设置日期与时间的弹层、锁屏、状态栏。它里面没有 TWRP 主题——界面就是程序本身。

Skyward-Galaxy 基于开源项目 [Skyward](https://github.com/kirklin/skyward)（作者 [Kirk Lin](https://github.com/kirklin)，一个用 Rust 从头编写的、面向小米与 Redmi 手机的恢复模式）改写：保留它的恢复模式骨架——解密、安装、在线更新、备份恢复、文件管理、终端、WLAN——把机型支持换成三星无槽位后缀的机型，摘掉双系统与这些机型用不上的部分。

并且以同样的条款 [GPL-3.0-or-later](LICENSE) 继续开源。

# 功能

### 核心功能：
- 高定制的 HyperOS 风格的界面
- HyperOS 浅色与深色主题
- HyperOS 充电动画
- 简体中文、繁体中文、英文
- data 解密支持
- ZIP 卡刷包与分区镜像可从内部存储、U 盘或电脑（adb）安装
- super 镜像，或 super 内的单个逻辑分区直接镜像写入
- 通过 WLAN 支持OTA更新
- 分区备份与恢复，可压缩、可校验
- 文件管理：复制、移动、重命名、删除，以及文本编辑
- 终端：带颜色的 root shell
- 清除 data 与 cache，当场建好文件系统
- 按名称、拼音或英文搜索
- 重启到系统、恢复模式、下载模式（Odin）或关机

# 支持机型

| 机型 | 型号 | 代号 |
| --- | --- | --- |
| Galaxy S21 Ultra 5G | SM-G9980 | `p3q` |
| Galaxy Z Flip4 5G | SM-F7210 | `b4q` |
| Galaxy S20+ 5G | SM-G9860 | `y2q` |

三台机器都是无槽位后缀的三星手机：没有任何分区带 `_a/_b` 后缀。三台机器都用自编译内核的混合镜像作基底，发布在本仓库的 `base-images` release。

# 构建

recovery 主程序需要 `aarch64-linux-android` target 与 Android NDK：

```sh
scripts/build-aarch64.sh
```

用各机型的基底镜像与配置打整包镜像：

```sh
scripts/build-p3q.sh   # Galaxy S21 Ultra 5G
scripts/build-b4q.sh   # Galaxy Z Flip4 5G
scripts/build-y2q.sh   # Galaxy S20+ 5G
```

`skyward-preview` 在电脑上把页面绘制成 PNG，不需要手机；`--lang` 按地区代码选择语言（如 `en`、`zh-TW`）：

```sh
cargo run --release -p skyward-preview -- target/preview --lang zh-CN
```

名字以 `on_the_phone` 开头的测试会真实地建文件系统、挂载分区、写加密密钥，只有手机上能跑：用 adb 连着一台 data 已解密的手机，逐个推送并在手机上运行。

# 许可

本项目以 [GNU 通用公共许可证第 3 版或更新版本](LICENSE) 发布。

- 界面字体为 MiSans（小米 MiSans 字体许可），终端字体为 Kirk Mono（许可证写在字体文件首页）
- 三台机型镜像的内核，均基于三星公开的内核源码构建，遵循 [GPL-2.0](https://www.gnu.org/licenses/old-licenses/gpl-2.0.html)：
  - S21 Ultra（p3q）：[android_kernel_samsung_sm8350-p3q](https://github.com/yanzihan/android_kernel_samsung_sm8350-p3q)
  - Z Flip4（b4q）：[android_kernel_samsung_sm8475](https://github.com/yanzihan/android_kernel_samsung_sm8475)、[android_kernel_samsung_b4q](https://github.com/yanzihan/android_kernel_samsung_b4q)
  - S20+（y2q）：[not_samsung.sm8250-4.19](https://github.com/yanzihan/not_samsung.sm8250-4.19)

# 致谢

特别感谢：

- **[Kirk Lin](https://github.com/kirklin)** —— [Skyward](https://github.com/kirklin/skyward)，本项目是在他的基础上改写的
- *每一位在自己的手机上刷过每一个构建的测试者 ❤️*

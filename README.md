<h1 align="center">
  <img loading="lazy" src="assets/hero.jpg"/>
</h1>

<p align="center">
  <a href="https://github.com/yanzihan/Skyward-Galaxy/blob/main/LICENSE"><img loading="lazy" src="https://img.shields.io/github/license/yanzihan/Skyward-Galaxy?style=for-the-badge&logo=github"/></a>
  <a href="https://github.com/yanzihan/Skyward-Galaxy/commits/main"><img loading="lazy" src="https://img.shields.io/github/last-commit/yanzihan/Skyward-Galaxy/main?style=for-the-badge"/></a>
  <a href="https://github.com/yanzihan/Skyward-Galaxy/stargazers"><img loading="lazy" src="https://img.shields.io/github/stars/yanzihan/Skyward-Galaxy?style=for-the-badge"/></a>
  <a href="https://github.com/yanzihan/Skyward-Galaxy/releases"><img loading="lazy" src="https://img.shields.io/github/v/release/yanzihan/Skyward-Galaxy?style=for-the-badge"/></a>
</p>

<p align="center">English | <a href="README.zh-CN.md">简体中文</a></p>

<p align="center"><b>Skyward-Galaxy</b> — an open-source recovery for Samsung Galaxy phones, written in Rust.</p>

# What is Skyward-Galaxy?

Skyward-Galaxy is a recovery for Samsung Galaxy phones that carry no slot suffix (A-only). Every page is drawn by the program itself, with its sizes, colours and motion measured item by item on a phone running One UI 9: rows, cards, switches, sliders, the date and time pickers, the lock screen, the status bar. There is no TWRP theme in it — the interface is the program.

Skyward-Galaxy is a rewrite of the open-source [Skyward](https://github.com/kirklin/skyward) by [Kirk Lin](https://github.com/kirklin), a recovery written from scratch in Rust for Xiaomi and Redmi phones. It keeps Skyward's recovery skeleton — decryption, installing, online updates, backup and restore, the file manager, the terminal, WLAN — and swaps the device support for Samsung's phones without slot suffixes, dropping dual boot and the parts these phones do not use.

It stays open source under the same terms, [GPL-3.0-or-later](LICENSE).

# Features

### Core features:
- A heavily customised HyperOS-style interface
- HyperOS light and dark themes
- HyperOS charging animation
- Simplified Chinese, Traditional Chinese and English
- data decryption
- ZIP packages and partition images from internal storage, a USB drive or a computer (adb)
- super images, or a single logical partition inside super, written straight from an image
- OTA updates over WLAN
- Partition backup and restore, compressible and verifiable
- File manager: copy, move, rename, delete and edit text
- Terminal: a root shell in colour
- Erase data and cache, making the filesystem afresh on the spot
- Search by name, pinyin or English
- Reboot to the system, the recovery, download mode (Odin) or power off

# Supported phones

| Phone | Model | Codename |
| --- | --- | --- |
| Galaxy S21 Ultra 5G | SM-G9980 | `p3q` |
| Galaxy Z Flip4 5G | SM-F7210 | `b4q` |
| Galaxy S20+ 5G | SM-G9860 | `y2q` |

All three are Samsung phones without slot suffixes: no partition carries an `_a/_b` suffix. All three use a hybrid image with a self-built kernel as the base, published in this repository's `base-images` release.

# Building

The recovery itself needs the `aarch64-linux-android` target and the Android NDK:

```sh
scripts/build-aarch64.sh
```

The whole image is built from the phone's base image and configuration:

```sh
scripts/build-p3q.sh   # Galaxy S21 Ultra 5G
scripts/build-b4q.sh   # Galaxy Z Flip4 5G
scripts/build-y2q.sh   # Galaxy S20+ 5G
```

`skyward-preview` draws the pages to PNG on a computer, no phone needed; `--lang` picks the language by locale (such as `en` or `zh-TW`):

```sh
cargo run --release -p skyward-preview -- target/preview --lang zh-CN
```

Tests whose names begin with `on_the_phone` really make filesystems, mount partitions and write encryption keys, and only run on a phone: connect one over adb with data decrypted, push them one by one and run them there.

# License

This project is released under the [GNU General Public License, version 3 or later](LICENSE).

- The interface font is MiSans (Xiaomi MiSans font license); the terminal font is Kirk Mono (its license is on the first page of the font file)
- The kernels in the images for all three phones are built from Samsung's published kernel sources and follow [GPL-2.0](https://www.gnu.org/licenses/old-licenses/gpl-2.0.html):
  - S21 Ultra (p3q): [android_kernel_samsung_sm8350-p3q](https://github.com/yanzihan/android_kernel_samsung_sm8350-p3q)
  - Z Flip4 (b4q): [android_kernel_samsung_sm8475](https://github.com/yanzihan/android_kernel_samsung_sm8475), [android_kernel_samsung_b4q](https://github.com/yanzihan/android_kernel_samsung_b4q)
  - S20+ (y2q): [not_samsung.sm8250-4.19](https://github.com/yanzihan/not_samsung.sm8250-4.19)

# Acknowledgements

Special thanks to:

- **[Kirk Lin](https://github.com/kirklin)** — [Skyward](https://github.com/kirklin/skyward), the project this one is rewritten from
- *Everyone who flashed every build on their own phone ❤️*

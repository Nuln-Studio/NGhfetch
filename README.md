<h1 align="center">NGhfetch</h1>

<p align="center">
  <b>Read in English</b>: <a href="README.en.md">English</a>
</p>

<!-- 徽章梯形：3-2-1，上宽下窄 -->
<p align="center">
  <a href="https://www.microsoft.com/windows"><img src="https://img.shields.io/badge/Platform-Windows%20%7C%20Linux-0078D6.svg?logo=windows&style=flat-square&labelColor=555" alt="Windows | Linux"></a>&nbsp;&nbsp;<a href="https://www.rust-lang.org/"><img src="https://img.shields.io/badge/Rust-1.75+-orange.svg?logo=rust&style=flat-square&labelColor=555" alt="Rust 1.75+"></a>&nbsp;&nbsp;<a href="LICENSE-MIT"><img src="https://img.shields.io/badge/License-MIT-2ea44f.svg?style=flat-square&labelColor=555" alt="MIT"></a>&nbsp;&nbsp;<a href="LICENSE-APACHE"><img src="https://img.shields.io/badge/License-Apache--2.0-blue.svg?style=flat-square&labelColor=555" alt="Apache-2.0"></a><br>
  <a href="https://github.com/Nuln-Studio/NGhfetch/releases"><img src="https://img.shields.io/badge/Size-0.53%20MB-2ea44f.svg?style=flat-square&labelColor=555" alt="0.53 MB"></a>&nbsp;&nbsp;<a href="#为什么它轻"><img src="https://img.shields.io/badge/Runtime-none%20async--free-5C2D91.svg?style=flat-square&labelColor=555" alt="no async runtime"></a><br>
  <a href="https://github.com/Nuln-Studio/NGhfetch/pulls"><img src="https://img.shields.io/badge/PRs-welcome-brightgreen.svg?style=flat-square&labelColor=555" alt="PRs Welcome"></a>
</p>

***

**把 GitHub Release 资产的下载速度从 81 KB/s 拉到 3 MB/s —— 单文件 0.53 MB，零系统改动，不装代理、不装证书、不动 hosts。**

> [!TIP]
> **当前版本：v0.1.0** · Windows x86_64 与 Linux x86_64
>
> [GitHub Releases](https://github.com/Nuln-Studio/NGhfetch/releases/latest) 取对应平台的压缩包，解压即用、无需安装；GitHub 打不开就换 [Gitee 镜像](https://gitee.com/nuln-studio/NGhfetch)（发行版尚未同步，需要自己编译）。
>
> [![手动下载 Windows](https://img.shields.io/badge/下载-Windows%20x86__64-2ea44f.svg?style=for-the-badge&logo=windows&logoColor=white)](https://github.com/Nuln-Studio/NGhfetch/releases/latest/download/ghfetch-windows-x86_64.zip)&emsp;[![手动下载 Linux](https://img.shields.io/badge/下载-Linux%20x86__64-2ea44f.svg?style=for-the-badge&logo=linux&logoColor=white)](https://github.com/Nuln-Studio/NGhfetch/releases/latest/download/ghfetch-linux-x86_64.tar.gz)
>`命令安装见下一节`
## 安装

一条命令装好，装完直接敲 `ghfetch`。脚本会自动挑平台产物、下载、校验 SHA256，失败就中止。

```powershell
# Windows：装到 %LOCALAPPDATA%\Programs\NgHfetch，并加进用户 PATH
irm https://raw.githubusercontent.com/Nuln-Studio/NGhfetch/master/install.ps1 | iex

# 走 GitHub 不通时换成镜像前缀
irm https://gh-proxy.com/https://raw.githubusercontent.com/Nuln-Studio/NGhfetch/master/install.ps1 | iex
```

```bash
# Linux：装到 ~/.local/bin，全程不提权
curl -fsSL https://raw.githubusercontent.com/Nuln-Studio/NGhfetch/master/install.sh | sh

# 走 GitHub 不通时
curl -fsSL https://gh-proxy.com/https://raw.githubusercontent.com/Nuln-Studio/NGhfetch/master/install.sh | sh
```

Linux 装之前想先确认这台机器跑不跑得起来（只诊断、不下载）：`sh install.sh --check`。自定义路径用 `PREFIX=/usr/local/bin sh install.sh`，指定版本用 `VERSION=v0.1.0`。

### 手动下载

| 平台 | 文件 | 说明 |
| --- | --- | --- |
| Windows x86_64 | `ghfetch-windows-x86_64.zip` | 解压得 `ghfetch.exe`，扔进任意目录即可 |
| Linux x86_64 | `ghfetch-linux-x86_64.tar.gz` | 解压得 `ghfetch`，需要 OpenSSL 3 + glibc ≥ 2.34 |

每个包旁边都配了一份 `.sha256`：Windows 用 `Get-FileHash ghfetch-windows-x86_64.zip -Algorithm SHA256`，Linux 用 `sha256sum -c ghfetch-linux-x86_64.tar.gz.sha256`。

CentOS 7 / 麒麟 V10 / UOS 20 这类 glibc 2.28 及更老的系统暂时装不上——它们的仓库里没有 `libssl.so.3`，而 glibc 又不能单独升级。这些机器只能等 musl 静态构建。

第一次用先看 [操作指南](docs/操作指南.md)：参数、配方、退出码、排错都在里面。

## 平台支持

只支持 **Windows** 和 **Linux**（x86_64 / aarch64）。macOS 不在支持范围内，在 macOS 上编译会直接报错。

资产挑选阶段也只在这两个平台之间匹配，macOS 的产物会被明确排除。

Linux 从源码构建需要 OpenSSL：

```bash
# Debian / Ubuntu
sudo apt install build-essential pkg-config libssl-dev

# Fedora / RHEL
sudo dnf install gcc pkg-config openssl-devel
```

## 它解决什么

GitHub 对 Release 资产的下载**没有总量配额**，但每条连接会被 CDN 边缘节流在几十 KB/s。

单连接下一个 66 MB 的安装包要跑十几分钟；把同一文件切成多段并行拉取，总吞吐随连接数近似线性上升。

直连状态下的实测（同一台机器、同一条线路、同一文件，`git-for-windows/git` 66 MB）：



| 连接数 | 吞吐        | 相对单连接 |
| --- | --------- | ----- |
| 1   | 81 KB/s   | 1×    |
| 8   | 615 KB/s  | 7.6×  |
| 16  | 1117 KB/s | 13.8× |
| 32  | 1877 KB/s | 23×   |
| 64  | 3132 KB/s | 38×   |

上限是你自己的宽带，不是 GitHub。同机对国内 CDN 单连接可跑 10.9 MB/s，所以 64 连接时仍有余量。

绝对值会随链路和节点剧烈变化。同一条线路在不同时段，实测可以从 1100 KB/s 掉到 200 KB/s 以下；

单连接吞吐还取决于撞到哪个 CDN 边缘节点，这部分见下文的节点优选。

## 为什么它轻

市面上的 GitHub 加速器要么是公共反向代理（单点、随时关停），要么是劫持式加速器（改 hosts、装根证书、进程挂掉就断网）。它们重的原因是同一个技术死结：

> 要让浏览器和 git 全都变快，就得在应用层以下拦截；而那里全是 TLS 加密流，看不到 
>
> `Range`
>
>  头，也就无法分段。

于是只剩「MITM 装证书」或「自建中转线路」两条路，两者都轻不了。

`ghfetch` 绕开这个死结：**它不代理任何流量，只下载文件**。请求由它自己发出，明文知道要哪个字节区间，直接开几十条连接即可，不需要任何中间层。



| 项    | 指标                                     |
| ---- | -------------------------------------- |
| 体积   | 0.52 MB                                |
| 冷启动  | < 50 ms                                |
| 系统改动 | 无                                      |
| 依赖   | ureq + native-tls + serde\_json，无异步运行时 |

## 与加速器共存

TLS 后端用的是 **native-tls（Windows SChannel）**，即系统证书存储。这一点是刻意选的：



* 用 rustls 的版本只认内置的 Mozilla 根证书，不读系统存储。挂在 Steam++/Watt Toolkit 这类中间人加速器下会直接报 `UnknownIssuer`，完全不可用。

* native-tls 跟随系统信任链，加速器把根证书装进系统后就能正常握手。

也就是说：**加速器开着能用，关掉也能用**。

## 构建



```
cargo build --release
```

产物在 `target/release/ghfetch.exe`，Linux 上是 `target/release/ghfetch`。体积靠 `opt-level = "z"`、`lto`、`panic = "abort"`、`strip` 四项压下来。

实测基线：Ubuntu 22.04 + Rust 1.101，`cargo build --release` 耗时 1m17s，产物 758 KB（已 strip，动态链接 `libssl.so.3`）；Windows 产物 0.53 MB。Linux 侧编译前需 `pkg-config` 与 `libssl-dev`。

## 发布

推 `v*` 标签即触发 GitHub Actions，双平台构建并自动挂 Release：

```
git tag v0.1.0
git push origin v0.1.0
```

产出 `ghfetch-linux-x86_64.tar.gz`、`ghfetch-windows-x86_64.zip` 及各自的 `.sha256`，Release 说明自动生成。

## 用法

**最小可用示例**——一条命令，自动查最新 release、挑当前平台和架构的包、16 连接下到当前目录：

```
ghfetch BurntSushi/ripgrep
```

其余常用组合：

```
# 指定 tag
ghfetch BurntSushi/ripgrep@14.1.1

# 名称过滤
ghfetch BurntSushi/ripgrep -a windows-msvc

# 列出资产品
ghfetch git-for-windows/git --list

# 指定输出目录与并发数
ghfetch git-for-windows/git -a 64-bit -o D:\setup -j 32

# 按文件大小自动选择连接数
ghfetch git-for-windows/git -a 64-bit -o D:\setup -j auto

# 直接给资产 URL
ghfetch https://github.com/BurntSushi/ripgrep/releases/download/16.0.0/ripgrep-16.0.0-x86_64-pc-windows-msvc.zip
```



| 选项                | 说明                  |
| ----------------- | ------------------- |
| `-o, --output`    | 输出文件或目录，缺省用资产原名     |
| `-j, --jobs <n>`（也支持 `auto`） | 并发连接数，默认 16；`auto` 按文件大小自动选择 |
| `-a, --asset`     | 只用名字里含该关键字的资产       |
| `-l, --list`      | 只列资产不下              |
| `-m, --mirror`    | 强制走公共镜像，跳过直连        |
| `-e, --edge <ip>` | 锁定 CDN 边缘 IP，跳过自动探测 |
| `-f, --force`     | 目标已存在也重新下载          |
| `-q, --quiet`     | 不出进度，只在标准输出打印最终路径   |

`-j auto` 会按文件总大小选连接数：小于 512 KiB 用 2，512 KiB–1 MiB 用 4，1–8 MiB 用 8，8–64 MiB 用 16，64–256 MiB 用 24，再大用 32；手动 `-j <n>` 仍然以 `n` 为上限。

实际分段数由**文件大小、资产类型和连接上限**共同决定：段数 = min(连接上限, ceil(大小 / 类型最小段长))，服务器支持 `Range` 才会并行，否则单流。压缩包/通用文件最小段长 64 KiB，安装包/可执行文件 128 KiB，磁盘镜像 256 KiB。分段数与 CDN 节点数无关，不会被固定成 4 段。`auto` 模式的状态行会显示实际采用的连接数和类型，例如 `8 segment(s)  ranged  auto: 8 conn, archive`。

设置 `GITHUB_TOKEN` 可把 API 配额从每小时 60 次提到 5000 次。

进度输出默认只在终端里显示；要把输出重定向到日志或走管道时，加环境变量 `GHFETCH_SHOW=1` 强制保留。

交互运行时先清屏、再打印项目名艺术字；两者都只在标准错误里、只在终端出现，`-q` 和 `-l` 时一律不做。不想清屏就设 `GHFETCH_NO_CLEAR=1`。

艺术字和下载进度条都用了 `░ █ ▀ ━` 这类方块字符，Windows 上是走 `WriteConsoleW` 输出的，不受控制台代码页影响；源 IP 探测条固定用 `[ ]` 内滚动的 `=`。万一你的终端把方块渲染成双宽导致错位，设 `GHFETCH_ASCII=1`，艺术字换回纯 ASCII 版、下载进度条换成 `#` 条，其余行为不变。

退出码：`0` 成功、`1` 用法或本地错误、`2` 网络或传输失败（可重试）、`3` 发布或资产不存在（重试无用）。

目标文件已存在且大小与远端一致时直接跳过；加 `-f` 强制重下。`-q` 的输出是纯路径，可以直接接命令替换：

```bash
BIN=$(ghfetch BurntSushi/ripgrep -o bin -q)
```

**直连优先，失败自动降级。** 不加 `-m` 时先走直连，连不上才依次尝试公共镜像，不需要手工切换。

国内直连 GitHub Release 本身时通时断，这条回退路径是日常可用的关键。

## CDN 节点优选

这是速度差异最大的一个因素，也是「时快时慢」的真正原因。

GitHub 的 Release 资产由 `githubusercontent.com` 的多个边缘节点提供，同一域名解析得到的 IP 质量差别极大。

同一时刻、同一个签名链接、同样单连接，实测：



| 边缘 IP           | 单连接速度    |
| --------------- | -------- |
| 185.199.108.133 | 677 KB/s |
| 185.199.111.133 | 378 KB/s |
| 185.199.109.133 | 88 KB/s  |
| 185.199.110.133 | 69 KB/s  |

**相差接近 10 倍，而 DNS 随机给你其中一个。** 所以你可能会觉得「同一个命令有时飞快有时龟速」。

`ghfetch` 在开始下载前并发探测这些边缘节点，过程中用 `source ip` 进度条显示已完成的候选数（`[ ]` 内的 `=` 持续滚动）；挑当前最快的健康节点，把共享队列里的分段连接都交给它。测速结果为 `unreachable` 的节点只列出来，不再参与派发。

运行时逐行列出探测结果，形如 `edge 185.199.110.133  843.51 KB/s (1 conn)`。`(1 conn)` 表示这是**单条连接**的采样值，实际下载由 `-j` 条连接叠加，通常快一个数量级——单连接只有几十 KB/s 不代表整体慢。

探测是并发的，每个节点只采 16 KB、800 ms 硬性截止，通常几百毫秒就结束；`=` 在方括号内持续滚动，候选计数每有一个返回就前进，慢节点不会把进度卡在第一个候选上。早期版本是串行探测、每个候选给 3 秒读超时加 6 秒连接超时，四五个候选下来固定开销就有 10～20 秒——小文件上这个开销比下载本身还长。

加 `-e` 可以手动锁定节点，跳过探测；锁定后也不再自动换边。

下载过程中所有连接都从同一个分段队列领取区间。某节点连接失败、返回限流/异常状态，或某分段在它上面 3 秒内低于 60 KB/s，就把该分段尚未完成的区间放回队列（已下字节保留），由当前最快的健康节点排队续传，并暂时把失效节点标记为不可用。所有节点都不可用时冷却 1 秒再从最快节点重试；探测阶段一个可达节点都没有时回退系统 DNS。每段最多 6 次源尝试，避免永久坏源无限循环。

注意探测结果只反映那一瞬间，节点速度自己也在变，所以它不是银弹，但能把「随机撞到慢节点」这个最大变量消掉。

实测 66.4 MB 文件、16 连接：启用优先后 204 s（333 KB/s），未启用 318 s（214 KB/s）。

关于「是不是比 curl 慢」，做过同节点同刻交替对照（`--resolve` 钉同一个 IP、同一个 `Range`）：ghfetch 101 KB/s、curl 62 KB/s，同一量级——链路本身就在 40～600 KB/s 之间波动，跨时刻对比没有意义。读取层也逐一排除过：`SO_RCVBUF` 调到 4 MB、把写盘换成内存缓冲、把读缓冲从 128 KB 改动，实测都没有稳定提升；每次 `read` 恒定拿到约 7.8 KB 是 CDN 的 TLS record 大小，与吞吐无关（608 KB/s 时单次读的量也一样）。真正的可优化项只有探测这一段的固定开销。

## 双击运行

双击 exe 而不带任何参数时，会打印帮助并停住等你按回车，不会一闪就关。

在命令行里带参数调用则正常执行完就退出。

## 资产自动选择规则

打分制，先排除签名与校验文件（`.sha256` / `.sig` / `.asc` / `source code`），再按三条加权：



1. **操作系统**：命中当前平台 +60，命中其他平台 −200。判定顺序是「先排除异平台、再计本平台」——因为 `windows-gnu` 这类名字同时含 `gnu`，早期版本拿裸 `gnu` 当 Linux 关键词，在 Linux 上会误选成 Windows 包

2. **架构**：命中当前架构 +40，命中其他架构 −80

3. **工具链与格式**：`msvc` +20，`static`/`portable` +8，Linux 上 `musl` 再 +6（静态链接，不依赖宿主机 glibc）。压缩包偏好随平台反转：Windows 上 `.zip` +12、`.tar.gz` +4；Linux 上 `.tar.gz` +12、`.zip` +2

`-a` 关键字是**过滤器**而非满分项，过滤后仍按上述规则排序，所以 `-a windows` 在 x86\_64 机器上会正确挑中 `x86_64-pc-windows-msvc` 而不是 `aarch64`。

## 断点续传

每段写到独立的 `{文件名}.ghp{n}`，中断后重跑同一命令会读取已有长度，从断点续接 `Range`，不重下已完成的字节。全部完成后按序拼接并校验总长度，长度不符直接报错而不是留下坏文件。

## 已知限制



* **只下 GitHub Release 资产**，不代理浏览器和 `git clone`，这是刻意的边界

* **机房/云主机出口 IP 共享，匿名 API 配额（60 次/小时）很容易耗尽**，报 `github api rate limited`。这类环境务必设 `GITHUB_TOKEN`（配额提到 5000 次/小时），或直接用资产 URL 下载绕开 API

* **签名链接有时效**（数分钟），拿到后必须立刻下载，不能排队等

* **并发过高会触发限流**：连续多轮 32+ 连接压测后，GitHub 可能对下载入口返回 403 或直接超时，通常几分钟后自动恢复。日常 16 连接足够，超大文件再上 24–32

* 只支持 HTTP `Range` 的静态文件，不支持 m3u8 分片流

* 公共镜像本身质量参差，只能兜底，不能当主路径

## 协议

MIT OR Apache-2.0 双协议，任选其一：

- [MIT](LICENSE-MIT)
- [Apache-2.0](LICENSE-APACHE)

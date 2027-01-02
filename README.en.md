<h1 align="center">NGhfetch</h1>

<p align="center">
  <b>用中文读</b>: <a href="README.md">简体中文</a>
</p>

<!-- Badge ladder: 3-2-1, wide at the top -->
<p align="center">
  <a href="https://www.microsoft.com/windows"><img src="https://img.shields.io/badge/Platform-Windows%20%7C%20Linux-0078D6.svg?logo=windows&style=flat-square&labelColor=555" alt="Windows | Linux"></a>&nbsp;&nbsp;<a href="https://www.rust-lang.org/"><img src="https://img.shields.io/badge/Rust-1.75+-orange.svg?logo=rust&style=flat-square&labelColor=555" alt="Rust 1.75+"></a>&nbsp;&nbsp;<a href="LICENSE-MIT"><img src="https://img.shields.io/badge/License-MIT-2ea44f.svg?style=flat-square&labelColor=555" alt="MIT"></a>&nbsp;&nbsp;<a href="LICENSE-APACHE"><img src="https://img.shields.io/badge/License-Apache--2.0-blue.svg?style=flat-square&labelColor=555" alt="Apache-2.0"></a><br>
  <a href="https://github.com/Nuln-Studio/NGhfetch/releases"><img src="https://img.shields.io/badge/Size-0.53%20MB-2ea44f.svg?style=flat-square&labelColor=555" alt="0.53 MB"></a>&nbsp;&nbsp;<a href="#why-it-stays-light"><img src="https://img.shields.io/badge/Runtime-none%20async--free-5C2D91.svg?style=flat-square&labelColor=555" alt="no async runtime"></a><br>
  <a href="https://github.com/Nuln-Studio/NGhfetch/pulls"><img src="https://img.shields.io/badge/PRs-welcome-brightgreen.svg?style=flat-square&labelColor=555" alt="PRs Welcome"></a>
</p>

***

**Takes GitHub release downloads from 81 KB/s to 3 MB/s — a single 0.53 MB binary, zero system changes: no proxy, no root certificate, no hosts edits.**

> [!TIP]
> **Current version: v0.1.0** · Windows x86_64 and Linux x86_64
>
> Grab the archive for your platform from [GitHub Releases](https://github.com/Nuln-Studio/NGhfetch/releases/latest) — unzip and run, nothing to install. If GitHub is blocked, use the [Gitee mirror](https://gitee.com/nuln-studio/NGhfetch) (releases are not synced there yet, so you would have to build it yourself).
>
> [![Manual download Windows](https://img.shields.io/badge/download-Windows%20x86__64-2ea44f.svg?style=for-the-badge&logo=windows&logoColor=white)](https://github.com/Nuln-Studio/NGhfetch/releases/latest/download/ghfetch-windows-x86_64.zip)&emsp;[![Manual download Linux](https://img.shields.io/badge/download-Linux%20x86__64-2ea44f.svg?style=for-the-badge&logo=linux&logoColor=white)](https://github.com/Nuln-Studio/NGhfetch/releases/latest/download/ghfetch-linux-x86_64.tar.gz)
>`Install via command in the next section`

## Install

One command, then just type `ghfetch`. The script picks the right build, downloads it, verifies SHA256 and aborts on mismatch.

```powershell
# Windows: installs into %LOCALAPPDATA%\Programs\NgHfetch and adds it to the user PATH
irm https://raw.githubusercontent.com/Nuln-Studio/NGhfetch/master/install.ps1 | iex

# If GitHub is unreachable, prefix the URL with a mirror
irm https://gh-proxy.com/https://raw.githubusercontent.com/Nuln-Studio/NGhfetch/master/install.ps1 | iex
```

```bash
# Linux: installs into ~/.local/bin, never asks for root
curl -fsSL https://raw.githubusercontent.com/Nuln-Studio/NGhfetch/master/install.sh | sh

# If GitHub is unreachable
curl -fsSL https://gh-proxy.com/https://raw.githubusercontent.com/Nuln-Studio/NGhfetch/master/install.sh | sh
```

Want to know whether a machine can run it before downloading anything: `sh install.sh --check` (diagnose only). Custom location via `PREFIX=/usr/local/bin sh install.sh`, specific build via `VERSION=v0.1.0`.

### Manual download

| Platform | File | Notes |
| --- | --- | --- |
| Windows x86_64 | `ghfetch-windows-x86_64.zip` | Unzip to get `ghfetch.exe`; drop it anywhere |
| Linux x86_64 | `ghfetch-linux-x86_64.tar.gz` | Unzip to get `ghfetch`; needs OpenSSL 3 + glibc ≥ 2.34 |

Each archive ships with a matching `.sha256`: on Windows use `Get-FileHash ghfetch-windows-x86_64.zip -Algorithm SHA256`, on Linux `sha256sum -c ghfetch-linux-x86_64.tar.gz.sha256`.

Distros still on glibc 2.28 or older (CentOS 7, Kylin V10, UOS 20) are out of reach for now — their repos carry no `libssl.so.3`, and glibc cannot be upgraded in place. Those machines need the musl static build.

New here? Read the [Getting Started guide](docs/getting-started.en.md) — options, recipes, exit codes and troubleshooting all live there.

## Platform support

**Windows** and **Linux** only (x86_64 / aarch64). macOS is out of scope; compiling on macOS fails on purpose.

Asset picking also matches only these two platforms — macOS builds are explicitly excluded.

Building on Linux from source needs OpenSSL:

```bash
# Debian / Ubuntu
sudo apt install build-essential pkg-config libssl-dev

# Fedora / RHEL
sudo dnf install gcc pkg-config openssl-devel
```

## What it solves

GitHub puts **no total quota** on release asset downloads, but each connection is throttled by CDN edges to tens of KB/s.

A single connection takes over ten minutes for a 66 MB installer; splitting the same file into parallel segments scales total throughput roughly linearly with connection count.

Measured over direct connections (same machine, same route, same file — `git-for-windows/git`, 66 MB):

| Connections | Throughput | vs single |
| --- | --------- | ----- |
| 1   | 81 KB/s   | 1×    |
| 8   | 615 KB/s  | 7.6×  |
| 16  | 1117 KB/s | 13.8× |
| 32  | 1877 KB/s | 23×   |
| 64  | 3132 KB/s | 38×   |

The ceiling is your own bandwidth, not GitHub. On the same machine a domestic CDN reached 10.9 MB/s on a single connection, so 64 connections still had headroom.

Absolute numbers vary wildly with route and edge. The same line can drop from 1100 KB/s to below 200 KB/s at different times of day.

Single-connection throughput also depends on which CDN edge you happen to hit — see edge selection below.

## Why it is light

Existing GitHub accelerators are either public reverse proxies (single point of failure, shut down at will) or hijacking accelerators (edit hosts, install root certificates, take the whole network down when the process dies). They are heavy for the same technical deadlock:

> To speed up browsers and git alike, you must intercept below the application layer — and what lives there is all TLS ciphertext, where the `Range` header is invisible, so nothing can be split.

That leaves only two roads: MITM with certificates, or self-hosted relay lines. Neither can be light.

`ghfetch` sidesteps the deadlock: **it proxies nothing, it only downloads files.** It issues the requests itself, knows the byte ranges in plaintext, and opens dozens of connections directly — no middle layer at all.

| Item | Metric |
| ---- | -------------------------------------- |
| Size | 0.52 MB |
| Cold start | < 50 ms |
| System changes | none |
| Dependencies | ureq + native-tls + serde\_json, no async runtime |

## Coexisting with accelerators

The TLS backend is **native-tls (Windows SChannel)**, i.e. the system certificate store. This is deliberate:

* A rustls build only trusts its bundled Mozilla roots and ignores the system store. Behind MITM accelerators such as Steam++/Watt Toolkit it fails immediately with `UnknownIssuer` and is completely unusable.

* native-tls follows the system trust chain, so once the accelerator installs its root certificate, handshakes work.

In other words: **it works with the accelerator on, and works with it off**.

## Build

```
cargo build --release
```

Output is `target/release/ghfetch.exe`, or `target/release/ghfetch` on Linux. Size is squeezed by four settings: `opt-level = "z"`, `lto`, `panic = "abort"`, `strip`.

Measured baseline: Ubuntu 22.04 + Rust 1.101, `cargo build --release` takes 1m17s and produces 758 KB (stripped, dynamically linked against `libssl.so.3`); the Windows build is 0.53 MB. Building on Linux requires `pkg-config` and `libssl-dev`.

## Release

Pushing a `v*` tag triggers GitHub Actions, builds both platforms and attaches them to a release automatically:

```
git tag v0.1.0
git push origin v0.1.0
```

It produces `ghfetch-linux-x86_64.tar.gz`, `ghfetch-windows-x86_64.zip` and a `.sha256` for each, with release notes generated automatically.

## Usage

```
# Latest release, auto-picks the asset for your platform and arch
ghfetch BurntSushi/ripgrep

# Specific tag
ghfetch BurntSushi/ripgrep@14.1.1

# Name filter
ghfetch BurntSushi/ripgrep -a windows-msvc

# List assets
ghfetch git-for-windows/git --list

# Output directory and connection count
ghfetch git-for-windows/git -a 64-bit -o D:\setup -j 32

# Let the file size pick the connection count
ghfetch git-for-windows/git -a 64-bit -o D:\setup -j auto

# Direct asset URL
ghfetch https://github.com/BurntSushi/ripgrep/releases/download/16.0.0/ripgrep-16.0.0-x86_64-pc-windows-msvc.zip
```

| Option | Description |
| ----------------- | ------------------- |
| `-o, --output`    | Output file or directory; defaults to the asset's own name |
| `-j, --jobs <n>` (also accepts `auto`) | Parallel connections, default 16; `auto` picks by file size |
| `-a, --asset`     | Only assets whose names contain this keyword |
| `-l, --list`      | List assets without downloading |
| `-m, --mirror`    | Force public mirrors, skip direct |
| `-e, --edge <ip>` | Pin a CDN edge IP, skip auto-probing |
| `-f, --force`     | Re-download even if the output already exists |
| `-q, --quiet`     | No progress; print only the final path on stdout |

`-j auto` picks connections by total file size: 2 below 512 KiB, 4 from 512 KiB to under 1 MiB, 8 from 1 to under 8 MiB, 16 from 8 to under 64 MiB, 24 from 64 to under 256 MiB, and 32 above that. A manual `-j <n>` still caps the count at `n`.

The actual number of segments is chosen from **file size, asset kind, and the connection cap**: segments = min(connection cap, ceil(size / minimum segment size for the kind)). Parallel splitting only happens when the server supports `Range`; otherwise it is a single stream. Archives and generic files use a 64 KiB minimum segment, installers and binaries 128 KiB, disk images 256 KiB. Segment count is independent of the number of CDN edges and is never fixed at four. In `auto` mode the status line shows the jobs and kind actually used, for example `8 segment(s)  ranged  auto: 8 conn, archive`.

Set `GITHUB_TOKEN` to raise the API quota from 60 to 5000 requests per hour.

Progress is shown only on a terminal by default; when redirecting to a log or piping, set `GHFETCH_SHOW=1` to keep it.

In an interactive run it clears the screen and then prints the project name as ASCII art — both on stderr, on a terminal only, and never with `-q` or `-l`. Set `GHFETCH_NO_CLEAR=1` to keep the screen intact.

The banner and download progress bar use block glyphs (`░ █ ▀ ━`), written through `WriteConsoleW` on Windows so the console code page cannot mangle them; the source-IP probe bar always uses a rolling `=` inside `[ ]`. If your terminal renders blocks double-width and the layout breaks, set `GHFETCH_ASCII=1` to swap in a plain ASCII banner and a `#` download bar.

Exit codes: `0` success, `1` usage or local error, `2` network or transfer failure (retryable), `3` release or asset not found (retrying will not help).

If the target file already exists with a matching size, the download is skipped; add `-f` to force it. `-q` prints a bare path, so it composes with command substitution:

```bash
BIN=$(ghfetch BurntSushi/ripgrep -o bin -q)
```

**Direct first, automatic fallback.** Without `-m`, it tries direct first and only falls back to public mirrors in order when that fails — no manual switching.

Direct access to GitHub releases from mainland China comes and goes; this fallback path is what makes it usable day to day.

## CDN edge selection

This is the single largest speed factor, and the real reason behind "sometimes fast, sometimes slow".

GitHub release assets are served by multiple edges under `githubusercontent.com`, and the IPs behind one hostname differ enormously in quality.

Same moment, same signed link, same single connection, measured:

| Edge IP | Single-connection speed |
| --------------- | -------- |
| 185.199.108.133 | 677 KB/s |
| 185.199.111.133 | 378 KB/s |
| 185.199.109.133 | 88 KB/s  |
| 185.199.110.133 | 69 KB/s  |

**Nearly 10× apart — and DNS hands you one of them at random.** Hence the impression that "the same command is sometimes blazing and sometimes crawling".

Before downloading, `ghfetch` probes these edges concurrently while a `source ip` progress bar tracks completed candidates with a rolling `=` inside `[ ]`. It picks the fastest healthy edge right now and hands it the shared queue of segment connections. Edges reported as `unreachable` are listed but no longer receive any work.

At runtime it prints probe results line by line, like `edge 185.199.110.133  843.51 KB/s (1 conn)`. `(1 conn)` means this is a **single-connection** sample; the actual download stacks `-j` connections and is usually an order of magnitude faster — tens of KB/s on one connection does not mean slow overall.

Probing is concurrent: 16 KB per edge with an 800 ms hard cutoff, usually finishing in a few hundred milliseconds. The `=` band keeps scrolling inside the brackets while the candidate counter advances as soon as any candidate returns, so one slow probe does not stall it. Early versions probed serially with a 3-second read timeout and 6-second connect timeout per candidate; with four or five candidates the fixed overhead alone was 10–20 seconds — longer than the download itself for small files.

Use `-e` to pin an edge manually and skip probing; pinning also disables edge hopping.

During transfer every connection takes ranges from one shared segment queue. If an edge fails to connect, returns a rate-limit or abnormal status, or a segment falls below 60 KB/s over 3 seconds on it, the unfinished range goes back into the queue with downloaded bytes kept. The fastest healthy edge then picks it up, and the broken edge is temporarily marked unavailable. If every edge is down, it cools down for 1 second and retries from the fastest one; if probing finds no reachable edge at all, it falls back to system DNS. Each segment gets at most 6 source attempts so permanently bad sources cannot loop forever.

Note that probe results reflect only that instant, and edges keep changing — it is not a silver bullet, but it removes the biggest variable: randomly landing on a slow edge.

Measured on a 66.4 MB file with 16 connections: 204 s (333 KB/s) with selection enabled, 318 s (214 KB/s) without it.

On "is it slower than curl", we ran same-edge same-moment alternating comparisons (`--resolve` pinning one IP, identical `Range`): ghfetch 101 KB/s, curl 62 KB/s — the same order of magnitude. The link itself swings between 40 and 600 KB/s, so cross-moment comparisons mean nothing. The read layer was ruled out item by item too: `SO_RCVBUF` raised to 4 MB, writing to a memory buffer, read buffer resized from 128 KB — none gave a stable improvement; each `read` consistently returns about 7.8 KB, which is the CDN's TLS record size and unrelated to throughput (identical at 608 KB/s). The only real optimization target was the fixed cost of probing.

## Double-click

Double-clicking the exe with no arguments prints help and waits for Enter, so the window doesn't vanish.

Called from a command line with arguments, it exits normally when done.

## Asset auto-selection rules

A scoring system. Signature and checksum files are excluded first (`.sha256` / `.sig` / `.asc` / `source code`), then three weighted dimensions apply:

1. **OS**: +60 for the current platform, −200 for others. The order is "exclude other platforms first, then score your own" — because names like `windows-gnu` also contain `gnu`, and an early version using bare `gnu` as a Linux keyword would pick a Windows package on Linux

2. **Architecture**: +40 for the current arch, −80 for others

3. **Toolchain and format**: `msvc` +20, `static`/`portable` +8, plus `musl` +6 more on Linux (static linking, independent of host glibc). Archive preference flips per platform: `.zip` +12 and `.tar.gz` +4 on Windows; `.tar.gz` +12 and `.zip` +2 on Linux

The `-a` keyword is a **filter**, not a full score: filtered assets are still ranked by the rules above, so `-a windows` on an x86\_64 machine correctly picks `x86_64-pc-windows-msvc` rather than `aarch64`.

## Resuming

Each segment writes to its own `{filename}.ghp{n}`; rerunning the same command after an interruption reads existing lengths and resumes with `Range`, without re-downloading finished bytes. When all segments finish, they are concatenated in order and the total length is verified — a mismatch is an error rather than a corrupt file.

## Known limitations

* **Downloads GitHub release assets only** — no browser proxying, no `git clone`. This is a deliberate boundary

* **Shared egress IPs in datacenters and cloud hosts burn through the anonymous API quota (60/h) quickly**, reporting `github api rate limited`. Always set `GITHUB_TOKEN` there (quota becomes 5000/h), or download via an asset URL to bypass the API

* **Signed links expire** (within minutes); download immediately once obtained, never queue them

* **Very high concurrency gets throttled**: after repeated 32+ connection stress rounds, GitHub may return 403 or simply time out on the download endpoint, usually recovering within minutes. 16 connections is enough day to day; use 24–32 for very large files

* Static files with HTTP `Range` only; no m3u8 segmented streams

* Public mirrors vary in quality — a fallback only, never the primary path

## License

Licensed under either of MIT or Apache-2.0, at your option:

- [MIT](LICENSE-MIT)
- [Apache-2.0](LICENSE-APACHE)

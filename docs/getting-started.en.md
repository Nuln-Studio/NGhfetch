# NGhfetch Getting Started

> [中文](操作指南.md)

For first-time users. By the end you should be able to install it, run it, read its output, and know where to look when something goes wrong.

One-line pitch: **a multi-connection downloader for GitHub release assets and any static direct link** — single binary, no dependencies, no drivers, no proxy.

---

## 1. What it is

**What it does:**

- Splits one download into many parallel segments to saturate your bandwidth
- Picks the release asset that matches your OS and architecture automatically
- Probes CDN edges, serves work from the fastest healthy one, and requeues the unfinished ranges of failed edges
- Resumes interrupted downloads

**Things to be aware of:**

- Its ceiling is your bandwidth ceiling
- The CLI output is English only; there is no localized build
- On Linux it needs `libssl.so.3` at runtime (see the next section for exact commands)

## 2. Installation

### Windows

1. Download `ghfetch-windows-x86_64.zip` from Releases
2. Unzip to get `ghfetch.exe`, put it anywhere
3. Verify (optional but recommended):

```powershell
(Get-FileHash .\ghfetch-windows-x86_64.zip -Algorithm SHA256).Hash.ToLower()
# compare with the .sha256 file on the release page
```

To run `ghfetch` from any directory, add the folder to PATH:

```powershell
[Environment]::SetEnvironmentVariable("Path", $env:Path + ";D:\tools", "User")
# takes effect in newly opened terminals
```

### Linux

```bash
tar xzf ghfetch-linux-x86_64.tar.gz
chmod +x ghfetch
sudo mv ghfetch /usr/local/bin/   # optional
```

Runtime dependency is `libssl.so.3`, which means **Ubuntu 22.04+ / Debian 12+ / Fedora 36+**. Older distributions (e.g. Ubuntu 20.04) need to build from source.

### Build from source

```bash
# Debian / Ubuntu
sudo apt install build-essential pkg-config libssl-dev

# Fedora / RHEL
sudo dnf install gcc make pkg-config openssl-devel

cargo build --release
```

Output: `target/release/ghfetch` (`ghfetch.exe` on Windows).

### Verify

```bash
ghfetch --help
```

If you see the usage text, you're set.

---

## 3. First run

**Minimal working example — one command:**

```bash
ghfetch BurntSushi/ripgrep
```

It does four things in order: look up the latest release → pick the asset matching your OS and architecture → download over 16 parallel connections → save to the current directory.

A run looks roughly like this:

```
release 16.0.0 -> ripgrep-16.0.0-x86_64-pc-windows-msvc.zip (1.70 MB)
  edge 185.199.109.133  1.48 MB/s (1 conn)
  edge 185.199.111.133  920.11 KB/s (1 conn)
  edge 185.199.108.133  310.05 KB/s (1 conn)
  edge 185.199.110.133  unreachable
  ripgrep-16.0.0-x86_64-pc-windows-msvc.zip  1.70 MB  16 segment(s)  ranged  archive
    0.8%    14.80 KB / 1.70 MB      123.24 KB/s
   53.0%     1.13 MB / 1.70 MB        3.47 MB/s
  100.0%     1.70 MB / 1.70 MB     avg  1.75 MB/s
  saved to ripgrep-16.0.0-x86_64-pc-windows-msvc.zip
```

**Line by line:**

| Line | Meaning |
|---|---|
| `release 16.0.0 -> xxx.zip` | Release version found, and the asset finally selected |
| `source ip` progress bar | Progress of the CDN source probe; a `=` band scrolls back and forth inside `[ ]` while the candidate count advances, then the `edge` results are printed line by line |
| `edge 185.199.x.x  1.48 MB/s (1 conn)` | Single-connection probe speed per CDN edge; `(1 conn)` is a reminder that this is not your final speed |
| `edge ... unreachable` | Edge not reachable at this moment; shown only, never given work |
| `16 segment(s)  ranged  archive` | Splits into 16 parallel segments; `ranged` means the server supports byte ranges, `single-stream` means it does not; `auto` mode also shows `auto: 8 conn, archive` |
| Download progress bar | Refreshes every 60 ms, speed is smoothed |
| `avg 1.75 MB/s` | Average speed over the whole download (not the peak) |
| `saved to ...` | Final file location |

The progress bar redraws **on the same line**, so when it finishes you usually only see the last frame `100.0%` plus `avg`. That is normal.

**A specific version:**

```bash
ghfetch neovim/neovim@v0.10.2 -a win64
```

**A direct URL (no API):**

```bash
ghfetch https://github.com/BurntSushi/ripgrep/releases/download/16.0.0/ripgrep-16.0.0-x86_64-pc-windows-msvc.zip
```

---

## 4. Options in detail

```
ghfetch <target> [options]
```

### 4.1 target (required, one of three)

| Form | Behavior |
|---|---|
| `owner/repo` | Latest release |
| `owner/repo@tag` | A specific tag |
| `https://...` | Download this URL directly, skipping the API and asset picking |

The URL form consumes no API quota and is immune to anonymous rate limiting. It is the most robust mode.

### 4.2 `-o, --output <path>`

Where the file lands. **The meaning depends on whether the path already exists as a directory:**

| Case | Result |
|---|---|
| `-o D:\setup` (`D:\setup` exists and is a directory) | `D:\setup\ripgrep-....zip` |
| `-o D:\setup` (does not exist) | Creates a file literally named `setup` ❗ |
| `-o D:\a\b\x.zip` | Saves as `x.zip`, creating `D:\a\b\` automatically |
| URL mode without `-o` | Saved to the current directory |

**The most common trap**: you want files in `D:\setup` but the directory doesn't exist yet — you get an extensionless file named `setup`. Create the directory first.

### 4.3 `-j, --jobs <n|auto>`

Parallel connections, default **16**, minimum 1; `-j auto` chooses by total file size.

`auto` tiers:

| File size | Connections |
|---|---|
| Below 512 KiB | 2 |
| 512 KiB to under 1 MiB | 4 |
| 1 to under 8 MiB | 8 |
| 8 to under 64 MiB | 16 |
| 64 to under 256 MiB | 24 |
| 256 MiB and above | 32 |

A manual `-j <n>` still caps the count at `n`. The actual segment count is chosen from **file size, asset kind, and the connection cap**: segments = min(connection cap, ceil(size / minimum segment size for the kind)). Only servers with `Range` support split in parallel; otherwise it is a single stream. Minimum segment sizes: archives and generic files 64 KiB, installers and binaries 128 KiB, disk images 256 KiB. Segment count is independent of CDN edge count and is never fixed at four.

This is the only source of speed — GitHub throttles **each connection** to roughly 100 KB/s, so 16 connections is what gets you to 1.5–1.8 MB/s. Don't blindly max it out:

| Connections | Suitable for |
|---|---|
| 4–8 | Small files (< 2 MB), unstable networks |
| 16 | Default, fine for daily use |
| 24–32 | Large files (> 100 MB) on a network that can take it |

Sustained 32+ connections triggers 403/429, usually recovering within a few minutes.

### 4.4 `-a, --asset <keyword>`

A **substring filter** on asset names (case-insensitive). It filters, it does not force-pick: filtered assets are still ranked by score, so:

```bash
ghfetch neovim/neovim -a win64     # pick the best among win64-related assets
```

A wrong keyword yields `no asset matches "xxx"` — use `-l` first to see real names.

### 4.5 `-l, --list`

List assets without downloading:

```bash
ghfetch sharkdp/fd -l
```

```
release v10.5.2
     1.41 MB  fd-musl_10.5.2_amd64.deb
     1.67 MB  fd-v10.5.2-x86_64-unknown-linux-gnu.tar.gz
     1.72 MB  fd-v10.5.2-x86_64-unknown-linux-musl.tar.gz
     ...
```

When you don't know asset names or what to pass to `-a`, start here.

### 4.6 `-m, --mirror`

Force public mirrors (`gh-proxy.com`, `ghfast.top`) without trying direct connections.

Use only when direct access is completely broken. Mirror quality varies; it is usually slower than direct and is a fallback, not a primary path.

### 4.7 `-e, --edge <IP>`

Pin connections to a specific CDN edge, skipping auto-probing.

```bash
ghfetch BurntSushi/ripgrep -e 185.199.109.133
```

Use it when you already know a fast IP. The tradeoff: **no automatic edge hopping** — if that edge degrades, everything slows with it. Not needed day to day.

### 4.8 `-f, --force`

When the output file already exists with a size matching the remote, the download is skipped entirely.

`-f` ignores the local file and downloads again. Use it when you suspect the local copy is corrupt, or when a remote asset was replaced under the same name.

### 4.9 `-q, --quiet`

Silent: no `release -> asset` line, no progress bar, no ASCII banner, errors only.

Stdout still gets one line with the final path, so it composes with command substitution:

```bash
BIN=$(ghfetch BurntSushi/ripgrep -q -o bin)
```

Good for scripts and CI.

### 4.10 Exit codes

| Code | Meaning | What to do |
| --- | --- | --- |
| `0` | success | — |
| `1` | usage or local error | fix the command, check the disk |
| `2` | network or transfer failure | safe to retry |
| `3` | release or asset not found | retrying won't help, run `-l` |

In CI this separates "wait and retry" from "the config is wrong":

```bash
ghfetch owner/repo -q -o dist || {
  code=$?
  [ "$code" = 2 ] && echo "network, retrying" && exec ghfetch owner/repo -q -o dist
  exit "$code"
}
```

### 4.11 `-h, --help`

Print help.

### 4.12 Double-click

Double-clicking the exe with no arguments prints help and waits for Enter, so the window doesn't vanish.

---

## 5. Environment variables

| Variable | Effect | When it matters |
|---|---|---|
| `GITHUB_TOKEN` | Raises API quota from **60/h** to **5000/h** | Datacenters, cloud hosts, shared office egress, batch scripts |
| `GHFETCH_SHOW=1` | Force the progress bar when stderr is redirected or piped | CI logs or redirected output where you still want progress |
| `GHFETCH_DIAG=1` | Print per-segment read counts, `avg KB/read`, elapsed time, KB/s, and source-failure/requeue events | Diagnosing "why is it slow" |
| `GHFETCH_NO_CLEAR=1` | Skip the startup screen clear, keep earlier output in view | Comparing against output from the previous command |
| `GHFETCH_ASCII=1` | Use plain ASCII for the banner and bar (`____` and `#`) | Your terminal renders `░ █ ━` double-width and the layout breaks |

Setting them:

```powershell
# Windows PowerShell (current session)
$env:GITHUB_TOKEN = "ghp_xxx"

# Permanent
[Environment]::SetEnvironmentVariable("GITHUB_TOKEN", "ghp_xxx", "User")
```

```bash
# Linux (current session)
export GITHUB_TOKEN=ghp_xxx

# Permanent: add to ~/.bashrc
```

**About the token**: read-only access is enough; a classic token works. It is an API quota credential — never commit it.

---

## 6. Common recipes

**Download into a directory (create it first):**

```powershell
New-Item -ItemType Directory -Force D:\setup | Out-Null
.\ghfetch.exe git-for-windows/git -a 64-bit -o D:\setup -j 32
```

**Look before you download:**

```bash
ghfetch sharkdp/fd -l
ghfetch sharkdp/fd -a musl
```

**Max out for a large file:**

```bash
ghfetch neovim/neovim -a win64 -j 32
```

**In a script (quiet, explicit output):**

```bash
GITHUB_TOKEN=$TOKEN ghfetch owner/repo@v1.2.3 -q -o /opt/app/pkg.tar.gz
```

**Any direct link (not just GitHub):**

```bash
ghfetch https://cloud-images.ubuntu.com/minimal/releases/noble/release/ubuntu-24.04-minimal-cloudimg-amd64.img -j 16 -o D:\Images
```

Any static direct link works as long as the server supports `Range`. Measured on this 233 MB Ubuntu image: ~100 KB/s single-connection, **18.81 MB/s average** with `-j 16`, finished in 13.6 s.

**Resume after interruption:**

Rerun the **exact same** command. It reads existing segment lengths and continues from where it stopped, without re-downloading finished bytes.

---

## 7. Why it is fast

Three things are worth remembering:

1. **Many connections are the foundation.** GitHub throttles per connection, so single-connection tuning has a hard ceiling; `-j` is where speed comes from.
2. **Edge selection.** Before downloading it probes the DNS-resolved IPs plus four fixed CDN edges (`185.199.108-111.133`) concurrently, taking 16 KB each with an 800 ms hard cutoff while a `source ip` progress bar (a `=` band scrolling inside `[ ]`) tracks the probe. Only reachable edges enter the scheduler, starting with the fastest.
3. **Failed sources requeue.** All connections take ranges from one shared segment queue. If an edge fails to connect, returns a rate-limit/abnormal status, or a segment falls below 60 KB/s over a 3-second window on it, the unfinished range goes back into the queue with downloaded bytes kept and is picked up by the fastest healthy edge. If every edge is down, it cools down for 1 second and retries from the fastest; each segment gets at most 6 source attempts.

With `GHFETCH_DIAG=1` you can see source failures and requeues:

```
  seg 786432-917503: 42 KB/s on source 185.199.108.133, requeueing
```

---

## 8. Troubleshooting

| Symptom | Cause | Fix |
|---|---|---|
| `github api rate limited` | Anonymous API quota (60/h) exhausted | Set `GITHUB_TOKEN`, or use a direct asset URL |
| `http 403` / `http 429` | Too many connections, throttled | Wait a few minutes, drop `-j` to 8–16 |
| `cannot reach the download entry point` | Direct and all mirrors failed | Check network/DNS; make sure no accelerator or firewall is blocking |
| All `edge ... unreachable` | Probing found no reachable fixed edge | It falls back to system DNS and keeps trying; if that still fails, try `-e 185.199.109.133`, or `-m` for mirrors |
| Speed fluctuates | Edges themselves fluctuate | Normal; failed or slow edges hand unfinished ranges back to the fastest healthy edge, or pin a stable one with `-e` |
| `size mismatch` | Merged size doesn't match (very rare) | Delete the same-named `.ghp*` segment files and rerun |
| Wrong asset picked | Non-standard naming | `-l` to inspect names, then `-a` to specify |
| Double-click closes instantly | No-arg double-click waits for Enter | If it really closes, run it from a terminal to see the error |
| Got a large file with no extension | `-o` pointed at a non-existent directory | Create the directory first, or pass a full path with filename |

**Three steps when it feels slow:**

```bash
# 1. See actual per-segment speed
GHFETCH_DIAG=1 ghfetch owner/repo -j 8

# 2. Establish the single-connection baseline
GHFETCH_DIAG=1 ghfetch owner/repo -j 1

# 3. Try another edge / mirror
ghfetch owner/repo -e 185.199.108.133
ghfetch owner/repo -m
```

---

## 9. What it deliberately does not do

| Not done | Why |
|---|---|
| Proxy the browser | Would require a resident process, a listening port, possibly certificates — a 0.5 MB binary turns into a system component |
| Accelerate `git clone` | Clone is git protocol negotiation plus packfile generation, with no fixed length and nothing to `Range`-split; multi-connection gains drop to zero, and supporting it means reimplementing a git client |
| Modify hosts / system proxy | Fights other software, makes failures hard to attribute, and changes your system state |
| Accelerate cloud-drive downloads | That is circumventing someone else's rate policy — a different category entirely |
| macOS | Only Windows and Linux paths are actually verified in this codebase |

**The harder the boundary, the more trustworthy the tool.** It touches static file downloads and nothing else — never your system configuration.

---

## 10. FAQ

**Do I need `GITHUB_TOKEN`?**
No, but the anonymous API allows 60 lookups per hour. Plenty for grabbing a single package; recommended for batch scripts or shared egress IPs.

**Will it leave junk behind if interrupted?**
It leaves `name.ghp0`, `.ghp1`, … segment files. That is the basis of resumption. They are merged and deleted on success, kept on failure so you can rerun and resume.

**Does it guarantee the file hasn't been tampered with?**
It verifies length only (merged size must equal the server-declared length). **It does not compare SHA256 automatically.**

Also note: `.sha256` / `.sig` / `.asc` files are deliberately excluded from automatic asset picking (so a checksum never gets downloaded instead of the installer), which means `-a sha256` can never match. For strong verification, download the checksum separately in URL mode:

```bash
ghfetch https://github.com/owner/repo/releases/download/v1.2.3/pkg.tar.gz.sha256
ghfetch owner/repo                       # then the package
sha256sum -c pkg.tar.gz.sha256
```

**Will it overwrite my existing files?**
The final file is overwritten on a name collision; `.ghp*` segment files are reused — that is exactly how resumption works.

**Can it download several packages at once?**
One per invocation. Write a loop for batches.

**Do non-ASCII or space-containing paths work?**
Yes, just quote the path: `-o "D:\my files\x.zip"`.

---

When in doubt, run `ghfetch -l` and `GHFETCH_DIAG=1` first — those two answer most questions.

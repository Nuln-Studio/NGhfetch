use std::fs::{File, OpenOptions};
use std::io::{Read, Write};
use std::net::{IpAddr, SocketAddr, ToSocketAddrs};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::mpsc;
use std::sync::Arc;
use std::thread;
use std::time::{Duration, Instant};

const UA: &str = "Mozilla/5.0 (Windows NT 10.0; Win64; x64) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/131.0.0.0 Safari/537.36";

const MIRRORS: &[&str] = &["https://gh-proxy.com/", "https://ghfast.top/"];

const CDN_SUFFIX: &str = "githubusercontent.com";

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum AssetKind {
    Archive,
    Installer,
    DiskImage,
    Binary,
    Generic,
}

impl AssetKind {
    fn from_name(name: &str) -> AssetKind {
        let lower = name.to_ascii_lowercase();
        let base = lower.rsplit('/').next().unwrap_or(&lower);
        const ARCHIVE: &[&str] = &[
            ".zip", ".tar", ".tar.gz", ".tgz", ".tar.bz2", ".tbz2", ".tar.xz", ".txz",
            ".tar.zst", ".tzst", ".7z", ".rar", ".gz", ".bz2", ".xz", ".zst", ".lz4",
            ".whl", ".jar", ".war", ".nupkg", ".vsix",
        ];
        const INSTALLER: &[&str] = &[
            ".msi", ".msix", ".deb", ".rpm", ".apk", ".pkg", ".appimage", ".run", ".snap",
        ];
        const DISK_IMAGE: &[&str] = &[
            ".iso", ".img", ".raw", ".vhd", ".vhdx", ".vmdk", ".qcow2", ".wim", ".ffu",
        ];
        const BINARY: &[&str] = &[".exe", ".bin", ".elf", ".so", ".dll", ".dylib"];

        if ARCHIVE.iter().any(|suffix| base.ends_with(suffix)) {
            AssetKind::Archive
        } else if INSTALLER.iter().any(|suffix| base.ends_with(suffix)) {
            AssetKind::Installer
        } else if DISK_IMAGE.iter().any(|suffix| base.ends_with(suffix)) {
            AssetKind::DiskImage
        } else if BINARY.iter().any(|suffix| base.ends_with(suffix))
            || !base.contains('.')
        {
            AssetKind::Binary
        } else {
            AssetKind::Generic
        }
    }

    fn label(self) -> &'static str {
        match self {
            AssetKind::Archive => "archive",
            AssetKind::Installer => "installer",
            AssetKind::DiskImage => "disk-image",
            AssetKind::Binary => "binary",
            AssetKind::Generic => "generic",
        }
    }

    // Small enough to keep short files parallel, large enough to avoid a flood
    // of tiny range requests. The profile depends on the kind of payload.
    fn min_segment(self) -> u64 {
        match self {
            AssetKind::Archive => 64 * 1024,
            AssetKind::Installer => 128 * 1024,
            AssetKind::DiskImage => 256 * 1024,
            AssetKind::Binary => 128 * 1024,
            AssetKind::Generic => 64 * 1024,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Jobs {
    Fixed(u64),
    Auto,
}

impl Jobs {
    pub fn parse(value: &str) -> Result<Jobs, String> {
        if value.eq_ignore_ascii_case("auto") {
            return Ok(Jobs::Auto);
        }
        let jobs = value
            .parse::<u64>()
            .map_err(|_| format!("invalid --jobs value: {} (expected a number or auto)", value))?;
        if jobs == 0 {
            return Err("--jobs must be at least 1".to_string());
        }
        Ok(Jobs::Fixed(jobs))
    }

    pub fn resolve(self, total: u64) -> u64 {
        match self {
            Jobs::Fixed(n) => n.max(1),
            Jobs::Auto => auto_jobs(total),
        }
    }
}

pub fn auto_jobs(total: u64) -> u64 {
    const KIB: u64 = 1024;
    const MIB: u64 = 1024 * KIB;
    match total {
        t if t < 512 * KIB => 2,
        t if t < 1 * MIB => 4,
        t if t < 8 * MIB => 8,
        t if t < 64 * MIB => 16,
        t if t < 256 * MIB => 24,
        _ => 32,
    }
}

const CDN_EDGE_IPS: [&str; 4] = [
    "185.199.108.133",
    "185.199.109.133",
    "185.199.110.133",
    "185.199.111.133",
];

struct PinResolver {
    host: String,
    ip: IpAddr,
}

impl ureq::Resolver for PinResolver {
    fn resolve(&self, netloc: &str) -> std::io::Result<Vec<SocketAddr>> {
        let (h, port) = match netloc.rsplit_once(':') {
            Some((h, p)) => (h, p.trim_end_matches(']').parse::<u16>().unwrap_or(443)),
            None => (netloc, 443),
        };
        if h.eq_ignore_ascii_case(&self.host) {
            Ok(vec![SocketAddr::new(self.ip, port)])
        } else {
            netloc.to_socket_addrs().map(|it| it.collect())
        }
    }
}

fn host_of(url: &str) -> String {
    let rest = url.split("://").nth(1).unwrap_or("");
    let host = rest.split('/').next().unwrap_or("");
    match host.rsplit_once(':') {
        Some((h, _)) => h.to_string(),
        None => host.to_string(),
    }
}

fn client_to(host: &str, ip: IpAddr, redirects: u32, read_timeout: u64) -> ureq::Agent {
    let mut builder = ureq::AgentBuilder::new()
        .resolver(PinResolver {
            host: host.to_string(),
            ip,
        })
        .timeout_connect(Duration::from_secs(6))
        .timeout_read(Duration::from_secs(read_timeout))
        .redirects(redirects)
        .user_agent(UA);
    if let Ok(tls) = native_tls::TlsConnector::new() {
        builder = builder.tls_connector(Arc::new(tls));
    }
    builder.build()
}

fn probe_agent(host: &str, ip: IpAddr) -> ureq::Agent {
    let mut builder = ureq::AgentBuilder::new()
        .resolver(PinResolver {
            host: host.to_string(),
            ip,
        })
        .timeout_connect(Duration::from_millis(800))
        .timeout_read(Duration::from_millis(800))
        .redirects(0)
        .user_agent(UA);
    if let Ok(tls) = native_tls::TlsConnector::new() {
        builder = builder.tls_connector(Arc::new(tls));
    }
    builder.build()
}

fn score_ip(host: &str, url: &str, ip: IpAddr) -> Option<f64> {
    let agent = probe_agent(host, ip);
    let resp = agent
        .get(url)
        .set("Accept-Encoding", "identity")
        .set("Range", "bytes=0-16383")
        .call()
        .ok()?;
    let started = Instant::now();
    let mut reader = resp.into_reader();
    let mut buf = vec![0u8; 16 * 1024];
    let mut got = 0usize;
    while got < 16 * 1024 && started.elapsed() < Duration::from_millis(800) {
        match reader.read(&mut buf) {
            Ok(0) => break,
            Ok(n) => got += n,
            Err(_) => break,
        }
    }
    let dt = started.elapsed().as_secs_f64();
    if got < 8 * 1024 || dt <= 0.0 {
        return None;
    }
    Some(got as f64 / dt)
}

fn tick(msg: &str) {
    if ascii_bar() {
        crate::err_out(&format!("\r{:<44}", msg));
    } else {
        crate::err_out(&format!("\r{}\x1b[K", msg));
    }
}

fn probe_progress(done: usize, total: usize, ascii: bool) -> String {
    let pct = if total > 0 {
        (done as f64 / total as f64) * 100.0
    } else {
        100.0
    };
    format!("  source ip  {}  {:>3}/{}", bar_of(pct, ascii), done, total)
}

fn print_probe_bar(done: usize, total: usize) {
    let body = probe_progress(done, total, ascii_bar());
    if ascii_bar() {
        crate::err_out(&format!("\r{:<86}", body));
    } else {
        crate::err_out(&format!("\r{}\x1b[K", body));
    }
}

fn rank_ips(host: &str, url: &str, show: bool) -> Vec<IpAddr> {
    if show {
        tick("  probing cdn edges");
    }
    let mut cands: Vec<IpAddr> = Vec::new();
    if let Ok(addrs) = (host, 443u16).to_socket_addrs() {
        for a in addrs {
            if !cands.contains(&a.ip()) {
                cands.push(a.ip());
            }
        }
    }
    for s in CDN_EDGE_IPS {
        if let Ok(ip) = s.parse::<IpAddr>() {
            if !cands.contains(&ip) {
                cands.push(ip);
            }
        }
    }

    let (tx, rx) = mpsc::channel();
    for ip in cands.iter().copied() {
        let h = host.to_string();
        let u = url.to_string();
        let tx = tx.clone();
        thread::spawn(move || {
            let _ = tx.send((ip, score_ip(&h, &u, ip)));
        });
    }
    drop(tx);

    let total = cands.len();
    if show {
        print_probe_bar(0, total);
    }
    let mut scored: Vec<(IpAddr, f64)> = Vec::new();
    let mut unreachable: Vec<IpAddr> = Vec::new();
    let mut probed = 0usize;
    while probed < total {
        match rx.recv() {
            Ok((ip, score)) => {
                match score {
                    Some(s) => scored.push((ip, s)),
                    None => unreachable.push(ip),
                }
                probed += 1;
                if show {
                    print_probe_bar(probed, total);
                }
            }
            Err(_) => break,
        }
    }
    scored.sort_by(|a, b| b.1.partial_cmp(&a.1).unwrap_or(std::cmp::Ordering::Equal));

    if show {
        tick("");
        crate::err_out("\n");
        for (ip, s) in &scored {
            eprintln!(
                "  edge {:<16} {}/s (1 conn)",
                ip.to_string(),
                human(*s as u64)
            );
        }
        for ip in &unreachable {
            eprintln!("  edge {:<16} unreachable", ip.to_string());
        }
    }

    let mut out: Vec<IpAddr> = scored.into_iter().map(|(ip, _)| ip).collect();
    out.extend(unreachable);
    out
}

struct Target {
    url: String,
    total: u64,
    name: String,
    ranged: bool,
}

pub(crate) fn client(redirects: u32, read_timeout: u64) -> ureq::Agent {
    let mut builder = ureq::AgentBuilder::new()
        .timeout_connect(Duration::from_secs(10))
        .timeout_read(Duration::from_secs(read_timeout))
        .redirects(redirects)
        .user_agent(UA);
    if let Ok(tls) = native_tls::TlsConnector::new() {
        builder = builder.tls_connector(Arc::new(tls));
    }
    builder.build()
}

fn join_url(base: &str, loc: &str) -> String {
    if loc.starts_with("http://") || loc.starts_with("https://") {
        return loc.to_string();
    }
    let scheme_end = match base.find("://") {
        Some(p) => p + 3,
        None => return loc.to_string(),
    };
    let host_end = base[scheme_end..]
        .find('/')
        .map(|p| scheme_end + p)
        .unwrap_or(base.len());
    if loc.starts_with('/') {
        return format!("{}{}", &base[..host_end], loc);
    }
    match base.rfind('/') {
        Some(p) if p >= host_end => format!("{}/{}", &base[..p], loc),
        _ => format!("{}{}", &base[..host_end], loc),
    }
}

fn filename(cd: Option<&str>, url: &str) -> String {
    if let Some(cd) = cd {
        for key in ["filename*=UTF-8''", "filename*=", "filename="] {
            if let Some(pos) = cd.find(key) {
                let rest = &cd[pos + key.len()..];
                let raw = rest.split(';').next().unwrap_or("").trim();
                let name = raw.trim_matches('"').trim();
                if !name.is_empty() {
                    return name.replace("%20", " ");
                }
            }
        }
    }
    let bare = url.split('?').next().unwrap_or(url);
    let last = bare.rsplit('/').next().unwrap_or("");
    if last.is_empty() {
        "download.bin".to_string()
    } else {
        last.to_string()
    }
}

fn probe_once(url: &str) -> Result<Target, String> {
    let agent = client(0, 20);
    let mut cur = url.to_string();
    for _ in 0..10 {
        let resp = match agent
            .get(&cur)
            .set("Accept-Encoding", "identity")
            .set("Range", "bytes=0-0")
            .call()
        {
            Ok(r) => r,
            Err(ureq::Error::Status(code, r)) if (300..=399).contains(&code) => r,
            Err(ureq::Error::Status(403, _)) => {
                return Err("http 403, the entry point is rate limited; wait a moment or lower -j".to_string())
            }
            Err(ureq::Error::Status(429, _)) => {
                return Err("http 429, too many requests; wait a moment or lower -j".to_string())
            }
            Err(e) => return Err(e.to_string()),
        };
        if let Some(loc) = resp.header("location") {
            cur = join_url(&cur, loc);
            continue;
        }
        let ranged = resp.status() == 206;
        let total = resp
            .header("content-range")
            .and_then(|v| v.rsplit('/').next())
            .and_then(|v| v.trim().parse::<u64>().ok())
            .or_else(|| resp.header("content-length").and_then(|v| v.trim().parse().ok()))
            .ok_or_else(|| format!("unknown content length at {}", cur))?;
        let name = filename(resp.header("content-disposition"), &cur);
        return Ok(Target { url: cur, total, name, ranged });
    }
    Err("too many redirects".to_string())
}

fn probe(url: &str) -> Result<Target, String> {
    let mut last = String::new();
    for attempt in 0..2u64 {
        match probe_once(url) {
            Ok(t) => return Ok(t),
            Err(e) => {
                last = e;
                if attempt < 1 {
                    thread::sleep(Duration::from_millis(700));
                }
            }
        }
    }
    Err(last)
}

fn split(total: u64, jobs: u64, kind: AssetKind) -> Vec<(u64, u64)> {
    if total == 0 {
        return Vec::new();
    }
    let by_size = total.div_ceil(kind.min_segment()).max(1);
    let n = by_size.min(jobs.max(1));
    let chunk = total.div_ceil(n);
    let mut out = Vec::new();
    let mut start = 0u64;
    while start < total {
        let end = (start + chunk - 1).min(total - 1);
        out.push((start, end));
        start = end + 1;
    }
    out
}

fn part_path(base: &Path, index: usize) -> PathBuf {
    PathBuf::from(format!("{}.ghp{}", base.display(), index))
}

fn download_part(
    host: &str,
    url: &str,
    edges: &[IpAddr],
    start: u64,
    end: u64,
    path: &Path,
    counter: &AtomicU64,
) -> Result<(), String> {
    let want = end - start + 1;
    let initial = std::fs::metadata(path).map(|m| m.len()).unwrap_or(0).min(want);
    counter.fetch_add(initial, Ordering::Relaxed);
    if initial >= want {
        return Ok(());
    }
    let mut last_err = String::new();
    for attempt in 0..3u64 {
        let have = std::fs::metadata(path).map(|m| m.len()).unwrap_or(0).min(want);
        if have >= want {
            return Ok(());
        }
        let agent = match edges.get(attempt as usize % edges.len().max(1)) {
            Some(ip) if !edges.is_empty() => client_to(host, *ip, 5, 60),
            _ => client(5, 60),
        };
        let from = start + have;
        let resp = match agent
            .get(url)
            .set("Accept-Encoding", "identity")
            .set("Range", &format!("bytes={}-{}", from, end))
            .call()
        {
            Ok(r) => r,
            Err(e) => {
                last_err = e.to_string();
                thread::sleep(Duration::from_millis(400 * (attempt + 1)));
                continue;
            }
        };
        let status = resp.status();
        if status == 403 || status == 429 {
            last_err = format!("http {} (rate limited, wait or lower -j)", status);
            thread::sleep(Duration::from_millis(1500 * (attempt + 1)));
            continue;
        }
        if status != 206 && status != 200 {
            last_err = format!("http {}", status);
            thread::sleep(Duration::from_millis(400 * (attempt + 1)));
            continue;
        }
        let diag = std::env::var_os("GHFETCH_DIAG").is_some();
        let mut file = match OpenOptions::new().create(true).append(true).open(path) {
            Ok(f) => f,
            Err(e) => return Err(format!("{}: {}", path.display(), e)),
        };
        let mut reader = resp.into_reader();
        let mut buf = vec![0u8; 128 * 1024];
        let mut got = have;
        let mut stream_err: Option<String> = None;
        let mut reads = 0u64;
        let started = std::time::Instant::now();
        let can_hop = edges.len() > 1 && attempt + 1 < 3 && (want - have) > 128 * 1024;
        let mut mark_bytes = got;
        let mut mark_time = started;
        loop {
            match reader.read(&mut buf) {
                Ok(0) => break,
                Ok(n) => {
                    if let Err(e) = file.write_all(&buf[..n]) {
                        return Err(format!("{}: {}", path.display(), e));
                    }
                    got += n as u64;
                    reads += 1;
                    counter.fetch_add(n as u64, Ordering::Relaxed);
                    if can_hop && mark_time.elapsed() >= Duration::from_secs(3) {
                        let secs = mark_time.elapsed().as_secs_f64();
                        let rate = (got - mark_bytes) as f64 / 1024.0 / secs;
                        if rate < 60.0 {
                            if diag {
                                eprintln!(
                                    "  seg {}-{}: {:.0} KB/s on edge, hopping",
                                    start, end, rate
                                );
                            }
                            stream_err = Some(format!("{:.0} KB/s here, hopping edge", rate));
                            break;
                        }
                        mark_bytes = got;
                        mark_time = std::time::Instant::now();
                    }
                }
                Err(e) => {
                    stream_err = Some(e.to_string());
                    break;
                }
            }
        }
        let _ = file.flush();
        drop(file);
        if diag && reads > 0 {
            let secs = started.elapsed().as_secs_f64();
            let bytes = (got - have) as f64;
            eprintln!(
                "seg {}-{}: {} reads, avg {:.2} KB/read, {:.2}s, {:.0} KB/s",
                start,
                end,
                reads,
                bytes / reads as f64 / 1024.0,
                secs,
                bytes / 1024.0 / secs
            );
        }
        if got >= want {
            return Ok(());
        }
        last_err = stream_err.unwrap_or_else(|| format!("incomplete {} of {}", got, want));
        thread::sleep(Duration::from_millis(400 * (attempt + 1)));
    }
    Err(format!("segment {}-{}: {}", start, end, last_err))
}

fn bar_of(pct: f64, ascii: bool) -> String {
    const WIDTH: usize = 40;
    let filled = (((pct / 100.0) * WIDTH as f64).round() as usize).min(WIDTH);
    let (full, empty) = if ascii { ('#', '-') } else { ('\u{2501}', ' ') };
    let mut s = String::with_capacity(WIDTH * 3);
    for i in 0..WIDTH {
        s.push(if i < filled { full } else { empty });
    }
    s
}

fn pair_of(done: u64, total: u64) -> String {
    let million = total >= 1024 * 1024;
    let unit = if million { 1024.0 * 1024.0 } else { 1024.0 };
    let name = if million { "MB" } else { "KB" };
    format!(
        "{:>5.2}/{:>5.2} {}",
        done.min(total) as f64 / unit,
        total as f64 / unit,
        name
    )
}

fn eta_of(done: u64, total: u64, speed: u64) -> String {
    if done >= total {
        return "0:00".into();
    }
    if speed < 1024 {
        return "--:--".into();
    }
    let secs = (total - done) / speed;
    format!("{}:{:02}", secs / 60, secs % 60)
}

fn ascii_bar() -> bool {
    !crate::ANSI.load(Ordering::Relaxed) || std::env::var_os("GHFETCH_ASCII").is_some()
}

fn print_bar(pct: f64, done: u64, total: u64, speed: u64) {
    let body = format!(
        "  {} {} {:>9}/s eta {}",
        bar_of(pct, ascii_bar()),
        pair_of(done, total),
        human(speed),
        eta_of(done, total, speed)
    );
    if ascii_bar() {
        crate::err_out(&format!("\r{:<86}", body));
    } else {
        crate::err_out(&format!("\r{}\x1b[K", body));
    }
}

fn human(n: u64) -> String {
    const UNITS: [&str; 5] = ["B", "KB", "MB", "GB", "TB"];
    let mut value = n as f64;
    let mut idx = 0usize;
    while value >= 1024.0 && idx + 1 < UNITS.len() {
        value /= 1024.0;
        idx += 1;
    }
    if idx == 0 {
        format!("{} {}", n, UNITS[0])
    } else {
        format!("{:.2} {}", value, UNITS[idx])
    }
}

use std::io::IsTerminal;

pub fn install(
    url: &str,
    out: &Path,
    jobs: Jobs,
    use_mirror: bool,
    show: bool,
    forced_edge: Option<IpAddr>,
    force: bool,
) -> Result<PathBuf, String> {
    let show = show
        && (std::io::stderr().is_terminal() || std::env::var_os("GHFETCH_SHOW").is_some());
    let mut candidates: Vec<(String, bool)> = Vec::new();
    if !use_mirror {
        candidates.push((url.to_string(), false));
    }
    for m in MIRRORS {
        candidates.push((format!("{}{}", m, url), true));
    }
    let mut found: Option<Target> = None;
    let mut last_err = String::new();
    let mut fell_back = false;
    for (cand, is_mirror) in &candidates {
        if show {
            tick(if *is_mirror {
                "  probing mirror"
            } else {
                "  probing source"
            });
        }
        match probe(cand) {
            Ok(t) => {
                fell_back = *is_mirror && !use_mirror;
                found = Some(t);
                break;
            }
            Err(e) => last_err = e,
        }
    }
    if show {
        tick("");
        crate::err_out("\n");
    }
    if fell_back && show {
        eprintln!("  direct unreachable, falling back to mirror");
    }
    let target = found.ok_or_else(|| {
        format!(
            "cannot reach the download entry point (direct and all mirrors failed): {}\n  hint: check your network, or wait a moment and retry",
            last_err
        )
    })?;
    if target.total == 0 {
        return Err("remote reports zero length".to_string());
    }
    let out_path = if out.is_dir() {
        out.join(&target.name)
    } else {
        out.to_path_buf()
    };
    if !force {
        if let Ok(md) = std::fs::metadata(&out_path) {
            if md.is_file() && md.len() == target.total {
                if show {
                    eprintln!(
                        "  {} already complete, skipping (use --force to re-download)",
                        out_path.display()
                    );
                }
                return Ok(out_path);
            }
        }
    }
    if let Some(parent) = out_path.parent() {
        if !parent.as_os_str().is_empty() && !parent.exists() {
            std::fs::create_dir_all(parent).map_err(|e| format!("{}: {}", parent.display(), e))?;
        }
    }

    let dl_host = host_of(&target.url);
    let edges: Vec<IpAddr> = match forced_edge {
        Some(ip) => vec![ip],
        None => {
            if dl_host.ends_with(CDN_SUFFIX) {
                rank_ips(&dl_host, &target.url, show)
            } else {
                Vec::new()
            }
        }
    };

    let job_count = jobs.resolve(target.total);
    let kind = AssetKind::from_name(&target.name);
    let segments = if target.ranged {
        split(target.total, job_count, kind)
    } else {
        vec![(0u64, target.total - 1)]
    };
    if segments.is_empty() {
        return Err("nothing to download".to_string());
    }

    if show {
        eprintln!(
            "  {}  {}  {} segment(s)  {}",
            target.name,
            human(target.total),
            segments.len(),
            if target.ranged {
                match jobs {
                    Jobs::Auto => format!(
                        "ranged  auto: {} conn, {}",
                        job_count,
                        kind.label()
                    ),
                    Jobs::Fixed(_) => format!("ranged  {}", kind.label()),
                }
            } else {
                "single-stream".to_string()
            }
        );
    }

    let counter = Arc::new(AtomicU64::new(0));
    let stop = Arc::new(AtomicBool::new(false));
    let total = target.total;

    let run_started = Instant::now();
    if show {
        print_bar(0.0, 0, total, 0);
    }
    let display = if show {
        let c = counter.clone();
        let s = stop.clone();
        Some(thread::spawn(move || {
            let mut last_bytes = 0u64;
            let mut last_tick = Instant::now();
            let mut smooth = 0.0f64;
            loop {
                thread::sleep(Duration::from_millis(60));
                if s.load(Ordering::Relaxed) {
                    break;
                }
                let now_bytes = c.load(Ordering::Relaxed);
                let now = Instant::now();
                if now_bytes == 0 {
                    last_tick = now;
                    continue;
                }
                if now_bytes == last_bytes {
                    continue;
                }
                let dt = now.duration_since(last_tick).as_secs_f64();
                if dt > 0.0 {
                    let instant = (now_bytes.saturating_sub(last_bytes)) as f64 / dt;
                    smooth = if smooth <= 0.0 {
                        instant
                    } else {
                        smooth * 0.6 + instant * 0.4
                    };
                }
                last_bytes = now_bytes;
                last_tick = now;
                let pct = if total > 0 {
                    (now_bytes as f64 / total as f64) * 100.0
                } else {
                    0.0
                };
                print_bar(pct, now_bytes, total, smooth as u64);
            }
        }))
    } else {
        None
    };

    let mut handles = Vec::new();
    for (index, (start, end)) in segments.iter().enumerate() {
        let u = target.url.clone();
        let p = part_path(&out_path, index);
        let c = counter.clone();
        let (s, e) = (*start, *end);
        let host = dl_host.clone();
        let ed = edges.clone();
        handles.push(thread::spawn(move || {
            download_part(&host, &u, &ed, s, e, &p, &c)
        }));
        if segments.len() > 12 {
            thread::sleep(Duration::from_millis(30));
        }
    }

    let mut failure: Option<String> = None;
    for h in handles {
        match h.join() {
            Ok(Ok(())) => {}
            Ok(Err(e)) => {
                if failure.is_none() {
                    failure = Some(e);
                }
            }
            Err(_) => {
                if failure.is_none() {
                    failure = Some("worker terminated".to_string());
                }
            }
        }
    }
    stop.store(true, Ordering::Relaxed);
    if let Some(d) = display {
        let _ = d.join();
    }
    if show {
        let done = counter.load(Ordering::Relaxed).min(total);
        let secs = run_started.elapsed().as_secs_f64();
        let avg = if secs > 0.0 { done as f64 / secs } else { 0.0 };
        let pct = if total > 0 {
            done as f64 * 100.0 / total as f64
        } else {
            100.0
        };
        let body = format!(
            "  {} {} avg {:>9}/s",
            bar_of(pct, ascii_bar()),
            pair_of(done, total),
            human(avg as u64)
        );
        if ascii_bar() {
            crate::err_out(&format!("\r{:<86}\n", body));
        } else {
            crate::err_out(&format!("\r{}\x1b[K\n", body));
        }
    }
    if let Some(e) = failure {
        return Err(e);
    }

    let mut sink = File::create(&out_path).map_err(|e| format!("{}: {}", out_path.display(), e))?;
    for index in 0..segments.len() {
        let p = part_path(&out_path, index);
        let mut src = File::open(&p).map_err(|e| format!("{}: {}", p.display(), e))?;
        std::io::copy(&mut src, &mut sink).map_err(|e| format!("merge: {}", e))?;
        let _ = std::fs::remove_file(&p);
    }
    let _ = sink.flush();
    drop(sink);

    let written = std::fs::metadata(&out_path).map(|m| m.len()).unwrap_or(0);
    if written != target.total {
        return Err(format!(
            "size mismatch: got {} expected {}",
            written, target.total
        ));
    }
    if show {
        eprintln!("  saved to {}", out_path.display());
    }
    Ok(out_path)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_fixed_and_auto_jobs() {
        assert_eq!(Jobs::parse("auto"), Ok(Jobs::Auto));
        assert_eq!(Jobs::parse("AUTO"), Ok(Jobs::Auto));
        assert_eq!(Jobs::parse("32"), Ok(Jobs::Fixed(32)));
        assert!(Jobs::parse("0").is_err());
        assert!(Jobs::parse("-1").is_err());
        assert!(Jobs::parse("many").is_err());
    }

    #[test]
    fn auto_jobs_scales_with_file_size() {
        const KIB: u64 = 1024;
        const MIB: u64 = 1024 * KIB;
        assert_eq!(auto_jobs(64 * KIB), 2);
        assert_eq!(auto_jobs(512 * KIB - 1), 2);
        assert_eq!(auto_jobs(512 * KIB), 4);
        assert_eq!(auto_jobs(MIB - 1), 4);
        assert_eq!(auto_jobs(MIB), 8);
        assert_eq!(auto_jobs(8 * MIB - 1), 8);
        assert_eq!(auto_jobs(8 * MIB), 16);
        assert_eq!(auto_jobs(64 * MIB - 1), 16);
        assert_eq!(auto_jobs(64 * MIB), 24);
        assert_eq!(auto_jobs(256 * MIB - 1), 24);
        assert_eq!(auto_jobs(256 * MIB), 32);
    }

    #[test]
    fn detects_asset_kind_from_file_name() {
        assert_eq!(AssetKind::from_name("tool.tar.gz"), AssetKind::Archive);
        assert_eq!(AssetKind::from_name("TOOL.ZIP"), AssetKind::Archive);
        assert_eq!(AssetKind::from_name("tool-setup.msi"), AssetKind::Installer);
        assert_eq!(AssetKind::from_name("tool.AppImage"), AssetKind::Installer);
        assert_eq!(AssetKind::from_name("system.iso"), AssetKind::DiskImage);
        assert_eq!(AssetKind::from_name("tool.exe"), AssetKind::Binary);
        assert_eq!(AssetKind::from_name("ghfetch"), AssetKind::Binary);
        assert_eq!(AssetKind::from_name("notes.txt"), AssetKind::Generic);
    }

    #[test]
    fn split_uses_size_kind_and_job_cap() {
        let archive = split(2 * 1024 * 1024, 16, AssetKind::Archive);
        assert_eq!(archive.len(), 16);
        assert!(archive.len() > 4, "segment count must not be capped at four");

        assert_eq!(split(64 * 1024, 16, AssetKind::Archive).len(), 1);
        assert_eq!(split(256 * 1024, 16, AssetKind::Archive).len(), 4);
        assert_eq!(split(256 * 1024, 16, AssetKind::Installer).len(), 2);
        assert_eq!(split(1024 * 1024, 16, AssetKind::DiskImage).len(), 4);
        assert_eq!(split(2 * 1024 * 1024, 8, AssetKind::Archive).len(), 8);
        assert_eq!(split(2 * 1024 * 1024, 1, AssetKind::Archive).len(), 1);
    }

    #[test]
    fn split_covers_the_whole_file_without_gaps() {
        for kind in [
            AssetKind::Archive,
            AssetKind::Installer,
            AssetKind::DiskImage,
            AssetKind::Binary,
            AssetKind::Generic,
        ] {
            for total in [1u64, 65_537, 1_000_003, 9_437_183] {
                let parts = split(total, 16, kind);
                assert!(!parts.is_empty());
                assert_eq!(parts.first().unwrap().0, 0);
                assert_eq!(parts.last().unwrap().1, total - 1);
                for pair in parts.windows(2) {
                    assert_eq!(pair[0].1 + 1, pair[1].0);
                }
                let covered: u64 = parts.iter().map(|(s, e)| e - s + 1).sum();
                assert_eq!(covered, total);
            }
        }
    }

    #[test]
    fn probe_progress_shows_a_real_bar() {
        let partial = probe_progress(1, 5, true);
        assert!(partial.contains("########--------------------------------"));
        assert!(partial.contains("1/5"));
        let full = probe_progress(5, 5, true);
        assert!(full.contains(&"#".repeat(40)));
        assert!(full.contains("5/5"));
    }
}

use serde::Deserialize;
use std::env;

const UA_API: &str = "ghfetch/0.1";

#[derive(Deserialize)]
struct Release {
    tag_name: String,
    assets: Vec<RawAsset>,
}

#[derive(Deserialize)]
struct RawAsset {
    name: String,
    size: u64,
    browser_download_url: String,
}

pub struct Asset {
    pub name: String,
    pub size: u64,
    pub url: String,
}

fn split_spec(spec: &str) -> Result<(String, Option<String>), String> {
    let (repo, tag) = match spec.split_once('@') {
        Some((r, t)) => (r.trim().to_string(), Some(t.trim().to_string())),
        None => (spec.trim().to_string(), None),
    };
    if !repo.contains('/') || repo.starts_with('/') || repo.ends_with('/') {
        return Err(format!("invalid repository spec: {} (expected owner/repo)", repo));
    }
    Ok((repo, tag))
}

pub fn resolve(spec: &str) -> Result<(String, Vec<Asset>), crate::Fail> {
    let (repo, tag) = split_spec(spec)?;
    let url = match tag {
        Some(t) => format!("https://api.github.com/repos/{}/releases/tags/{}", repo, t),
        None => format!("https://api.github.com/repos/{}/releases/latest", repo),
    };
    let agent = crate::fetch::client(2, 30);
    let mut req = agent
        .get(&url)
        .set("User-Agent", UA_API)
        .set("Accept", "application/vnd.github+json");
    if let Ok(token) = env::var("GITHUB_TOKEN") {
        if !token.trim().is_empty() {
            req = req.set("Authorization", &format!("Bearer {}", token.trim()));
        }
    }
    let resp = req.call().map_err(|e| match e {
        ureq::Error::Status(404, _) => {
            crate::Fail::notfound(format!("release not found for {} (check tag or repo name)", repo))
        }
        ureq::Error::Status(403, _) => {
            crate::Fail::net("github api rate limited, set GITHUB_TOKEN to raise the quota")
        }
        other => crate::Fail::net(format!("github api: {}", other)),
    })?;
    let body = resp
        .into_string()
        .map_err(|e| crate::Fail::net(format!("read api body: {}", e)))?;
    let rel: Release = serde_json::from_str(&body)
        .map_err(|e| crate::Fail::net(format!("parse api body: {}", e)))?;
    let assets = rel
        .assets
        .into_iter()
        .map(|a| Asset { name: a.name, size: a.size, url: a.browser_download_url })
        .collect();
    Ok((rel.tag_name, assets))
}

fn os_score(n: &str) -> i32 {
    let win = n.contains("windows") || n.contains("win64") || n.contains("win32") || n.contains("win-") || n.contains("mingw") || n.contains("msvc");
    let mac = n.contains("darwin") || n.contains("macos") || n.contains("apple") || n.contains("osx");
    let linux = n.contains("linux") || n.contains("musl") || n.contains("deb") || n.contains("rpm") || n.contains("appimage");
    if cfg!(windows) {
        if mac || linux {
            -200
        } else if win {
            60
        } else {
            0
        }
    } else if cfg!(target_os = "linux") {
        if win || mac {
            -200
        } else if linux {
            60
        } else {
            0
        }
    } else {
        -200
    }
}

fn arch_score(n: &str) -> i32 {
    let mine: &[&str] = if cfg!(target_arch = "x86_64") {
        &["x86_64", "x64", "amd64", "x86-64"]
    } else if cfg!(target_arch = "aarch64") {
        &["aarch64", "arm64"]
    } else if cfg!(target_arch = "x86") {
        &["i686", "i386", "x86-32"]
    } else {
        &[]
    };
    let others: &[&str] = if cfg!(target_arch = "x86_64") {
        &["aarch64", "arm64", "armv7", "armhf", "i686", "riscv", "s390x", "ppc"]
    } else if cfg!(target_arch = "aarch64") {
        &["x86_64", "x64", "amd64", "i686", "riscv", "s390x"]
    } else {
        &["aarch64", "arm64", "armv7", "riscv", "s390x"]
    };
    if mine.iter().any(|k| n.contains(k)) {
        40
    } else if others.iter().any(|k| n.contains(k)) {
        -80
    } else {
        0
    }
}

fn score(name: &str, keyword: Option<&str>) -> i32 {
    let n = name.to_ascii_lowercase();
    if n.ends_with(".sha256")
        || n.ends_with(".sha256sum")
        || n.ends_with(".md5")
        || n.ends_with(".sig")
        || n.ends_with(".asc")
        || n.ends_with(".txt")
        || n.ends_with(".json")
        || n.contains("source code")
        || n.contains("source-code")
        || n.contains("src.tar")
        || n.contains("src.zip")
    {
        return i32::MIN;
    }
    if let Some(k) = keyword {
        if !n.contains(&k.to_ascii_lowercase()) {
            return i32::MIN;
        }
    }
    let mut s = os_score(&n) + arch_score(&n);
    if n.contains("msvc") {
        s += 20;
    }
    if n.contains("static") || n.contains("portable") {
        s += 8;
    }
    if cfg!(target_os = "linux") && n.contains("musl") {
        s += 6;
    }
    if n.contains("setup") || n.contains("installer") {
        s += 5;
    }
    let prefer_tar = cfg!(target_os = "linux");
    if n.ends_with(".zip") {
        s += if prefer_tar { 2 } else { 12 };
    } else if n.ends_with(".tar.gz") || n.ends_with(".tar.xz") || n.ends_with(".tgz") {
        s += if prefer_tar { 12 } else { 4 };
    } else if n.ends_with(".exe") || n.ends_with(".msi") || n.ends_with(".7z") {
        s += 10;
    }
    s
}

pub fn pick<'a>(assets: &'a [Asset], keyword: Option<&str>) -> Result<&'a Asset, crate::Fail> {
    let mut best: Option<(&Asset, i32)> = None;
    for a in assets {
        let s = score(&a.name, keyword);
        if s == i32::MIN {
            continue;
        }
        let better = match best {
            Some((_, bs)) => s > bs,
            None => true,
        };
        if better {
            best = Some((a, s));
        }
    }
    match best {
        Some((a, _)) => Ok(a),
        None => Err(crate::Fail::notfound(match keyword {
            Some(k) => format!("no asset matches \"{}\", run with --list to inspect", k),
            None => "no suitable asset found, run with --list to inspect".to_string(),
        })),
    }
}

mod fetch;
mod github;

#[cfg(not(any(windows, target_os = "linux")))]
compile_error!("ghfetch only supports Windows and Linux");

use std::env;
use std::io::IsTerminal;
use std::path::PathBuf;
use std::process::ExitCode;
use std::sync::atomic::AtomicBool;

pub(crate) static ANSI: AtomicBool = AtomicBool::new(false);

const BANNER: &str = r#"
░█▀▀░█░█░█▀▀░█▀▀░▀█▀░█▀▀░█░█
░█░█░█▀█░█▀▀░█▀▀░░█░░█░░░█▀█
░▀▀▀░▀░▀░▀░░░▀▀▀░░▀░░▀▀▀░▀░▀
"#;

const BANNER_PLAIN: &str = r#"
  ____   _   _   _____   _____   _____    ____   _   _
 / ___| | | | | |  ___| | ____| |_   _|  / ___| | | | |
| |  _  | |_| | | |_    |  _|     | |   | |     | |_| |
| |_| | |  _  | |  _|   | |___    | |   | |___  |  _  |
 \____| |_| |_| |_|     |_____|   |_|    \____| |_| |_|
"#;

fn banner() -> &'static str {
    if std::env::var_os("GHFETCH_ASCII").is_some() {
        BANNER_PLAIN
    } else {
        BANNER
    }
}

const HELP: &str = "\
ghfetch - lightweight parallel downloader for GitHub release assets

USAGE:
    ghfetch <target> [options]

TARGET:
    owner/repo                     newest release of the repository
    owner/repo@tag                 release by tag name
    <release asset url>            download a url directly

OPTIONS:
    -o, --output <path>            output file or directory (default: asset name)
    -j, --jobs <n>                 parallel connections (default: 16)
    -a, --asset <keyword>          pick asset whose name contains keyword
    -l, --list                     list assets of the release and exit
    -m, --mirror                   force mirror mode, skip direct connection
    -e, --edge <ip>                pin the cdn edge ip instead of auto-probing
    -f, --force                    re-download even if the output already exists
    -q, --quiet                    suppress progress, print only the final path
    -h, --help                     show this help

ENVIRONMENT:
    GITHUB_TOKEN                   raises the api quota from 60 to 5000 per hour

NOTES:
    direct connection is tried first; if it fails, public mirrors are used automatically.
    note that github release downloads are throttled per connection, so -j is what
    actually gives you speed.

EXAMPLES:
    ghfetch BurntSushi/ripgrep
    ghfetch BurntSushi/ripgrep@14.1.1 -a windows
    ghfetch git-for-windows/git -a 64-bit -o D:\\setup -j 32
    ghfetch https://github.com/BurntSushi/ripgrep/releases/download/14.1.1/ripgrep-14.1.1-x86_64-pc-windows-msvc.zip

EXIT CODES:
    0  success
    1  usage or local error
    2  network or transfer failure (safe to retry)
    3  release or asset not found (retrying will not help)
";

struct Opt {
    target: String,
    output: Option<PathBuf>,
    jobs: u64,
    asset: Option<String>,
    list: bool,
    mirror: bool,
    quiet: bool,
    force: bool,
    edge: Option<std::net::IpAddr>,
}

impl Opt {
    fn parse(args: &[String]) -> Result<Opt, String> {
        let mut target: Option<String> = None;
        let mut output: Option<PathBuf> = None;
        let mut jobs = 16u64;
        let mut asset: Option<String> = None;
        let mut list = false;
        let mut mirror = false;
        let mut quiet = false;
        let mut force = false;
        let mut edge: Option<std::net::IpAddr> = None;
        let mut i = 0usize;
        while i < args.len() {
            let arg = args[i].as_str();
            match arg {
                "-h" | "--help" => {
                    print!("{}", HELP);
                    std::process::exit(0);
                }
                "-o" | "--output" => {
                    i += 1;
                    let v = args.get(i).ok_or_else(|| "missing value for --output".to_string())?;
                    output = Some(PathBuf::from(v));
                }
                "-j" | "--jobs" => {
                    i += 1;
                    let v = args.get(i).ok_or_else(|| "missing value for --jobs".to_string())?;
                    jobs = v.parse::<u64>().map_err(|_| format!("invalid --jobs value: {}", v))?;
                    if jobs == 0 {
                        return Err("--jobs must be at least 1".to_string());
                    }
                }
                "-a" | "--asset" => {
                    i += 1;
                    let v = args.get(i).ok_or_else(|| "missing value for --asset".to_string())?;
                    asset = Some(v.clone());
                }
                "-l" | "--list" => list = true,
                "-m" | "--mirror" => mirror = true,
                "-e" | "--edge" => {
                    i += 1;
                    let v = args.get(i).ok_or_else(|| "missing value for --edge".to_string())?;
                    edge = Some(
                        v.parse::<std::net::IpAddr>()
                            .map_err(|_| format!("invalid --edge ip: {}", v))?,
                    );
                }
                "-q" | "--quiet" => quiet = true,
                "-f" | "--force" => force = true,
                other if other.starts_with('-') => {
                    return Err(format!("unknown option: {} (see --help)", other));
                }
                other => {
                    if target.is_some() {
                        return Err(format!("unexpected extra argument: {}", other));
                    }
                    target = Some(other.to_string());
                }
            }
            i += 1;
        }
        match target {
            Some(target) => Ok(Opt { target, output, jobs, asset, list, mirror, quiet, force, edge }),
            None => Err("no target given (see --help)".to_string()),
        }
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

struct Fail {
    code: u8,
    msg: String,
}

impl Fail {
    fn net(msg: impl Into<String>) -> Fail {
        Fail { code: 2, msg: msg.into() }
    }
    fn notfound(msg: impl Into<String>) -> Fail {
        Fail { code: 3, msg: msg.into() }
    }
}

impl From<String> for Fail {
    fn from(msg: String) -> Fail {
        Fail { code: 1, msg }
    }
}

#[cfg(windows)]
pub(crate) fn vt_ready() -> bool {
    use std::os::windows::io::AsRawHandle;
    const ENABLE_VIRTUAL_TERMINAL_PROCESSING: u32 = 0x0004;
    unsafe extern "system" {
        fn GetConsoleMode(handle: *mut std::ffi::c_void, mode: *mut u32) -> i32;
        fn SetConsoleMode(handle: *mut std::ffi::c_void, mode: u32) -> i32;
    }
    let handle = std::io::stderr().as_raw_handle() as *mut std::ffi::c_void;
    let mut mode = 0u32;
    unsafe {
        if GetConsoleMode(handle, &mut mode) == 0 {
            return false;
        }
        if mode & ENABLE_VIRTUAL_TERMINAL_PROCESSING != 0 {
            return true;
        }
        SetConsoleMode(handle, mode | ENABLE_VIRTUAL_TERMINAL_PROCESSING) != 0
    }
}

#[cfg(not(windows))]
pub(crate) fn vt_ready() -> bool {
    true
}

#[cfg(windows)]
pub(crate) fn err_out(s: &str) {
    use std::os::windows::io::AsRawHandle;
    unsafe extern "system" {
        fn WriteConsoleW(
            handle: *mut std::ffi::c_void,
            buf: *const u16,
            len: u32,
            written: *mut u32,
            reserved: *mut std::ffi::c_void,
        ) -> i32;
    }
    let handle = std::io::stderr().as_raw_handle() as *mut std::ffi::c_void;
    let wide: Vec<u16> = s.encode_utf16().collect();
    let mut written = 0u32;
    let ok = unsafe {
        WriteConsoleW(
            handle,
            wide.as_ptr(),
            wide.len() as u32,
            &mut written,
            std::ptr::null_mut(),
        )
    };
    if ok == 0 {
        eprint!("{}", s);
    }
}

#[cfg(not(windows))]
pub(crate) fn err_out(s: &str) {
    eprint!("{}", s);
}

fn clear_screen() {
    if std::env::var_os("GHFETCH_NO_CLEAR").is_some() {
        return;
    }
    eprint!("\x1b[2J\x1b[3J\x1b[H");
}

fn run(args: &[String]) -> Result<(), Fail> {
    let opt = Opt::parse(args)?;
    let show = !opt.quiet
        && (std::io::stderr().is_terminal() || std::env::var_os("GHFETCH_SHOW").is_some());
    if show && !opt.list {
        let ansi = vt_ready();
        ANSI.store(ansi, std::sync::atomic::Ordering::Relaxed);
        if ansi {
            clear_screen();
        }
        err_out(&format!("{}\n", banner()));
    }

    if opt.target.starts_with("http://") || opt.target.starts_with("https://") {
        let out = opt.output.clone().unwrap_or_else(|| PathBuf::from("."));
        let path = fetch::install(
            &opt.target,
            &out,
            opt.jobs,
            opt.mirror,
            !opt.quiet,
            opt.edge,
            opt.force,
        )
        .map_err(Fail::net)?;
        if opt.quiet {
            println!("{}", path.display());
        }
        return Ok(());
    }

    let (tag, assets) = github::resolve(&opt.target)?;
    if assets.is_empty() {
        return Err(Fail::notfound(format!("release {} has no assets", tag)));
    }
    if opt.list {
        println!("release {}", tag);
        for a in &assets {
            println!("  {:>10}  {}", human(a.size), a.name);
        }
        return Ok(());
    }

    let chosen = github::pick(&assets, opt.asset.as_deref())?;
    if !opt.quiet {
        println!("release {} -> {} ({})", tag, chosen.name, human(chosen.size));
    }
    let out = match &opt.output {
        Some(p) => {
            if p.is_dir() {
                p.join(&chosen.name)
            } else {
                p.clone()
            }
        }
        None => PathBuf::from(&chosen.name),
    };
    let path = fetch::install(
        &chosen.url,
        &out,
        opt.jobs,
        opt.mirror,
        !opt.quiet,
        opt.edge,
        opt.force,
    )
    .map_err(Fail::net)?;
    if opt.quiet {
        println!("{}", path.display());
    }
    Ok(())
}

#[cfg(windows)]
fn attached_consoles() -> u32 {
    unsafe extern "system" {
        fn GetConsoleProcessList(list: *mut u32, count: u32) -> u32;
    }
    let mut buf = [0u32; 8];
    unsafe { GetConsoleProcessList(buf.as_mut_ptr(), 8) }
}

#[cfg(not(windows))]
fn attached_consoles() -> u32 {
    2
}

fn launched_by_double_click() -> bool {
    attached_consoles() <= 1
}

fn hold_window() {
    if launched_by_double_click() {
        println!();
        println!("press Enter to exit");
        let mut line = String::new();
        let _ = std::io::stdin().read_line(&mut line);
    }
}

fn main() -> ExitCode {
    let args: Vec<String> = env::args().skip(1).collect();
    if args.is_empty() {
        print!("{}", HELP);
        println!("tip: run this from a terminal, or drag a release url onto the exe");
        hold_window();
        return ExitCode::SUCCESS;
    }
    match run(&args) {
        Ok(()) => {
            hold_window();
            ExitCode::SUCCESS
        }
        Err(e) => {
            eprintln!("error: {}", e.msg);
            hold_window();
            ExitCode::from(e.code)
        }
    }
}

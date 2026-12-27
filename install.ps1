param(
    [string]$Version = "latest",
    [string]$InstallDir = "$env:LOCALAPPDATA\Programs\NgHfetch",
    [switch]$NoPath
)

$ErrorActionPreference = "Stop"
[Net.ServicePointManager]::SecurityProtocol = [Net.ServicePointManager]::SecurityProtocol -bor [Net.SecurityProtocolType]::Tls12

$Repo = "Nuln-Studio/NGhfetch"
$Mirror = "https://gh-proxy.com/"
$Bin = "ghfetch.exe"

function Write-Info($msg) { Write-Host "  $msg" }

$archRaw = if ($env:PROCESSOR_ARCHITEW6432) { $env:PROCESSOR_ARCHITEW6432 } else { $env:PROCESSOR_ARCHITECTURE }
if ($archRaw -ne "AMD64") { throw "unsupported architecture: $archRaw" }
Write-Info "arch: x86_64"

if ($Version -eq "latest") {
    try {
        $rel = Invoke-RestMethod -UseBasicParsing -Uri "https://api.github.com/repos/$Repo/releases/latest" -TimeoutSec 20
        $tag = $rel.tag_name
    } catch {
        throw "cannot query latest release; pass -Version v0.1.0"
    }
} else {
    $tag = $Version
}
if (-not $tag) { throw "cannot resolve version" }
Write-Info "version: $tag"

$asset = "ghfetch-windows-x86_64.zip"
$base = "https://github.com/$Repo/releases/download/$tag"
$tmp = Join-Path ([IO.Path]::GetTempPath()) ("ghfetch-" + [guid]::NewGuid().ToString("N"))
New-Item -ItemType Directory -Path $tmp | Out-Null

function Save-Asset($url, $out) {
    try {
        Invoke-WebRequest -UseBasicParsing -Uri $url -OutFile $out -TimeoutSec 120
        return $true
    } catch {
        Remove-Item -LiteralPath $out -Force -ErrorAction SilentlyContinue
        return $false
    }
}

try {
    $zip = Join-Path $tmp $asset
    if (Save-Asset "$base/$asset" $zip) {
        Write-Info "downloaded: $asset"
    } elseif (Save-Asset "$Mirror$base/$asset" $zip) {
        Write-Info "downloaded: $asset (via mirror)"
    } else {
        throw "download failed: $base/$asset"
    }

    $sumPath = Join-Path $tmp "sums"
    if ((Save-Asset "$base/$asset.sha256" $sumPath) -or (Save-Asset "$Mirror$base/$asset.sha256" $sumPath)) {
        $expected = ((Get-Content -LiteralPath $sumPath -Raw) -split '\s+')[0].ToLower()
        $actual = (Get-FileHash -LiteralPath $zip -Algorithm SHA256).Hash.ToLower()
        if ($expected -ne $actual) { throw "checksum mismatch, aborting" }
        Write-Info "sha256: ok"
    } else {
        Write-Info "sha256: not published, skipped"
    }

    Expand-Archive -LiteralPath $zip -DestinationPath $tmp -Force
    $exe = Join-Path $tmp $Bin
    if (-not (Test-Path -LiteralPath $exe)) { throw "archive does not contain $Bin" }

    New-Item -ItemType Directory -Path $InstallDir -Force | Out-Null
    $target = Join-Path $InstallDir $Bin
    Copy-Item -LiteralPath $exe -Destination $target -Force
    Write-Info "installed: $target"

    if (-not $NoPath) {
        $userPath = [Environment]::GetEnvironmentVariable("Path", "User")
        $parts = @($userPath -split ';' | Where-Object { $_ -ne "" })
        if ($parts -notcontains $InstallDir) {
            $newPath = if ($userPath) { "$userPath;$InstallDir" } else { $InstallDir }
            [Environment]::SetEnvironmentVariable("Path", $newPath, "User")
            Write-Info "PATH: added to user PATH (restart shell to apply)"
        } else {
            Write-Info "PATH: already present"
        }
    }

    Write-Info "try: ghfetch BurntSushi/ripgrep"
} finally {
    Remove-Item -LiteralPath $tmp -Recurse -Force -ErrorAction SilentlyContinue
}

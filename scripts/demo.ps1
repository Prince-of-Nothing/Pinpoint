# scripts/demo.ps1 - start Pinpoint for a demo with one command.
#
#   powershell -ExecutionPolicy Bypass -File scripts/demo.ps1
#
# What it does:
#   1. Builds pinpoint-server into data\target if the binary is missing (or with -Rebuild).
#   2. Starts it on http://127.0.0.1:8080 in memory (no Docker, no database).
#      Data is lost when the server stops, which is what a demo wants.
#   3. Serves the Moldova offline pack from dist\offline\moldova when that folder exists,
#      so "Install Moldova" works without internet.
#   4. Creates three demo accounts and their friendships (Alice, Bob, Carol).
#   5. Opens the app in your browser.
#
# Logs go to data\demo. Stop the server with: Stop-Process -Name pinpoint-server
# Exit code 0 when the server is up and seeded.

param(
    [int]$Port = 8080,
    [switch]$NoBrowser,
    [switch]$Rebuild
)

$ErrorActionPreference = "Stop"
# Talk to localhost directly. Without this, Windows may spend minutes looking
# for a system proxy (WPAD) on the first web request of every new PowerShell run.
[System.Net.WebRequest]::DefaultWebProxy = $null
$root = Split-Path -Parent $PSScriptRoot
$demoDir = Join-Path $root "data\demo"
$target = Join-Path $root "data\target"
$exe = Join-Path $target "debug\pinpoint-server.exe"
$base = "http://127.0.0.1:$Port"
# Demo-only credentials for the in-memory demo server. They protect nothing real.
$password = "Demo-Pass!2026"

New-Item -ItemType Directory -Force -Path $demoDir | Out-Null

if ($Rebuild -or -not (Test-Path $exe)) {
    Write-Host "Building pinpoint-server (first run takes a while)..."
    $env:CARGO_TARGET_DIR = $target
    $env:CARGO_BUILD_JOBS = "4"
    Push-Location $root
    try {
        & cargo build --locked --bin pinpoint-server
        if ($LASTEXITCODE -ne 0) { throw "cargo build failed (exit $LASTEXITCODE)" }
    } finally {
        Pop-Location
    }
}

$alreadyUp = $false
try {
    $alreadyUp = (Invoke-WebRequest -UseBasicParsing -Uri "$base/health" -TimeoutSec 2).StatusCode -eq 200
} catch {
    $alreadyUp = $false
}

if (-not $alreadyUp) {
    # The server is started through WMI, not Start-Process. A process started by
    # this script inherits its output pipe, so a shell that waits for the script
    # also waits for the server, and the command never returns. WMI starts the
    # server outside this process tree. The environment is set inside cmd, because
    # WMI does not pass ours on. DATABASE_URL and DATA_ENCRYPTION_KEY are cleared
    # so the demo always runs in memory.
    $packDir = Join-Path $root "dist\offline\moldova"
    $setEnv = "set `"BIND_ADDR=127.0.0.1:$Port`" && set `"DATABASE_URL=`" && set `"DATA_ENCRYPTION_KEY=`""
    if (Test-Path $packDir) { $setEnv += " && set `"PINPOINT_PACK_DIR=$packDir`"" }
    $logOut = Join-Path $demoDir "server.log"
    $logErr = Join-Path $demoDir "server.err"
    $command = "cmd.exe /d /c `"$setEnv && `"$exe`" > `"$logOut`" 2> `"$logErr`"`""
    $hidden = ([wmiclass]"root\cimv2:Win32_ProcessStartup").CreateInstance()
    $hidden.ShowWindow = 0
    $created = ([wmiclass]"root\cimv2:Win32_Process").Create($command, $root, $hidden)
    if ($created.ReturnValue -ne 0) { throw "Could not start pinpoint-server (WMI return code $($created.ReturnValue))." }
    Write-Host "Started pinpoint-server."
    $up = $false
    for ($i = 0; $i -lt 60 -and -not $up; $i++) {
        Start-Sleep -Seconds 1
        try {
            $up = (Invoke-WebRequest -UseBasicParsing -Uri "$base/health" -TimeoutSec 2).StatusCode -eq 200
        } catch {
            $up = $false
        }
    }
    if (-not $up) { throw "The server did not answer on $base within 60 seconds. See $demoDir\server.err" }
} else {
    Write-Host "A server is already answering on $base; seeding it."
}

function Get-Session($email) {
    $session = $null
    $body = @{ email = $email; password = $password } | ConvertTo-Json
    $login = Invoke-RestMethod -Method Post -Uri "$base/api/v1/auth/login" `
        -ContentType "application/json" -Body $body -SessionVariable session
    return @{ Session = $session; Csrf = $login.csrf_token; User = $login.user }
}

function Ensure-Account($email, $name) {
    $body = @{ email = $email; password = $password; full_name = $name } | ConvertTo-Json
    try {
        $null = Invoke-RestMethod -Method Post -Uri "$base/api/v1/auth/register" `
            -ContentType "application/json" -Body $body
    } catch {
        # Already registered (or rate limited). Login below decides.
    }
}

$people = @(
    @{ email = "demo-alice@example.com"; name = "Alice Demo" },
    @{ email = "demo-bob@example.com";   name = "Bob Demo" },
    @{ email = "demo-carol@example.com"; name = "Carol Demo" }
)
foreach ($p in $people) { Ensure-Account $p.email $p.name }

$alice = Get-Session "demo-alice@example.com"
$bob = Get-Session "demo-bob@example.com"
$carol = Get-Session "demo-carol@example.com"

function Ensure-Friendship($from, $to) {
    $headers = @{ "X-CSRF-Token" = $from.Csrf }
    try {
        $null = Invoke-RestMethod -Method Post -Uri "$base/api/v1/friendships/" -WebSession $from.Session `
            -Headers $headers -ContentType "application/json" `
            -Body (@{ receiver_username = $to.User.username } | ConvertTo-Json)
    } catch {
        # Already friends or already requested.
    }
    $pending = Invoke-RestMethod -Method Get -Uri "$base/api/v1/friendships/" -WebSession $to.Session
    foreach ($f in $pending) {
        if ($f.status -eq "pending" -and $f.receiver_id -eq $to.User.id) {
            $null = Invoke-RestMethod -Method Post -Uri "$base/api/v1/friendships/$($f.id)/respond" `
                -WebSession $to.Session -Headers @{ "X-CSRF-Token" = $to.Csrf } `
                -ContentType "application/json" -Body (@{ action = "accept" } | ConvertTo-Json)
        }
    }
}

Ensure-Friendship $alice $bob
Ensure-Friendship $alice $carol

Write-Host ""
Write-Host "Pinpoint demo is ready at $base"
Write-Host "Demo accounts (password for all: $password):"
Write-Host "  demo-alice@example.com  (Alice Demo)"
Write-Host "  demo-bob@example.com    (Bob Demo)"
Write-Host "  demo-carol@example.com  (Carol Demo)"
Write-Host "Alice is friends with Bob and Carol. See data\demo\demo-script.md for the click path."
Write-Host "Before presenting, sign in as Bob and open Chats once so his message key is published."
Write-Host "Stop the server with: Stop-Process -Name pinpoint-server"

if (-not $NoBrowser) { Start-Process "$base/" }

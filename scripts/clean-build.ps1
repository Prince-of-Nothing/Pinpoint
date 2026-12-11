<#
.SYNOPSIS
  Keeps Pinpoint's build output from filling the disk.

.DESCRIPTION
  Removes regenerable build output only. It never touches source, git state,
  Docker volumes, databases, backups or signing keys.

  1. Cargo target dirs in the checkout (target/ and target-*/). When one is over
     -MaxTargetGB it is pruned in tiers until it fits: incremental caches first,
     then the largest build folder (for example target/debug) until it is under
     the cap. -DropIncremental removes incremental caches even under the cap.
  2. Stray Pinpoint cargo target dirs in the temp folder (made by scratch builds
     with CARGO_TARGET_DIR) that have been idle for -TempAgeDays. Only dirs that
     look like a cargo target and hold a pinpoint* fingerprint are touched.
  3. With -Docker: BuildKit cache beyond -KeepCacheGB and dangling images. Never
     volumes, running containers or the Docker VM. To shrink Docker Desktop's WSL
     disk on the host, use scripts/docker-maintenance.ps1.

  Nothing is pruned while cargo or rustc is running. Use -WhatIf to see the plan.

  Run it by hand, or let the post-commit hook run it after every commit on your PC:
    git config pinpoint.autoclean true    # checkout target dirs + stray temp targets
    git config pinpoint.autoclean all     # the same, plus the Docker cache prune
    git config --unset pinpoint.autoclean # off again (the default)

.EXAMPLE
  ./scripts/clean-build.ps1 -WhatIf
.EXAMPLE
  ./scripts/clean-build.ps1 -MaxTargetGB 5 -Docker
#>
[CmdletBinding(SupportsShouldProcess = $true)]
param(
    [int]$MaxTargetGB = 8,
    [int]$TempAgeDays = 1,
    [int]$KeepCacheGB = 5,
    [switch]$DropIncremental,
    [switch]$Docker,
    [switch]$Quiet
)

# Best effort: a cleanup problem must never fail the commit or build that triggered it.
$ErrorActionPreference = 'Continue'
$script:Cmd = $PSCmdlet
$script:Freed = [int64]0
$script:Acted = $false
$Root = Split-Path -Parent (Split-Path -Parent $MyInvocation.MyCommand.Path)
$CargoSignature = '8a477f597d28d172789f06886806bc55'
$IsWin = ($env:OS -eq 'Windows_NT')

function Say([string]$Message) {
    if (-not $Quiet) { Write-Host $Message }
}

function Format-GB([int64]$Bytes) {
    if ($Bytes -lt 100MB) { return ('{0:N0} MB' -f ($Bytes / 1MB)) }
    return ('{0:N1} GB' -f ($Bytes / 1GB))
}

function Test-ReparsePoint([string]$Path) {
    try {
        return (([System.IO.File]::GetAttributes($Path) -band [System.IO.FileAttributes]::ReparsePoint) -ne 0)
    } catch { return $true }
}

function Get-DirBytes([string]$Path) {
    $total = [int64]0
    $stack = New-Object 'System.Collections.Generic.Stack[string]'
    $stack.Push($Path)
    while ($stack.Count -gt 0) {
        $dir = $stack.Pop()
        try {
            $info = New-Object System.IO.DirectoryInfo $dir
            foreach ($f in $info.EnumerateFiles()) { $total += $f.Length }
            foreach ($d in $info.EnumerateDirectories()) {
                if (-not (Test-ReparsePoint $d.FullName)) { $stack.Push($d.FullName) }
            }
        } catch { }
    }
    return $total
}

function Remove-Tree([string]$Path) {
    if ($IsWin) {
        cmd.exe /c rd /s /q "$Path" 2>$null
    } else {
        Remove-Item -LiteralPath $Path -Recurse -Force -ErrorAction SilentlyContinue
    }
}

function Test-BuildRunning {
    return [bool](Get-Process -Name cargo, rustc -ErrorAction SilentlyContinue)
}

function Test-CargoTarget([string]$Dir) {
    # cargo writes CACHEDIR.TAG (with its signature) and .rustc_info.json at the top of a target dir.
    # Older or tool-made target dirs can lack the tag, so either marker counts.
    if ([System.IO.File]::Exists((Join-Path $Dir '.rustc_info.json'))) { return $true }
    $tag = Join-Path $Dir 'CACHEDIR.TAG'
    if (-not [System.IO.File]::Exists($tag)) { return $false }
    try { return ((Get-Content -LiteralPath $tag -TotalCount 1) -match $CargoSignature) } catch { return $false }
}

function Test-PinpointTarget([string]$Dir) {
    # A Pinpoint build leaves .fingerprint/pinpoint-* under <profile> or <triple>/<profile>.
    foreach ($pattern in '*/.fingerprint/pinpoint*', '*/*/.fingerprint/pinpoint*') {
        $hit = Get-ChildItem -Path (Join-Path $Dir $pattern) -Directory -Force -ErrorAction SilentlyContinue |
            Select-Object -First 1
        if ($hit) { return $true }
    }
    return $false
}

function Get-LastActivity([string]$Dir) {
    $newest = (Get-Item -LiteralPath $Dir -Force).LastWriteTime
    foreach ($child in Get-ChildItem -LiteralPath $Dir -Force -ErrorAction SilentlyContinue) {
        if ($child.LastWriteTime -gt $newest) { $newest = $child.LastWriteTime }
        if ($child.PSIsContainer) {
            foreach ($grand in Get-ChildItem -LiteralPath $child.FullName -Force -ErrorAction SilentlyContinue) {
                if ($grand.LastWriteTime -gt $newest) { $newest = $grand.LastWriteTime }
            }
        }
    }
    return $newest
}

# Deletes one regenerable dir and returns the bytes it held (0 when skipped or under -WhatIf).
function Remove-Regenerable([string]$Path, [string]$Why) {
    $bytes = Get-DirBytes $Path
    if (-not $script:Cmd.ShouldProcess($Path, "delete $Why ($(Format-GB $bytes))")) {
        # Under -WhatIf report the planned size so the tiers below plan against it.
        if ($WhatIfPreference) { return $bytes }
        return [int64]0
    }
    Remove-Tree $Path
    if (Test-Path -LiteralPath $Path) {
        # Empty leftovers (or one locked file) are not worth failing over.
        Remove-Item -LiteralPath $Path -Recurse -Force -ErrorAction SilentlyContinue
    }
    $left = if (Test-Path -LiteralPath $Path) { Get-DirBytes $Path } else { [int64]0 }
    $gone = $bytes - $left
    $script:Freed += $gone
    $script:Acted = $true
    Say ("  removed {0} ({1})" -f $Path, (Format-GB $gone))
    return $gone
}

function Invoke-TargetPrune([string]$Dir) {
    $cap = [int64]$MaxTargetGB * 1GB
    $size = Get-DirBytes $Dir
    $over = $size -gt $cap
    Say ("{0}: {1} (cap {2} GB)" -f $Dir, (Format-GB $size), $MaxTargetGB)
    if (-not $over -and -not $DropIncremental) { return }
    if (Test-BuildRunning) { Say '  cargo or rustc is running, leaving it alone'; return }

    # Tier 1: incremental caches. Large, rebuilt on demand, and the first thing to go.
    $incrementals = Get-ChildItem -Path $Dir -Directory -Recurse -Depth 2 -Filter incremental -Force -ErrorAction SilentlyContinue
    foreach ($inc in $incrementals) { $size -= (Remove-Regenerable $inc.FullName 'incremental cache') }
    if ($size -le $cap) { return }

    # Tier 2: whole build folders, largest first, until the dir fits. The next build is a full one.
    $children = Get-ChildItem -LiteralPath $Dir -Directory -Force -ErrorAction SilentlyContinue |
        ForEach-Object { [pscustomobject]@{ Path = $_.FullName; Bytes = (Get-DirBytes $_.FullName) } } |
        Sort-Object Bytes -Descending
    foreach ($child in $children) {
        if ($size -le $cap) { break }
        $gone = Remove-Regenerable $child.Path 'build folder'
        $size -= $gone
    }
}

function Find-StrayPinpointTargets([string]$Base, [int]$MaxDepth) {
    $found = New-Object System.Collections.Generic.List[string]
    $stack = New-Object 'System.Collections.Generic.Stack[object]'
    $stack.Push(@($Base, 0))
    while ($stack.Count -gt 0) {
        $item = $stack.Pop()
        $dir = [string]$item[0]
        $depth = [int]$item[1]
        if (Test-CargoTarget $dir) {
            if (Test-PinpointTarget $dir) { $found.Add($dir) }
            continue
        }
        if ($depth -ge $MaxDepth) { continue }
        try {
            foreach ($d in (New-Object System.IO.DirectoryInfo $dir).EnumerateDirectories()) {
                if ($d.Name -eq 'node_modules' -or $d.Name -eq '.git') { continue }
                if (Test-ReparsePoint $d.FullName) { continue }
                $stack.Push(@($d.FullName, ($depth + 1)))
            }
        } catch { }
    }
    return $found
}

function Invoke-StrayPrune {
    $base = [System.IO.Path]::GetTempPath().TrimEnd('\', '/')
    if (-not (Test-Path -LiteralPath $base)) { return }
    $rootFull = [System.IO.Path]::GetFullPath($Root).TrimEnd('\', '/')
    $cutoff = (Get-Date).AddDays(-$TempAgeDays)
    $strays = @(Find-StrayPinpointTargets $base 6)
    if ($strays.Count -eq 0) { Say "temp: no stray Pinpoint target dirs under $base"; return }
    Say ("temp: {0} Pinpoint target dir(s) under {1}" -f $strays.Count, $base)
    foreach ($s in $strays) {
        if ([System.IO.Path]::GetFullPath($s).StartsWith($rootFull, [System.StringComparison]::OrdinalIgnoreCase)) { continue }
        $last = Get-LastActivity $s
        if ($last -gt $cutoff) { Say ("  keeping {0} (used {1:g})" -f $s, $last); continue }
        if (Test-BuildRunning) { Say '  cargo or rustc is running, leaving temp targets alone'; return }
        [void](Remove-Regenerable $s 'stray cargo target dir')
    }
}

function Test-DockerUp {
    $out = [System.IO.Path]::GetTempFileName()
    $err = [System.IO.Path]::GetTempFileName()
    try {
        $p = Start-Process -FilePath docker -ArgumentList 'info' -NoNewWindow -PassThru `
            -RedirectStandardOutput $out -RedirectStandardError $err
        $null = $p.Handle  # Windows PowerShell 5.1 loses ExitCode unless the handle is cached first
        if (-not $p.WaitForExit(15000)) { try { $p.Kill() } catch { }; return $false }
        return ($p.ExitCode -eq 0)
    } catch { return $false } finally {
        # -WhatIf:$false so a dry run still cleans up its own temp files.
        Remove-Item -LiteralPath $out, $err -Force -ErrorAction SilentlyContinue -WhatIf:$false
    }
}

function Invoke-DockerPrune {
    if (-not (Get-Command docker -ErrorAction SilentlyContinue)) { Say 'docker: not installed, skipped'; return }
    if (-not (Test-DockerUp)) { Say 'docker: engine not answering, skipped'; return }
    if ($script:Cmd.ShouldProcess('docker build cache', "prune beyond $KeepCacheGB GB")) {
        $line = (& docker builder prune --keep-storage "${KeepCacheGB}GB" -f 2>&1 | Where-Object { $_ } | Select-Object -Last 1)
        Say "docker build cache: $line"
        $script:Acted = $true
    }
    if ($script:Cmd.ShouldProcess('dangling docker images', 'prune')) {
        $line = (& docker image prune -f 2>&1 | Where-Object { $_ } | Select-Object -Last 1)
        Say "docker dangling images: $line"
        $script:Acted = $true
    }
    Say 'docker: volumes and running containers were not touched. To shrink the WSL disk on the host, run scripts/docker-maintenance.ps1.'
}

# 1. Cargo target dirs inside the checkout.
$targets = Get-ChildItem -LiteralPath $Root -Directory -Force -ErrorAction SilentlyContinue |
    Where-Object { $_.Name -match '^target(-.*)?$' -and (Test-CargoTarget $_.FullName) }
foreach ($t in $targets) { Invoke-TargetPrune $t.FullName }

# 2. Scratch cargo targets left in the temp folder.
Invoke-StrayPrune

# 3. Docker build cache, only on request.
if ($Docker) { Invoke-DockerPrune }

if ($script:Freed -gt 0) {
    if ($Quiet) { Write-Host ("clean-build: freed {0}" -f (Format-GB $script:Freed)) }
    else { Write-Host ("Freed {0}." -f (Format-GB $script:Freed)) }
} elseif (-not $Quiet) {
    Write-Host 'Nothing to free.'
}
exit 0

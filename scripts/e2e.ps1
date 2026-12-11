# End-to-end check of a running Pinpoint stack, through the gateway.
#
# Creates its own fictional accounts (@example.invalid, random tag), so it never
# touches real or seeded data. It uses the same session cookie and CSRF header
# as the web client, and SHA-1 TOTP like the server. Needs PowerShell 5.1 or later.
#
#   powershell -NoProfile -ExecutionPolicy Bypass -File scripts/e2e.ps1 -Base http://127.0.0.1:8000
#
# Exit code 0 when every check passes, 1 otherwise.
param([string]$Base = "http://127.0.0.1:8000")

$ErrorActionPreference = "Stop"
$script:results = @()
$tag = ([guid]::NewGuid().ToString("N")).Substring(0, 8)
$letters = "abcdefghijklmnopqrstuvwxyz"
$password = "E2e-" + ([guid]::NewGuid().ToString("N")) + "-9z"

function New-Word {
    -join ((1..6) | ForEach-Object { $letters[(Get-Random -Maximum 26)] })
}

function New-Client([string]$name) {
    [pscustomobject]@{
        Name    = $name
        Session = New-Object Microsoft.PowerShell.Commands.WebRequestSession
        Csrf    = $null
        Id      = 0
    }
}

# One API call. Returns Status, Json and Code; never throws on an HTTP error.
function Invoke-Api($client, [string]$method, [string]$path, $body = $null) {
    $params = @{
        Method     = $method
        Uri        = $Base + $path
        WebSession = $client.Session
        Headers    = @{ accept = "application/json" }
    }
    if ($method -ne "GET" -and $client.Csrf) {
        $params.Headers["X-CSRF-Token"] = $client.Csrf
    }
    if ($null -ne $body) {
        $params.ContentType = "application/json"
        $params.Body = ($body | ConvertTo-Json -Compress)
    }
    try {
        $json = Invoke-RestMethod @params
        return [pscustomobject]@{ Status = 200; Json = $json; Code = "" }
    } catch {
        $status = 0
        if ($_.Exception.Response) { $status = [int]$_.Exception.Response.StatusCode }
        $code = ""
        try { $code = ($_.ErrorDetails.Message | ConvertFrom-Json).error.code } catch { }
        return [pscustomobject]@{ Status = $status; Json = $null; Code = $code }
    }
}

# Records one named check. The test block returns @{ ok = ...; evidence = ... }.
function Check([string]$name, [scriptblock]$test) {
    try {
        $result = & $test
        $ok = [bool]$result.ok
        $evidence = [string]$result.evidence
    } catch {
        $ok = $false
        $evidence = "exception: " + $_.Exception.Message
    }
    $script:results += [pscustomobject]@{ Name = $name; Ok = $ok }
    $mark = "FAIL"
    if ($ok) { $mark = "PASS" }
    Write-Output ("{0} {1} :: {2}" -f $mark, $name, $evidence)
}

# RFC 6238 with HMAC-SHA1, 6 digits, 30-second steps: what the server expects.
function Get-Totp([string]$secretBase64, [long]$unixSeconds) {
    $key = [Convert]::FromBase64String($secretBase64)
    $counter = [long][math]::Floor($unixSeconds / 30)
    $counterBytes = [BitConverter]::GetBytes($counter)
    [Array]::Reverse($counterBytes)
    $hmac = New-Object System.Security.Cryptography.HMACSHA1 (, $key)
    $hash = $hmac.ComputeHash($counterBytes)
    $offset = $hash[$hash.Length - 1] -band 0xf
    $binary = (($hash[$offset] -band 0x7f) -shl 24) -bor (($hash[$offset + 1] -band 0xff) -shl 16) -bor (($hash[$offset + 2] -band 0xff) -shl 8) -bor ($hash[$offset + 3] -band 0xff)
    return ($binary % 1000000).ToString("000000")
}

function Get-UnixSeconds { [DateTimeOffset]::UtcNow.ToUnixTimeSeconds() }

$alice = New-Client "alice"
$bob = New-Client "bob"
$aliceEmail = "alice.$tag@example.invalid"
$bobEmail = "bob.$tag@example.invalid"

Check "gateway health" {
    $h = Invoke-RestMethod "$Base/health"
    @{ ok = ($h.status -eq "healthy"); evidence = $h.status }
}

Check "registry lists the services" {
    $r = Invoke-RestMethod "$Base/registry"
    @{ ok = (@($r.services).Count -ge 6); evidence = "services=" + @($r.services).Count }
}

$aliceReg = Invoke-Api $alice POST "/api/v1/auth/register" @{ email = $aliceEmail; password = $password; full_name = "Alice E2E" }
if ($aliceReg.Json) {
    $alice.Csrf = $aliceReg.Json.csrf_token
    $alice.Id = $aliceReg.Json.user.id
}
Check "register alice" {
    @{ ok = ($alice.Id -gt 0); evidence = "id=$($alice.Id) generated=$($aliceReg.Json.user.username)" }
}

$bobReg = Invoke-Api $bob POST "/api/v1/auth/register" @{ email = $bobEmail; password = $password; full_name = "Bob E2E" }
if ($bobReg.Json) {
    $bob.Csrf = $bobReg.Json.csrf_token
    $bob.Id = $bobReg.Json.user.id
}
Check "register bob" {
    @{ ok = ($bob.Id -gt 0); evidence = "id=$($bob.Id)" }
}

Check "a duplicate registration is refused" {
    $dup = New-Client "dup"
    $r = Invoke-Api $dup POST "/api/v1/auth/register" @{ email = $aliceEmail; password = $password; full_name = "Dup" }
    @{ ok = ($r.Status -ge 400); evidence = "status=$($r.Status)" }
}

Check "a wrong password is refused at sign-in" {
    $c = New-Client "wrong"
    $r = Invoke-Api $c POST "/api/v1/auth/login" @{ email = $aliceEmail; password = "not-the-password-1" }
    @{ ok = ($r.Status -eq 401 -and $r.Code -eq "INVALID_CREDENTIALS"); evidence = "status=$($r.Status) code=$($r.Code)" }
}

$login = New-Client "login"
$signIn = Invoke-Api $login POST "/api/v1/auth/login" @{ email = $aliceEmail; password = $password }
if ($signIn.Json) { $login.Csrf = $signIn.Json.csrf_token }
Check "sign-in with the right password" {
    @{ ok = ($signIn.Status -eq 200); evidence = "status=$($signIn.Status)" }
}

Check "the session resolves to the account" {
    $me = Invoke-Api $login GET "/api/v1/auth/me"
    @{ ok = ($me.Json.email -eq $aliceEmail); evidence = "email=$($me.Json.email)" }
}

$aliceName = "river-" + (New-Word)
$bobName = "cedar-" + (New-Word)
Check "alice chooses a username" {
    $r = Invoke-Api $alice PATCH "/api/v1/users/$($alice.Id)" @{ username = $aliceName }
    @{ ok = ($r.Json.username -eq $aliceName); evidence = "username=$($r.Json.username)" }
}

Check "a name ending in a number is refused" {
    $r = Invoke-Api $bob PATCH "/api/v1/users/$($bob.Id)" @{ username = "calm-otter-42" }
    @{ ok = ($r.Status -eq 400); evidence = "status=$($r.Status) code=$($r.Code)" }
}

$bobRename = Invoke-Api $bob PATCH "/api/v1/users/$($bob.Id)" @{ username = $bobName }
Check "bob chooses a username" {
    @{ ok = ($bobRename.Json.username -eq $bobName); evidence = "username=$($bobRename.Json.username)" }
}

Check "lookup finds alice by her username" {
    $r = Invoke-Api $bob GET "/api/v1/users/lookup?username=$($aliceName.ToUpper())"
    @{ ok = ($r.Json.username -eq $aliceName); evidence = "username=$($r.Json.username)" }
}

$friendship = Invoke-Api $bob POST "/api/v1/friendships/" @{ receiver_username = $aliceName }
Check "bob sends a friend request by username" {
    @{ ok = ($friendship.Json.id -gt 0); evidence = "id=$($friendship.Json.id) status=$($friendship.Status)" }
}

$accepted = Invoke-Api $alice POST "/api/v1/friendships/$($friendship.Json.id)/respond" @{ action = "accept" }
Check "alice accepts the request" {
    @{ ok = ($accepted.Json.status -eq "accepted"); evidence = "status=$($accepted.Json.status)" }
}

Check "a rename shows in the friend list" {
    $renamed = Invoke-Api $alice PATCH "/api/v1/users/$($alice.Id)" @{ username = "$aliceName" + "x" }
    $list = Invoke-Api $bob GET "/api/v1/friendships/"
    $row = @($list.Json) | Where-Object { $_.id -eq $friendship.Json.id } | Select-Object -First 1
    @{ ok = ($row.receiver_name -eq "$aliceName" + "x"); evidence = "receiver_name=$($row.receiver_name)" }
}

$share = Invoke-Api $alice POST "/api/v1/locations/shares" @{ friendship_id = $friendship.Json.id; direction = "mutual"; precision_level = "exact"; duration_hours = 24; label = "e2e" }
Check "alice shares her location with bob" {
    @{ ok = ($share.Json.is_active -eq $true); evidence = "status=$($share.Status) active=$($share.Json.is_active)" }
}

Check "pausing and resuming a share" {
    $paused = Invoke-Api $alice PATCH "/api/v1/locations/shares/$($share.Json.id)" @{ is_active = $false }
    $resumed = Invoke-Api $alice PATCH "/api/v1/locations/shares/$($share.Json.id)" @{ is_active = $true }
    @{ ok = ($paused.Json.is_active -eq $false -and $resumed.Json.is_active -eq $true); evidence = "paused=$($paused.Json.is_active) resumed=$($resumed.Json.is_active)" }
}

Check "alice publishes a location" {
    $r = Invoke-Api $alice POST "/api/v1/locations/me" @{ latitude = 41.8902; longitude = -87.6323; accuracy = 10 }
    @{ ok = ($r.Status -eq 200); evidence = "status=$($r.Status)" }
}

Check "bob sees alice's location" {
    $r = Invoke-Api $bob GET "/api/v1/locations/friends"
    @{ ok = (@($r.Json).Count -ge 1); evidence = "friends=" + @($r.Json).Count }
}

Check "a check-in is saved" {
    $r = Invoke-Api $alice POST "/api/v1/locations/check-ins" @{ latitude = 41.89; longitude = -87.63; note = "e2e"; kind = "manual" }
    @{ ok = ($r.Json.kind -eq "manual"); evidence = "kind=$($r.Json.kind)" }
}

Check "an emergency is raised and not yet resolved" {
    $r = Invoke-Api $alice POST "/api/v1/locations/emergency" @{ latitude = 41.89; longitude = -87.63 }
    @{ ok = ($r.Json.resolved -eq $false); evidence = "resolved=$($r.Json.resolved)" }
}

# Two-factor on bob's account, with SHA-1 TOTP, then off again.
$enroll = Invoke-Api $bob POST "/api/v1/auth/mfa/enroll" @{ current_password = $password }
$enrolledStep = [math]::Floor((Get-UnixSeconds) / 30)
Check "two-factor set-up returns a secret" {
    @{ ok = ($enroll.Json.secret -and $enroll.Json.secret.Length -gt 10); evidence = "secret length=" + "$($enroll.Json.secret)".Length }
}

$verify = Invoke-Api $bob POST "/api/v1/auth/mfa/verify" @{ code = (Get-Totp $enroll.Json.secret (Get-UnixSeconds)) }
Check "a correct code turns two-factor on" {
    @{ ok = ($verify.Json.mfa_enabled -eq $true); evidence = "mfa_enabled=$($verify.Json.mfa_enabled)" }
}

while ([math]::Floor((Get-UnixSeconds) / 30) -eq $enrolledStep) { Start-Sleep -Milliseconds 500 }
$off = Invoke-Api $bob POST "/api/v1/auth/mfa/disable" @{ code = (Get-Totp $enroll.Json.secret (Get-UnixSeconds)) }
Check "a current code turns two-factor off" {
    @{ ok = ($off.Json.mfa_enabled -eq $false); evidence = "mfa_enabled=$($off.Json.mfa_enabled)" }
}

Check "sign-out ends the session" {
    $out = Invoke-Api $login POST "/api/v1/auth/logout" @{}
    $after = Invoke-Api $login GET "/api/v1/auth/me"
    @{ ok = ($after.Status -eq 401); evidence = "logout=$($out.Status) me_after=$($after.Status)" }
}

# Remove the test accounts from the local stack when Docker can reach its database.
$ids = @($alice.Id, $bob.Id) | Where-Object { $_ -gt 0 }
if ($ids.Count -gt 0 -and (Get-Command docker -ErrorAction SilentlyContinue)) {
    $idList = $ids -join ","
    $friendships = "select id from pinpoint_friendships where requester_id in ($idList) or receiver_id in ($idList)"
    $sql = "delete from pinpoint_shares where owner_id in ($idList) or friendship_id in ($friendships); delete from pinpoint_friendships where requester_id in ($idList) or receiver_id in ($idList); delete from pinpoint_locations where user_id in ($idList); delete from pinpoint_checkins where user_id in ($idList); delete from pinpoint_emergencies where user_id in ($idList); delete from pinpoint_sessions where user_id in ($idList); delete from pinpoint_users where id in ($idList);"
    try {
        docker exec -i pinpoint-db psql -U pinpoint -d pinpoint -v ON_ERROR_STOP=1 -c $sql *> $null
        Write-Output "CLEANUP test accounts removed"
    } catch {
        Write-Output "CLEANUP skipped: $($_.Exception.Message)"
    }
}

$passed = @($script:results | Where-Object { $_.Ok }).Count
$total = @($script:results).Count
Write-Output ("E2E_DONE {0} / {1}" -f $passed, $total)
if ($passed -eq $total) { exit 0 } else { exit 1 }

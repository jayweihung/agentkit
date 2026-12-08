# kit - manage rules, skills, MCP servers, tool permissions and agents
# for AI coding tools. Windows version: Windows PowerShell 5.1 or PowerShell 7.
# Same commands, files and behaviour as unix/kit.
#
# No network access except the git URLs you give it, and only to hosts
# allowed by the sources' kit.yaml (allowed_hosts).
#
# This file must stay UTF-8 *with* BOM: Windows PowerShell 5.1 reads a .ps1
# without BOM in the ANSI code page and the Chinese messages would break.

$ErrorActionPreference = 'Stop'
Set-StrictMode -Version 2.0

# ---------- paths ----------
$script:OnWindows = ($PSVersionTable.PSEdition -eq 'Desktop') -or ((Test-Path variable:IsWindows) -and $IsWindows)
$script:UserHome = if ($script:OnWindows -and $env:USERPROFILE) { $env:USERPROFILE } else { $env:HOME }
$script:KitLib = Split-Path -Parent $PSCommandPath
$script:KitVersion = 'dev'
foreach ($v in @((Join-Path $KitLib 'VERSION'), (Join-Path (Split-Path -Parent $KitLib) 'VERSION'))) {
    if (Test-Path -LiteralPath $v) { $script:KitVersion = ([IO.File]::ReadAllText($v)).Trim(); break }
}
# what programs read (kit api): MAJOR.MINOR; MAJOR +1 when something changes incompatibly, MINOR +1 when fields or
# commands are added. unix/kit has the same.
$script:KitApi = '1.60'
function Env-Or($name, $default) { $v = [Environment]::GetEnvironmentVariable($name); if ($v) { $v } else { $default } }
$script:KitConf = Env-Or 'AGENTKIT_CONFIG' (Join-Path $UserHome '.config/agentkit')
$script:KitSrc = Env-Or 'AGENTKIT_SOURCES' (Join-Path $UserHome 'agentkit')
$script:Machine = Join-Path $KitConf 'machine.yaml'
$script:State = Join-Path $KitConf 'state.tsv'
if ($env:CLAUDE_CONFIG_DIR) {
    $script:ClaudeDir = $env:CLAUDE_CONFIG_DIR; $script:ClaudeJson = Join-Path $env:CLAUDE_CONFIG_DIR '.claude.json'
} else {
    $script:ClaudeDir = Join-Path $UserHome '.claude'; $script:ClaudeJson = Join-Path $UserHome '.claude.json'
}
$script:CodexDir = Env-Or 'CODEX_HOME' (Join-Path $UserHome '.codex')
$script:OmpDir = Env-Or 'PI_CODING_AGENT_DIR' (Join-Path $UserHome '.omp/agent')
$script:AgentsSkills = Join-Path $UserHome '.agents/skills'     # read by Codex and omp
$script:BeginMark = '<!-- agentkit:begin (managed by kit, do not edit) -->'
$script:EndMark = '<!-- agentkit:end -->'
$script:TomlBegin = '# agentkit:begin (managed by kit, do not edit)'
$script:TomlEnd = '# agentkit:end'
$script:TopBegin = '# agentkit:top:begin (managed by kit, do not edit)'
$script:TopEnd = '# agentkit:top:end'
$script:CodexLast = Join-Path $KitConf 'codex-block.toml'   # what kit last wrote in Codex's config.toml (to tell what Codex added there)
$script:DirsList = Join-Path $KitConf 'dirs'                 # the folders that have their own (kit add --dir), one per line
$script:DirFile = '.agentkit'                                # in such a folder: what it has; Codex also takes it as the project root
$script:Utf8 = New-Object System.Text.UTF8Encoding $false     # never write a BOM
$script:Quiet = $false
$script:Force = $false
$script:LogPath = $null
try { [Console]::OutputEncoding = [Text.Encoding]::UTF8 } catch { }
# a console in UTF-8 (chcp 65001): Windows PowerShell's .NET puts a BOM on the stdin of every program kit starts (git
# hash-object --stdin-paths then misses the first file); the same code page, without the BOM
try { if ([Console]::InputEncoding.CodePage -eq 65001) { [Console]::InputEncoding = $Utf8 } } catch { }

# ---------- small helpers ----------
# With --json (list, agents, push, files) or collect --look, stdout carries only JSON: kit's words go to stderr, and a stop is
# also told on stdout as {"error": {"code": CODE, "message": the same words}} (unix/kit prints the same).
$script:JsonOut = $false
$script:HcLegacy = $PSVersionTable.PSVersion -lt [version]'7.3' -or "$(Get-Variable PSNativeCommandArgumentPassing -ValueOnly -ErrorAction SilentlyContinue)" -ceq 'Legacy'   # (Hc-Out)
$script:TaskOn = ''         # kit task --on M: the cards are on M (Task-Far runs there)
$script:DieExtra = ''   # more of the error for programs (kit new mcp: the servers in the paste)
function Say([string]$msg) {
    if ($script:Quiet) { return }
    if ($script:LogPath) { [IO.File]::AppendAllText($script:LogPath, "$msg`n", $Utf8) }
    elseif ($script:JsonOut) { [Console]::Error.WriteLine($msg) }
    else { [Console]::Out.WriteLine($msg) }
}
function Out-Json([string]$s) { [Console]::Out.WriteLine($s) }   # the JSON programs read, on stdout
$script:WarnOff = $false
function Warn([string]$msg) {
    if ($script:WarnOff) { return }
    if ($script:LogPath) { [IO.File]::AppendAllText($script:LogPath, "kit: $msg`n", $Utf8) } else { [Console]::Error.WriteLine("kit: $msg") }
}
function Die([string]$msg, [string]$code = 'error') {
    Warn $msg
    if ($script:DieThrow) { throw 'kit-die' }   # (Block-Try: that one entry is not written, kit goes on)
    if ($script:JsonOut) { [Console]::Out.WriteLine('{"error": {"code": ' + (Json-S $code) + ', "message": ' + (Json-S $msg) + $script:DieExtra + '}}') }
    exit 1
}
function Die-C([string]$code, [string]$msg) { Die $msg $code }   # the code programs read (README: 給程式讀的介面)
# one kit at a time changes state.tsv and the tools' files (the background sync takes the same lock); freed when kit ends
$script:LockMine = $false; $script:Locked = $false; $script:SshSet = $false
function Take-Lock([switch]$Soft) { # -Soft: give up quietly after a few seconds ($false) instead of stopping
    if ($script:Locked) { return $true }
    $lock = Join-Path $KitConf 'sync.lock'; $max = 60; if ($env:KIT_LOCK_WAIT) { $max = [int]$env:KIT_LOCK_WAIT }; if ($Soft) { $max = 5 }
    Ensure-Dir $KitConf
    for ($i = 0; ; $i++) {
        try { [void](New-Item -ItemType Directory -Path $lock -ErrorAction Stop); break } catch { }
        # left by a kit that was killed: older than 10 minutes
        if ((Test-Path -LiteralPath $lock) -and (Get-Item -LiteralPath $lock).LastWriteTime -lt (Get-Date).AddMinutes(-10)) { Remove-Item -LiteralPath $lock -Force -Recurse -ErrorAction SilentlyContinue; continue }
        if ($i -ge $max) { if ($Soft) { return $false }; Die-C busy "另一個 kit 正在跑（${lock}），等它跑完再試一次" }
        if ($i -eq 2 -and -not $Soft) { Warn '等另一個 kit 跑完…' }
        Start-Sleep -Seconds 1
    }
    $script:LockMine = $true; $script:Locked = $true
    $true
}
function Release-Lock {
    if ($script:LockMine) { Remove-Item -LiteralPath (Join-Path $KitConf 'sync.lock') -Force -Recurse -ErrorAction SilentlyContinue }
    $script:LockMine = $false; $script:Locked = $false
}
function Temp-Next([string]$f) { "$f.kit." + [IO.Path]::GetRandomFileName() }   # a temp file next to F, unique per kit

function Read-Stdin { # as UTF-8, a BOM or not: Windows PowerShell 5.1's [Console]::In would read the console's code page (Big5 on zh-TW)
    $sr = New-Object IO.StreamReader ([Console]::OpenStandardInput()), $Utf8, $true
    try { $sr.ReadToEnd() } finally { $sr.Dispose() }
}
function Read-Text([string]$path) {
    $t = [IO.File]::ReadAllText($path, $Utf8)
    if ($t.Length -gt 0 -and $t[0] -eq [char]0xFEFF) { $t = $t.Substring(1) }
    $t
}
function Write-Text([string]$path, [string]$text) { [IO.File]::WriteAllText($path, $text, $Utf8) }
function Ensure-Dir([string]$path) { if (-not (Test-Path -LiteralPath $path)) { [void](New-Item -ItemType Directory -Force -Path $path) } }
function Uniq($items) { $seen = @{}; $out = New-Object System.Collections.Generic.List[string]; foreach ($i in $items) { if ($i -and -not $seen.ContainsKey($i)) { $seen[$i] = 1; $out.Add($i) } }; $out.ToArray() }
function Has-Command([string]$name) { [bool](Get-Command $name -ErrorAction SilentlyContinue) }

# ---------- YAML (the small subset kit uses; same rules as unix/yaml.awk) ----------
# Returns "path<TAB>value" lines; list items as "path[]<TAB>value".
function Yaml-Unquote([string]$s) {
    if ($s.Length -ge 2 -and (($s[0] -eq '"' -and $s[-1] -eq '"') -or ($s[0] -eq "'" -and $s[-1] -eq "'"))) { return $s.Substring(1, $s.Length - 2) }
    $s
}
function Yaml-StripComment([string]$s) {
    $q = ''
    for ($i = 0; $i -lt $s.Length; $i++) {
        $c = $s[$i]
        if ($q) { if ($c -eq $q) { $q = '' }; continue }
        if ($c -eq '"' -or $c -eq "'") { $q = $c; continue }
        if ($c -eq '#' -and ($i -eq 0 -or $s[$i - 1] -eq ' ' -or $s[$i - 1] -eq "`t")) { return $s.Substring(0, $i) }
    }
    $s
}
function Yaml-Lines([string]$path, [switch]$Frontmatter) {
    $out = New-Object System.Collections.Generic.List[string]
    $ind = @{}; $key = @{}; $depth = 0; $fm = if ($Frontmatter) { 0 } else { 1 }; $no = 0
    $inBlock = $false; $blockInd = 0; $blockPath = ''; $blockText = ''   # key: | or key: >- (joined into one line)
    foreach ($raw in (Read-Text $path) -split "`n") {
        $no++
        $line = $raw.TrimEnd("`r")
        if ($inBlock) {
            $bi = $line.Length - $line.TrimStart(' ').Length
            if ($line.Trim() -eq '' -or $bi -gt $blockInd) {
                $t = $line.Trim(); if ($t) { if ($blockText) { $blockText += ' ' }; $blockText += $t }
                continue
            }
            $out.Add("$blockPath`t$blockText"); $inBlock = $false
        }
        if ($Frontmatter) {
            if ($line -eq '---') { $fm++; if ($fm -eq 2) { break }; continue }
            if ($fm -eq 0) { if ($line -match '^\s*$') { continue }; throw "yaml: ${path}:${no}: expected --- at top" }
        }
        if ($line -match '^[ \t]*(#.*)?$') { continue }
        $line = Yaml-StripComment $line
        $n = $line.Length - $line.TrimStart(' ').Length
        $text = $line.Substring($n)
        while ($depth -gt 0 -and $n -le $ind[$depth]) { $depth-- }
        $parent = if ($depth -gt 0) { $key[$depth] } else { '' }
        if ($text.StartsWith('- ') -or $text -eq '-') {
            $item = if ($text -eq '-') { '' } else { $text.Substring(2) }
            $out.Add("$parent[]`t" + (Yaml-Unquote $item.Trim()))
            continue
        }
        $c = $text.IndexOf(':')
        if ($c -lt 0) { throw "yaml: ${path}:${no}: expected key: value" }
        $k = $text.Substring(0, $c).Trim(); $val = $text.Substring($c + 1).Trim()
        $p = if ($depth -gt 0) { "$parent.$k" } else { $k }
        if ($val -eq '') { $depth++; $ind[$depth] = $n; $key[$depth] = $p }
        elseif ($val -match '^[|>][-+]?[0-9]?$') { $inBlock = $true; $blockInd = $n; $blockPath = $p; $blockText = '' }
        elseif ($val.StartsWith('[')) {
            if (-not $val.EndsWith(']')) { throw "yaml: ${path}:${no}: list must end with ]" }
            $body = $val.Substring(1, $val.Length - 2)
            if ($body.Trim() -eq '') { continue }
            $q = ''; $cur = ''
            foreach ($ch in $body.ToCharArray()) {
                if ($q) { $cur += $ch; if ($ch -eq $q) { $q = '' }; continue }
                if ($ch -eq '"' -or $ch -eq "'") { $q = $ch; $cur += $ch; continue }
                if ($ch -eq ',') { $out.Add("$p[]`t" + (Yaml-Unquote $cur.Trim())); $cur = ''; continue }
                $cur += $ch
            }
            if ($cur.Trim() -ne '') { $out.Add("$p[]`t" + (Yaml-Unquote $cur.Trim())) }
        }
        else { $out.Add("$p`t" + (Yaml-Unquote $val)) }
    }
    if ($inBlock) { $out.Add("$blockPath`t$blockText") }
    $out.ToArray()
}
function YGet-From($lines, [string]$path) {
    $r = New-Object System.Collections.Generic.List[string]
    foreach ($l in $lines) {
        $t = $l.IndexOf("`t"); $p = $l.Substring(0, $t)
        if ($p -eq $path -or $p -eq "$path[]") { $r.Add($l.Substring($t + 1)) }
    }
    $r.ToArray()
}
function YGet([string]$file, [string]$path) {
    if (-not (Test-Path -LiteralPath $file)) { return }
    YGet-From (Yaml-Lines $file) $path
}

# ---------- JSON that keeps the file as it is ----------
# Like unix/json.awk: strings and numbers are kept byte for byte, key order is
# kept, output is formatted like JSON.stringify(value, null, 2).
$script:JsonRx = [regex]'"[^"\\]*(?:\\.[^"\\]*)*"|[{}\[\]:,]|[^\s{}\[\]:,"]+|\S'
function Json-Parse([string]$text) {
    if ($text.Trim() -eq '') { $text = '{}' }
    $script:jt = [string[]]@(foreach ($m in $JsonRx.Matches($text)) { $m.Value })
    $script:jp = 0
    $n = Json-Value
    if ($script:jp -lt $script:jt.Count) { throw 'json: extra data after the value' }
    $n
}
function Json-Next { if ($script:jp -ge $script:jt.Count) { throw 'json: unexpected end' }; $t = $script:jt[$script:jp]; $script:jp++; $t }
function Json-Value {
    $t = Json-Next
    if ($t -eq '{') {
        $o = @{ t = 'o'; k = (New-Object System.Collections.Generic.List[string]); v = (New-Object System.Collections.Generic.List[object]) }
        if ($script:jt[$script:jp] -eq '}') { $script:jp++; return $o }
        while ($true) {
            $k = Json-Next; if ($k.Length -lt 2 -or $k[0] -ne '"') { throw "json: expected a key, got $k" }
            if ((Json-Next) -ne ':') { throw 'json: expected :' }
            $o.k.Add($k); $o.v.Add((Json-Value))
            $s = Json-Next; if ($s -eq '}') { return $o }; if ($s -ne ',') { throw "json: expected , or } got $s" }
        }
    }
    if ($t -eq '[') {
        $a = @{ t = 'a'; v = (New-Object System.Collections.Generic.List[object]) }
        if ($script:jt[$script:jp] -eq ']') { $script:jp++; return $a }
        while ($true) {
            $a.v.Add((Json-Value))
            $s = Json-Next; if ($s -eq ']') { return $a }; if ($s -ne ',') { throw "json: expected , or ] got $s" }
        }
    }
    if ($t.Length -ge 2 -and $t[0] -eq '"') { return @{ t = 'v'; raw = $t } }
    if ($t -cmatch '^(true|false|null|-?(0|[1-9][0-9]*)(\.[0-9]+)?([eE][+-]?[0-9]+)?)$') { return @{ t = 'v'; raw = $t } }
    throw "json: bad value $t"
}
function Json-Ser($n, [string]$ind = '') {
    if ($n.t -eq 'v') { return $n.raw }
    if ($n.v.Count -eq 0) { if ($n.t -eq 'o') { return '{}' } else { return '[]' } }
    $ind2 = "$ind  "
    $sb = New-Object System.Text.StringBuilder
    [void]$sb.Append($(if ($n.t -eq 'o') { "{`n" } else { "[`n" }))
    for ($i = 0; $i -lt $n.v.Count; $i++) {
        if ($i -gt 0) { [void]$sb.Append(",`n") }
        [void]$sb.Append($ind2)
        if ($n.t -eq 'o') { [void]$sb.Append($n.k[$i]).Append(': ') }
        [void]$sb.Append((Json-Ser $n.v[$i] $ind2))
    }
    [void]$sb.Append("`n$ind").Append($(if ($n.t -eq 'o') { '}' } else { ']' }))
    $sb.ToString()
}
function Json-Str([string]$s) {
    '"' + $s.Replace('\', '\\').Replace('"', '\"').Replace("`t", '\t').Replace("`n", '\n').Replace("`r", '\r') + '"'
}
function Json-Child($o, [string]$key) {
    if ($o.t -ne 'o') { return -1 }
    $q = Json-Str $key
    for ($i = 0; $i -lt $o.k.Count; $i++) { if ($o.k[$i] -ceq $q) { return $i } }
    -1
}
$script:JsonSep = '.'   # joins the keys of a PATH (Json-Edit / Json-Get with SEP: a key may have "." in it, e.g. a folder)
function Json-Find($root, [string]$path) {
    $n = $root
    foreach ($part in $path.Split($script:JsonSep)) { $i = Json-Child $n $part; if ($i -lt 0) { return $null }; $n = $n.v[$i] }
    $n
}
function Json-Parent($root, [string]$path) { # walk to the parent of PATH, creating objects on the way
    $parts = $path.Split($script:JsonSep); $n = $root
    for ($j = 0; $j -lt $parts.Count - 1; $j++) {
        if ($n.t -ne 'o') { throw "json: not an object at $($parts[$j])" }
        $i = Json-Child $n $parts[$j]
        if ($i -lt 0) {
            $m = @{ t = 'o'; k = (New-Object System.Collections.Generic.List[string]); v = (New-Object System.Collections.Generic.List[object]) }
            $n.k.Add((Json-Str $parts[$j])); $n.v.Add($m); $n = $m
        } else { $n = $n.v[$i] }
    }
    if ($n.t -ne 'o') { throw "json: not an object at $($parts[-1])" }
    $n
}
function Json-Set($root, [string]$path, $node) {
    $p = Json-Parent $root $path; $last = $path.Split($script:JsonSep)[-1]; $i = Json-Child $p $last
    if ($i -ge 0) { $p.v[$i] = $node } else { $p.k.Add((Json-Str $last)); $p.v.Add($node) }
}
function Json-Del($root, [string]$path) {
    $parts = $path.Split($script:JsonSep)
    $p = if ($parts.Count -gt 1) { Json-Find $root ($parts[0..($parts.Count - 2)] -join $script:JsonSep) } else { $root }
    if ($null -eq $p) { return }
    $i = Json-Child $p $parts[-1]
    if ($i -ge 0) { $p.k.RemoveAt($i); $p.v.RemoveAt($i) }
}
function Json-Array($root, [string]$path, [bool]$create) {
    $a = Json-Find $root $path
    if ($null -eq $a) { if (-not $create) { return $null }; $a = @{ t = 'a'; v = (New-Object System.Collections.Generic.List[object]) }; Json-Set $root $path $a }
    if ($a.t -ne 'a') { throw "json: $path is not an array" }
    $a
}
function Json-AddItem($root, [string]$path, $node) { # append unless an equal item exists
    $a = Json-Array $root $path $true; $s = Json-Ser $node
    foreach ($x in $a.v) { if ((Json-Ser $x) -ceq $s) { return } }
    $a.v.Add($node)
}
function Json-RmItem($root, [string]$path, $node) {
    $a = Json-Array $root $path $false; if ($null -eq $a) { return }
    $s = Json-Ser $node
    for ($i = $a.v.Count - 1; $i -ge 0; $i--) { if ((Json-Ser $a.v[$i]) -ceq $s) { $a.v.RemoveAt($i) } }
}
function Json-Apply($root, $ops) {
    foreach ($op in $ops) {
        switch ($op[0]) {
            'set'     { Json-Set $root $op[1] (Json-Parse $op[2]) }
            'del'     { Json-Del $root $op[1] }
            'addstr'  { Json-AddItem $root $op[1] @{ t = 'v'; raw = (Json-Str $op[2]) } }
            'rmstr'   { Json-RmItem $root $op[1] @{ t = 'v'; raw = (Json-Str $op[2]) } }
            'addjson' { Json-AddItem $root $op[1] (Json-Parse $op[2]) }
            'rmjson'  { Json-RmItem $root $op[1] (Json-Parse $op[2]) }
            default   { throw "json: unknown op $($op[0])" }
        }
    }
}
function Json-Text($root, [string]$orig) { # keep a trailing newline only if the file had one; CRLF files keep CRLF
    $s = Json-Ser $root
    if ($orig.EndsWith("`n")) { $s += "`n" }
    if ($orig.Contains("`r`n")) { $s = $s.Replace("`n", "`r`n") }
    $s
}
function Json-Strs([string]$file, [string]$path) { # the strings in the array at PATH, as JSON text ("..."): Json-Str NAME is one
    if (-not (Test-Path -LiteralPath $file)) { return @() }
    $a = $null; try { $a = Json-Find (Json-Parse (Read-Text $file)) $path } catch { }
    if ($null -eq $a -or $a.t -ne 'a') { return @() }
    @(foreach ($x in $a.v) { if ($x.t -eq 'v' -and $x.raw.StartsWith('"')) { $x.raw } })
}
function Json-Get([string]$file, [string]$path, [string]$sep = '.') {
    if (-not (Test-Path -LiteralPath $file)) { return $null }
    $script:JsonSep = $sep; try { $n = Json-Find (Json-Parse (Read-Text $file)) $path } finally { $script:JsonSep = '.' }
    if ($null -eq $n) { return $null }
    Json-Ser $n
}

function Json-Edit([string]$f, $ops, [string]$sep = '.') { # edit FILE, keep a backup (SEP joins the keys of a PATH)
    # Other programs (a running Claude) may write FILE at any time, so: edit a
    # snapshot, and swap the result in only if FILE did not change meanwhile.
    $new = $false
    if (-not (Test-Path -LiteralPath $f)) { Ensure-Dir (Split-Path -Parent $f); Write-Text $f "{}`n"; $new = $true }
    for ($try = 1; $try -le 5; $try++) {
        $snap = [IO.File]::ReadAllBytes($f)
        $orig = $Utf8.GetString($snap); $bom = ($orig.Length -gt 0 -and $orig[0] -eq [char]0xFEFF); if ($bom) { $orig = $orig.Substring(1) }
        try {
            $root = Json-Parse $orig
            $script:JsonSep = $sep; try { Json-Apply $root $ops } finally { $script:JsonSep = '.' }
            $text = Json-Text $root $orig
            [void](Json-Parse $text)
        } catch { Die "沒辦法更新 ${f}（檔案沒有被改動）：$($_.Exception.Message)" }
        $tmp = Temp-Next $f
        $bytes = $Utf8.GetBytes($text); if ($bom) { $bytes = [byte[]](0xEF, 0xBB, 0xBF) + $bytes }
        [IO.File]::WriteAllBytes($tmp, $bytes)
        $now = [IO.File]::ReadAllBytes($f)
        if ([Convert]::ToBase64String($now) -ceq [Convert]::ToBase64String($snap)) {
            Swap-In $tmp $f (-not $new)
            return
        }
        Remove-Item -LiteralPath $tmp -Force -ErrorAction SilentlyContinue
        Start-Sleep -Seconds 1                                # someone else wrote it; retry
    }
    Die "沒辦法更新 ${f}：別的程式一直在寫它（檔案沒有被改動）"
}
function Swap-In([string]$tmp, [string]$f, [bool]$backup) { # put TMP in place of F
    # the backup is the file as it was before kit first changed it (later edits do not replace it)
    if ($backup -and (Test-Path -LiteralPath "$f.kit-backup")) { $backup = $false }
    if ((Test-Path -LiteralPath $f) -and (Is-Link (Get-Item -LiteralPath $f -Force))) {   # keep the link (dotfiles)
        try {
            if ($backup) { Copy-Item -LiteralPath $f -Destination "$f.kit-backup" -Force }
            [IO.File]::WriteAllBytes($f, [IO.File]::ReadAllBytes($tmp)); Remove-Item -LiteralPath $tmp -Force; return
        } catch { Remove-Item -LiteralPath $tmp -Force -ErrorAction SilentlyContinue; Die "沒辦法寫入 ${f}：$($_.Exception.Message)" }
    }
    $b = if ($backup) { "$f.kit-backup" } else { [NullString]::Value }   # a plain $null would become "
    try { if (Test-Path -LiteralPath $f) { [IO.File]::Replace($tmp, $f, $b) } else { Move-Item -LiteralPath $tmp -Destination $f }; return }   # atomic, keeps the file's permissions
    catch { $why = $_.Exception.Message }
    # some network drives and file systems cannot replace: copy instead (not atomic)
    try {
        if ($backup -and (Test-Path -LiteralPath $f)) { Copy-Item -LiteralPath $f -Destination "$f.kit-backup" -Force }
        Copy-Item -LiteralPath $tmp -Destination $f -Force
        Remove-Item -LiteralPath $tmp -Force
    } catch { Remove-Item -LiteralPath $tmp -Force -ErrorAction SilentlyContinue; Die "沒辦法寫入 ${f}：$why / $($_.Exception.Message)" }
}
# put TMP in place of F, throwing when it can't (for callers that catch): Move-Item -Force over an existing file deletes
# it first, and when Defender is scanning it the delete is only pending, so the move fails with "file already exists"
function Move-Over([string]$tmp, [string]$f) {
    try { if (Test-Path -LiteralPath $f) { [IO.File]::Replace($tmp, $f, [NullString]::Value) } else { Move-Item -LiteralPath $tmp -Destination $f -Force }; return } catch { }
    Copy-Item -LiteralPath $tmp -Destination $f -Force; Remove-Item -LiteralPath $tmp -Force   # what Swap-In does when Replace can't
}
function Prune-Empty([string]$f, [string[]]$paths) { # delete each PATH whose value is [] or {}
    if (-not (Test-Path -LiteralPath $f)) { return }
    foreach ($p in $paths) {
        $v = Json-Get $f $p
        if ($v -eq '[]' -or $v -eq '{}') { Json-Edit $f @(, @('del', $p)) }
    }
}
function Prune-Deny { Prune-Empty (Join-Path $ClaudeDir 'settings.json') @('permissions.deny', 'permissions', 'hooks.SessionStart', 'hooks.UserPromptSubmit', 'hooks.Stop', 'hooks.SubagentStop', 'hooks.PreToolUse', 'hooks', 'env') }

function Text-Hash([string]$s) {
    $sha = [Security.Cryptography.SHA256]::Create()
    ([BitConverter]::ToString($sha.ComputeHash($Utf8.GetBytes($s)))).Replace('-', '').Substring(0, 16)
}
# Python's caches (__pycache__/, .pyc, .pyo: written next to a skill's scripts when they run) are never part of a skill:
# not hashed, not checked, not sent, not copied (only kit's own new copies lose them; your folders are never touched)
$script:CacheRe = '(^|/)__pycache__(/|$)|\.py[co]$'
function Is-Cache([string]$name) { $name -cmatch $CacheRe }   # a file or folder name, or a path with /
function Drop-Caches([string]$dir) { # DIR is kit's new copy
    foreach ($e in @(Walk-Tree $dir -Caches)) { if (Is-Cache $e.Name) { Remove-Tree $e.FullName } }
}
# Windows: a skill copy gets kit's packages as a copy (node_modules / .venv with this file in it: where from, which
# packages), not a junction: a process Windows' OpenSSH server started, or a task run with S4U, may not follow a
# junction (RedirectionGuard), and the skill would find no packages.
$script:DepsMark = '.kit-copy'
function Dir-Hash([string]$dir) { # content hash of a directory: its files, not what links (junctions) point at
    # (like find -type f; PowerShell 5.1 -Recurse goes into junctions: node_modules / .venv would count as hand edits;
    # kit's copy of the packages, with its Deps-Mark, does not count either)
    $base = (Resolve-Path -LiteralPath $dir).ProviderPath.TrimEnd('\', '/')
    $sha = [Security.Cryptography.SHA256]::Create()
    $stack = New-Object System.Collections.Stack; $stack.Push($base)
    $lines = while ($stack.Count -gt 0) {
        foreach ($e in @(Get-ChildItem -LiteralPath $stack.Pop() -Force)) {
            if ($e.Attributes -band [IO.FileAttributes]::ReparsePoint) { continue }
            if (Is-Cache $e.Name) { continue }
            if ($e.PSIsContainer) { if (-not (Test-Path -LiteralPath (Join-Path $e.FullName $DepsMark) -PathType Leaf)) { $stack.Push($e.FullName) }; continue }
            if ($e.Name -eq '.DS_Store') { continue }
            $e.FullName.Substring($base.Length + 1).Replace('\', '/') + ' ' + [BitConverter]::ToString($sha.ComputeHash([IO.File]::ReadAllBytes($e.FullName)))
        }
    }
    $sorted = [string[]]@($lines); [Array]::Sort($sorted, [StringComparer]::Ordinal)
    Text-Hash ($sorted -join "`n")
}

# ---------- state ----------
# state.tsv lines: kind<TAB>name<TAB>detail
function State-Rows { if (Test-Path -LiteralPath $State) { @((Read-Text $State) -split "`n" | Where-Object { $_ }) } else { @() } }
function State-Get([string]$k, [string]$n) {
    foreach ($r in State-Rows) { $f = $r.Split("`t"); if ($f[0] -eq $k -and $f[1] -eq $n) { if ($f.Count -gt 2) { return $f[2] } else { return '' } } }
    $null
}
function State-List([string]$k) { @(foreach ($r in State-Rows) { $f = $r.Split("`t"); if ($f[0] -eq $k) { $f[1] } }) }
function State-Set([string]$k, [string]$n, $v) {
    Ensure-Dir $KitConf
    $rows = @(foreach ($r in State-Rows) { $f = $r.Split("`t"); if (-not ($f[0] -eq $k -and $f[1] -eq $n)) { $r } })
    if ($null -ne $v) { $rows += "$k`t$n`t$v" }
    $t = Temp-Next $State
    Write-Text $t (($rows | ForEach-Object { "$_`n" }) -join '')
    Swap-In $t $State $false
}
function State-From-Old([string]$item, [string]$dir) { # a "from" entry written before 0.3.0 with the folder as typed (links in it)
    foreach ($r in State-Rows) {
        $f = $r.Split("`t")
        if ($f[0] -eq 'from' -and $f[1].StartsWith("$item@") -and (Canon-Dir $f[1].Substring($item.Length + 1)) -eq $dir) { if ($f.Count -gt 2) { return $f[2] } }
    }
    $null
}
function State-Del([string]$k, [string]$n) { if (Test-Path -LiteralPath $State) { State-Set $k $n $null } }

# ---------- machine.yaml ----------
function M-Sources { YGet $Machine 'sources' }
function M-Added { YGet $Machine 'added' }
function M-Removed { YGet $Machine 'removed' }
$script:MAppr = $null; $script:MSigners = ''
function M-Approvals { # machine.yaml's approvals (kit init --approvals; '' when none), and $script:MSigners its signers file
    if ($null -eq $script:MAppr) {
        $script:MAppr = "$(@(YGet $Machine 'approvals' | Where-Object { $_ }) | Select-Object -First 1)"
        $script:MSigners = "$(@(YGet $Machine 'signers' | Where-Object { $_ }) | Select-Object -First 1)"
    }
    $script:MAppr
}
function Write-Machine($sources, $added, $removed) {
    Ensure-Dir $KitConf
    $t = "# written by kit - use kit add / kit rm instead of editing`n"
    $t += "sources:            # earlier sources win when names repeat`n"
    foreach ($s in $sources) { if ($s) { $t += "  - $s`n" } }
    $t += 'added: [' + ((@($added) | Where-Object { $_ }) -join ', ') + "]`n"
    $t += 'removed: [' + ((@($removed) | Where-Object { $_ }) -join ', ') + "]    # kit rm; sync will not add these back`n"
    if (M-Approvals) { $t += "# only signed, approved versions of the sources are used (kit approve)`napprovals: $($script:MAppr)`nsigners: $($script:MSigners)`n" }
    $tmp = Temp-Next $Machine; Write-Text $tmp $t; Swap-In $tmp $Machine $false
}

# ---------- sources ----------
function Is-Url([string]$s) { # a git URL: scheme://..., user@host:path, or host:path (git's scp form; a drive letter C: is a folder)
    if ($s -match '://' -or $s -match '^[^/\\]*@[^/\\]*:') { return $true }
    if ($s -match '^[A-Za-z]:([\\/]|$)' -or $s -match '^(/|\./|\.\./|~|\\)') { return $false }
    $s -match '^[^/\\:]+:'
}
function Url-Host([string]$u) { ((($u -replace '^[A-Za-z][A-Za-z0-9+.-]*://', '') -replace '^[^@/]*@', '') -replace '[:/].*$', '').ToLowerInvariant() }
function Url-Safe([string]$u) { $u -replace '^([A-Za-z][A-Za-z0-9+.-]*://)[^/@]*@', '$1' }   # a URL without user:password@ (never printed or kept)
function Has-Creds([string]$u) { $u -match '^[Hh][Tt][Tt][Pp][Ss]?://[^/]*@' }   # an http(s) URL with user[:password]@ in it
function Src-Name([string]$s) { [IO.Path]::GetFileName($s.TrimEnd('/', '\')) -replace '\.git$', '' }
function Src-Dir([string]$s) { # local checkout of a source, links resolved: the same folder always has the same name
    if (Is-Url $s) { return Canon-Dir (Join-Path $KitSrc (Src-Name $s)) }
    Canon-Dir $s
}
$script:CanonDirs = @{}
function Canon-Dir([string]$d) { # one name per folder, links resolved (unix/kit: real_dir = pwd -P; on Windows also junctions, folder symlinks, subst drives)
    if (-not $d -or -not (Test-Path -LiteralPath $d)) { return $d }
    $f = Full-Path $d
    if (-not (Test-Path -LiteralPath $f -PathType Container)) { return $f }
    if (-not $script:CanonDirs.ContainsKey($f)) {
        $script:CanonDirs[$f] = if ($OnWindows) { try { Win-Real-Dir $f } catch { $f } } else { Real-Dir $f }
    }
    $script:CanonDirs[$f]
}
$script:SubstDrives = $null
function Subst-Drives { # subst drive letter -> the folder it stands for (X -> C:\work)
    if ($null -eq $script:SubstDrives) {
        $script:SubstDrives = @{}
        foreach ($l in @(& subst.exe 2>$null)) { if ("$l" -match '^([A-Za-z]):\\: => (.+)$') { $script:SubstDrives[$Matches[1].ToUpper()] = $Matches[2].Trim() } }
    }
    $script:SubstDrives
}
function Win-Real-Dir([string]$p) { # Windows: follow subst drives, junctions and symlinks anywhere along the path
    for ($hop = 0; $hop -lt 40; $hop++) {
        $sd = Subst-Drives
        if ($p -match '^([A-Za-z]):' -and $sd.ContainsKey($Matches[1].ToUpper())) { $p = $sd[$Matches[1].ToUpper()].TrimEnd('\') + $p.Substring(2); continue }
        $root = [IO.Path]::GetPathRoot($p); $cur = $root.TrimEnd('\'); $next = $null
        $parts = @($p.Substring($root.Length).Split('\') | Where-Object { $_ })
        for ($i = 0; $i -lt $parts.Count; $i++) {
            $cur = "$cur\$($parts[$i])"
            $it = Get-Item -LiteralPath $cur -Force
            if ($it.LinkType -ne 'Junction' -and $it.LinkType -ne 'SymbolicLink') { continue }
            $t = "$(@($it.Target)[0])" -replace '^\\\?\?\\', '' -replace '^UNC\\', '\\'
            if (-not [IO.Path]::IsPathRooted($t)) { $t = Join-Path (Split-Path -Parent $cur) $t }
            $next = [IO.Path]::GetFullPath(((@($t) + @($parts | Select-Object -Skip ($i + 1))) -join '\')); break
        }
        if ($null -eq $next) { return $p.TrimEnd('\') }
        $p = $next
    }
    $p
}
function Src-Dirs { @(foreach ($s in M-Sources) { Src-Dir $s }) }
$script:PushDir = $null
function Allowed-Hosts { # kit push: the source's own list when it has one; else every configured source's (+ the source kit push sends from)
    if ($script:PushDir) {
        $own = @(YGet (Join-Path $script:PushDir 'kit.yaml') 'allowed_hosts' | Where-Object { $_ })
        if ($own.Count -gt 0) { return (Uniq @($own | ForEach-Object { $_.ToLowerInvariant() })) }
    }
    $dirs = @(Src-Dirs); if ($script:PushDir) { $dirs += $script:PushDir }
    Uniq @(foreach ($d in $dirs) { YGet (Join-Path $d 'kit.yaml') 'allowed_hosts' | Where-Object { $_ } | ForEach-Object { $_.ToLowerInvariant() } })
}

function Git-Safe { # git without prompts (no password question, no sign-in window, no ssh question), submodules or LFS downloads
    $env:GIT_TERMINAL_PROMPT = '0'; $env:GCM_INTERACTIVE = 'never'; $env:GIT_LFS_SKIP_SMUDGE = '1'
    if (-not $env:GIT_SSH_COMMAND -and -not $script:SshSet) {
        $script:SshSet = $true
        $old = $ErrorActionPreference; $ErrorActionPreference = 'Continue'
        try { $c = "$(& git config core.sshCommand 2>$null)" } finally { $ErrorActionPreference = $old }
        if (-not $c) { $env:GIT_SSH_COMMAND = 'ssh -o BatchMode=yes' }
    }
    $old = $ErrorActionPreference; $ErrorActionPreference = 'Continue'
    try { & git @args 2>&1 | ForEach-Object { "$_" } } finally { $ErrorActionPreference = $old }
}
function Check-Host([string]$url) { # refuse URLs whose host is not allowed
    if (-not (Is-Url $url)) { return }
    $hosts = @(Allowed-Hosts)
    if ($hosts.Count -eq 0) { return }
    if (-not $url.StartsWith('file:///', [StringComparison]::OrdinalIgnoreCase)) {   # file:///path: a folder on this machine, no host to ask
        $h = Url-Host $url
        if ($hosts -notcontains $h) { Die-C host_not_allowed "$h 不在允許的主機清單：$($hosts -join ' ')" }
    }
    # git config "insteadOf" rules can rewrite a URL; check where git really goes
    $real = (Git-Safe ls-remote --get-url $url | Select-Object -First 1)
    if ($real -and $real -ne $url -and (Is-Url $real)) { $h = Url-Host $real; if ($hosts -notcontains $h) { Die-C host_not_allowed "git 設定把網址改到 ${h}，不在允許的主機清單" } }
}
function Push-Urls([string]$dir, [string]$remote) { # every URL git may push REMOTE to (pushurl else url, insteadOf applied; pushInsteadOf too)
    $rules = @(Git-Q -C $dir config --get-regexp '^url\..*\.pushinsteadof$')
    foreach ($u in @(Git-Q -C $dir remote get-url --push --all $remote)) {
        if (-not $u) { continue }
        $u
        foreach ($r in $rules) {
            $i = $r.IndexOf(' '); if ($i -lt 0) { continue }
            $k = $r.Substring(0, $i); $v = $r.Substring($i + 1)
            if ($v -and $u.StartsWith($v)) { $k = $k.Substring(4); $k.Substring(0, $k.Length - 14) + $u.Substring($v.Length) }
        }
    }
}
function Check-PushUrls([string]$dir, [string]$remote) { foreach ($u in @(Push-Urls $dir $remote)) { Check-Host $u } }   # refuse when git would push REMOTE to a host that is not allowed
function Pull-Why([string]$d) { # why git pull --ff-only did not work there
    [void](Git-Safe -C $d fetch --quiet --no-recurse-submodules)
    if ($LASTEXITCODE -ne 0) { return '沒網路？' }
    if (@(Git-Q -C $d status --porcelain | Where-Object { $_ }).Count -gt 0) { return "$d 裡有自己改過、還沒送出的檔案；先送出或拿掉" }
    $n = "$(@(Git-Q -C $d rev-list --count '@{u}..HEAD') -join '')"
    if ($LASTEXITCODE -eq 0 -and $n -match '^[0-9]+$' -and $n -ne '0') { return "$d 有 $n 個來源沒有的 commit，跟來源分岔了" }
    "到 $d 打 git pull 看原因"
}
function Git-Err($out) { # the last lines git said (no user:password@), for the message
    foreach ($l in @(@($out | Where-Object { $_ }) | Select-Object -Last 3)) { Warn ("    " + ("$l" -replace '(://)[^/@ ]*@', '$1')) }
}
function Fetch-Source([string]$s) { # clone or fast-forward one source
    if (-not (Is-Url $s)) { if (-not (Test-Path -LiteralPath $s -PathType Container)) { Die "找不到來源資料夾：$s" }; return }
    Check-Host $s
    $d = Src-Dir $s
    if (M-Approvals) { Fetch-Approved $s $d; return }
    if (Test-Path -LiteralPath (Join-Path $d '.git')) {
        $o = @(Git-Safe -C $d pull --ff-only --quiet --no-recurse-submodules)
        if ($LASTEXITCODE -ne 0) { Warn "沒辦法更新 $(Src-Name $s)（$(Pull-Why $d)）"; Git-Err $o }
    } else {
        Ensure-Dir $KitSrc
        $o = @(Git-Safe clone --quiet --no-recurse-submodules $s $d)
        if ($LASTEXITCODE -ne 0) { Warn "沒辦法 clone $(Url-Safe $s)，git 說："; Git-Err $o; exit 1 }
    }
}

# ---------- approvals (kit init --approvals): only signed, approved versions of the sources (the same as unix/kit) ----------
# approved.txt (in the approvals repo) lists "<repo name> <commit>" lines and "serial: N";
# approved.txt.sig is an ssh signature (namespace agentkit) checked against the signers file.
$script:ApprovedRead = $false; $script:Approved = @(); $script:ApprovalsStale = $false   # Stale: the approvals repo could not be updated
function Approvals-Dir { Join-Path $KitSrc '.approvals' }
function Ssh-Keygen($a, [string]$in) { # ssh-keygen ARGS with file IN on its stdin byte for byte: @(exit code, what it said); exit -1 when it can't run
    $c = @(Get-Command ssh-keygen -CommandType Application -ErrorAction SilentlyContinue); if ($c.Count -eq 0) { return @(-1, '') }
    $psi = New-Object Diagnostics.ProcessStartInfo
    $psi.FileName = [string]$c[0].Path; $psi.Arguments = (@(foreach ($x in $a) { Ctx-Arg "$x" }) -join ' ')
    $win = $script:OnWindows
    if ($win) {   # through cmd: the file itself with < (Windows' ssh-keygen, Win32-OpenSSH 9.5, misreads data from a pipe: "incorrect
        # signature"), what it says on stderr to NUL (written to a pipe, as when a signature is wrong, it can wait there for minutes)
        $psi.Arguments = '/d /s /c ""' + $psi.FileName + '" ' + $psi.Arguments + ' < "' + $(if ($in) { $in } else { 'NUL' }) + '" 2>NUL"'; $psi.FileName = $env:ComSpec
    }
    $psi.UseShellExecute = $false; $psi.CreateNoWindow = $true
    $psi.RedirectStandardInput = -not $win; $psi.RedirectStandardOutput = $true; $psi.RedirectStandardError = $true
    $psi.StandardOutputEncoding = $Utf8
    $p = $null
    try {
        $p = [Diagnostics.Process]::Start($psi)
        $out = $p.StandardOutput.ReadToEndAsync(); [void]$p.StandardError.ReadToEndAsync()
        if (-not $win) { try { if ($in) { $b = [IO.File]::ReadAllBytes($in); $p.StandardInput.BaseStream.Write($b, 0, $b.Length) }; $p.StandardInput.BaseStream.Close() } catch { } }
        if (-not $p.WaitForExit(30000)) { Ctx-Kill $p; return @(-1, '') }
        $p.WaitForExit()
        @($p.ExitCode, [string]$out.Result)
    } catch { if ($p) { Ctx-Kill $p }; @(-1, '') }
    finally { if ($p) { try { $p.Dispose() } catch { } } }
}
function Approvals-Parse([string]$f) { # approved.txt -> @{ serial = the "serial:" line's number ('' when none); lines = "name sha" }
    $serial = $null; $ls = New-List
    foreach ($l in @([IO.File]::ReadAllText($f, $Utf8) -split "`n")) {
        $w = @("$l".Trim() -split '\s+' | Where-Object { $_ })
        if ($w.Count -ge 1 -and $w[0] -ceq 'serial:' -and $null -eq $serial) { $serial = if ($w.Count -ge 2) { $w[1] } else { '' } }
        if ($w.Count -eq 2 -and -not $w[0].StartsWith('#') -and $w[0] -cne 'serial:') { $ls.Add("$($w[0]) $($w[1])") }
    }
    @{ serial = "$serial"; lines = $ls.ToArray() }
}
function Appr-Sha($lines, [string]$n) { foreach ($l in @($lines)) { $w = "$l" -split ' '; if ($w[0] -ceq $n) { return $w[1] } }; $null }   # NAME's commit in "name sha" lines
function Appr-Lf([string]$f) { # a temp copy of FILE and FILE.sig without CR (what was signed: git with core.autocrlf=true, the Git for
    # Windows default, checks them out with CRLF); its FILE. Remove its folder after.
    $t = New-TempDir 'kit-appr.'; $l1 = [Text.Encoding]::GetEncoding(28591)   # (byte for byte)
    foreach ($x in $f, "$f.sig") { [IO.File]::WriteAllText((Join-Path $t (Split-Path -Leaf $x)), $l1.GetString([IO.File]::ReadAllBytes($x)).Replace("`r", ''), $l1) }
    Join-Path $t (Split-Path -Leaf $f)
}
function Approvals-SigOk([string]$f) { # FILE.sig is a good signature of FILE by the signers file (changes nothing)
    $s = $script:MSigners; $f = Appr-Lf $f
    try {
        $r = Ssh-Keygen @('-Y', 'find-principals', '-s', "$f.sig", '-f', $s) ''
        $ps = @(); if ($r[0] -eq 0) { $ps = @(@("$($r[1])" -split "`n" | ForEach-Object { $_.Trim() } | Where-Object { $_ }) | Select-Object -First 1) }
        if ($ps.Count -eq 0) {   # an ssh-keygen without find-principals: each name the signers file lists
            $ps = @(foreach ($l in @([IO.File]::ReadAllText($s, $Utf8) -split "`n")) {
                $l = $l.Trim(); if (-not $l -or $l.StartsWith('#')) { continue }
                foreach ($x in (($l -split '\s+')[0] -split ',')) { if ($x) { $x } }
            })
        }
        foreach ($p in $ps) { if ((Ssh-Keygen @('-Y', 'verify', '-f', $s, '-I', $p, '-n', 'agentkit', '-s', "$f.sig") $f)[0] -eq 0) { return $true } }
        $false
    } finally { Remove-Item -LiteralPath (Split-Path -Parent $f) -Recurse -Force -ErrorAction SilentlyContinue }
}
function Read-Approvals { # sets $script:Approved ("name sha" lines); $false when there is no valid signed list
    if ($script:ApprovedRead) { return $script:Approved.Count -gt 0 }
    $script:ApprovedRead = $true
    $a = M-Approvals; $d = Approvals-Dir
    if (Is-Url $a) {
        Check-Host $a
        if (Test-Path -LiteralPath (Join-Path $d '.git')) { [void](Git-Safe -C $d pull --ff-only -q --no-recurse-submodules); if ($LASTEXITCODE -ne 0) { $script:ApprovalsStale = $true; Warn '沒辦法更新核准紀錄（沒網路？）' } }
        else { Ensure-Dir $KitSrc; [void](Git-Safe clone -q --no-recurse-submodules $a $d); if ($LASTEXITCODE -ne 0) { Warn "沒辦法 clone 核准紀錄 $a"; return $false } }
    } else { $d = $a }
    $f = Join-Path $d 'approved.txt'
    if (-not ((Test-Path -LiteralPath $f -PathType Leaf) -and (Test-Path -LiteralPath "$f.sig" -PathType Leaf))) { Warn '核准紀錄裡沒有 approved.txt 和 approved.txt.sig'; return $false }
    if (-not (Test-Path -LiteralPath $script:MSigners -PathType Leaf)) { Warn "找不到 signers 檔：$($script:MSigners)"; return $false }
    if (-not (Approvals-SigOk $f)) { Warn '核准紀錄的簽章不對，不換版本（有人改過 approved.txt？）'; return $false }
    $ap = Approvals-Parse $f; $serial = $ap.serial; $old = "$(State-Get 'approvals' 'serial')"
    if ($serial -notmatch '^[0-9]+\z') { Warn '核准紀錄沒有 serial'; return $false }
    if ($old -match '^[0-9]+\z' -and [decimal]$serial -lt [decimal]$old) { Warn "核准紀錄比上次用的舊（serial ${serial} < ${old}），不換版本"; return $false }
    State-Set 'approvals' 'serial' $serial
    $script:Approved = @($ap.lines)
    $script:Approved.Count -gt 0
}
function Approved-Sha([string]$n) { if (-not (Read-Approvals)) { return $null }; Appr-Sha $script:Approved $n }
function Short-Sha([string]$h) { $h.Substring(0, [Math]::Min(12, $h.Length)) }
function Fetch-Approved([string]$s, [string]$d) { # check out the approved commit of a source, never anything else
    $n = Src-Name $s; $sha = Approved-Sha $n
    if (-not $sha) {
        if (Test-Path -LiteralPath (Join-Path $d '.git')) { Warn "$n 沒有有效的核准，繼續用現在的版本"; return }
        Die "$n 還沒核准，不能用（先在簽核的機器上 kit approve）"
    }
    if (Test-Path -LiteralPath (Join-Path $d '.git')) { [void](Git-Safe -C $d fetch -q --no-recurse-submodules origin); if ($LASTEXITCODE -ne 0) { Warn "沒辦法更新 ${n}（沒網路？）" } }
    else { Ensure-Dir $KitSrc; [void](Git-Safe clone -q --no-checkout --no-recurse-submodules $s $d); if ($LASTEXITCODE -ne 0) { Die "沒辦法 clone $s" } }
    $cur = "$(@(Git-Q -C $d rev-parse -q --verify HEAD) -join '')".Trim()
    if ($cur -eq $sha -and @(Git-Q -C $d status --porcelain | Where-Object { $_ }).Count -eq 0) { return }
    [void](Git-Q -C $d -c advice.detachedHead=false checkout -q -f --detach $sha)
    if ($LASTEXITCODE -ne 0) { Warn "$n 找不到核准的版本 $(Short-Sha $sha)（還沒 push？），繼續用現在的版本"; return }
    [void](Git-Q -C $d clean -qfdx)
    Say "kit：$n 換到核准的版本 $(Short-Sha $sha)"
}

function Item-Path([string]$dir, [string]$kind, [string]$name) {
    switch ($kind) {
        'rule' { Join-Path $dir "rules/$name.md" }
        'skill' { Join-Path $dir "skills/$name/SKILL.md" }
        'mcp' { Join-Path $dir "mcp/$name.yaml" }
        'agent' { Join-Path $dir "agents/$name.md" }
        'plugin' { Join-Path $dir "plugins/$name/.claude-plugin/plugin.json" }
    }
}
function Item-Src([string]$kind, [string]$name) { # the first source folder that has it (Find-Item's)
    foreach ($d in Src-Dirs) { if (Test-Path -LiteralPath (Item-Path $d $kind $name) -PathType Leaf) { return $d } }
    $null
}
function Find-Item([string]$kind, [string]$name) { # path in the first source that has it
    foreach ($d in Src-Dirs) { $p = Item-Path $d $kind $name; if (Test-Path -LiteralPath $p -PathType Leaf) { return $p } }
    $null
}
function Names-In([string]$dir, [string]$filter, [switch]$Dirs) {
    if (-not (Test-Path -LiteralPath $dir)) { return @() }
    $items = if ($Dirs) { Get-ChildItem -LiteralPath $dir -Directory | Where-Object { Test-Path -LiteralPath (Join-Path $_.FullName 'SKILL.md') } | ForEach-Object { $_.Name } }
             else { Get-ChildItem -LiteralPath $dir -File -Filter $filter | ForEach-Object { [IO.Path]::GetFileNameWithoutExtension($_.Name) } }
    $a = [string[]]@($items); [Array]::Sort($a, [StringComparer]::Ordinal); $a
}
function Available { # all kind:name in all sources
    Uniq @(foreach ($d in Src-Dirs) {
        foreach ($n in Names-In (Join-Path $d 'rules') '*.md') { "rule:$n" }
        foreach ($n in Names-In (Join-Path $d 'skills') '' -Dirs) { "skill:$n" }
        foreach ($n in Names-In (Join-Path $d 'mcp') '*.yaml') { "mcp:$n" }
        foreach ($n in Names-In (Join-Path $d 'agents') '*.md') { "agent:$n" }
        foreach ($n in Plugin-Names $d) { "plugin:$n" }
    })
}
function Kit-Items([string]$section) {
    Uniq @(foreach ($d in Src-Dirs) { foreach ($k in 'rule', 'skill', 'mcp', 'plugin') { foreach ($n in YGet (Join-Path $d 'kit.yaml') "$section.${k}s") { "${k}:$n" } } })
}
function Required-Deny { Uniq @(foreach ($d in Src-Dirs) { YGet (Join-Path $d 'kit.yaml') 'required.tools.deny' }) }
function Team-Compact { # the team's compact (kit.yaml compact: N, the first source that has one): the tools compact the conversation
    # at N% of the context window; '' when no source has one (kit leaves the tools' own setting)
    $v = @(foreach ($d in Src-Dirs) { YGet (Join-Path $d 'kit.yaml') 'compact' }) | Where-Object { $_ -ne '' } | Select-Object -First 1
    if (-not $v) { return '' }
    if ($v -cmatch '^[1-9][0-9]?$') { return $v }
    Warn "kit.yaml 的 compact 要是 1 到 99 的整數（對話用到幾 % 就壓縮），$v 不算：kit 不動各工具的設定"; ''
}
function Wanted { # required + added - removed
    $removed = M-Removed
    Uniq (@(Kit-Items 'required') + @(M-Added | Where-Object { $removed -notcontains $_ }))
}
function Of-Kind($items, [string]$kind) { @(foreach ($i in $items) { if ($i.StartsWith("${kind}:")) { $i.Substring($kind.Length + 1) } }) }

# ---------- MCP: read a pasted setup, take the secrets out, write kit's yaml; find the package ----------
# The same as unix/mcp.awk, line for line (read that for what each part does and for the lines it prints):
# Mcp-Read MODE LINES [NAME] [PIN] -> the lines mcp.awk prints (E L N T Y X V W R P). MODE: json (LINES: Json-Leaves
# joined by TAB), cmd, toml, yaml (LINES: Yaml-Lines of an MCP yaml kit has).
function Mr-New { New-Object System.Collections.Hashtable ([StringComparer]::Ordinal) }
function Mr-Fail([string]$c, [string]$m) { if (-not $script:Mr.errc) { $script:Mr.errc = $c; $script:Mr.errm = $m } }
function Mr-Emit([string]$s) { [void]$script:Mr.out.Append($s).Append("`n") }
# upper/lower case of A-Z only, as awk does with LC_ALL=C (ToLowerInvariant would also make the Kelvin sign a k)
function Mr-Lc([string]$s) { [regex]::Replace($s, '[A-Z]+', { param($m) $m.Value.ToLowerInvariant() }) }
function Mr-Uc([string]$s) { [regex]::Replace($s, '[a-z]+', { param($m) $m.Value.ToUpperInvariant() }) }
function Mr-Norm([string]$s) { ([regex]::Replace((Mr-Lc $s), '[^a-z0-9]+', '-')).Trim('-') }
function Mr-Srv([string]$nm) {
    if ($script:Mr.si.ContainsKey($nm)) { return $script:Mr.si[$nm] }
    $j = @{ name = $nm; f = (Mr-New); a = (Mr-New); an = 0; ca = (Mr-New); cn = 0; ek = (New-Object System.Collections.Generic.List[string]); ev = (New-Object System.Collections.Generic.List[string])
            hk = (New-Object System.Collections.Generic.List[string]); hv = (New-Object System.Collections.Generic.List[string]); wl = (New-Object System.Collections.Generic.List[string]); ws = (Mr-New) }
    $script:Mr.si[$nm] = $j; $script:Mr.list.Add($j); $j
}
function Mr-F($j, [string]$k) { $v = $j.f[$k]; if ($null -eq $v) { '' } else { [string]$v } }
function Mr-A($j, [int]$i) { $v = $j.a["$i"]; if ($null -eq $v) { '' } else { [string]$v } }
function Mr-AddArg($j, [string]$v) { $j.an++; $j.a["$($j.an)"] = $v }
function Mr-Wn($j, [string]$w) { if (-not $j.ws.ContainsKey($w)) { $j.ws[$w] = 1; $j.wl.Add($w) } }
function Mr-SetEnv($j, [string]$k, [string]$v) {
    if ($k -cnotmatch '^[A-Za-z_][A-Za-z0-9_]*$') { Mr-Wn $j "env 的 $k 不是環境變數的名字，略過"; return }
    for ($i = 0; $i -lt $j.ek.Count; $i++) { if ($j.ek[$i] -ceq $k) { $j.ev[$i] = $v; return } }
    $j.ek.Add($k); $j.ev.Add($v)
}
function Mr-SetHdr($j, [string]$k, [string]$v) {
    $v = $v.Trim(" `t".ToCharArray())
    if ($k -cnotmatch '^[A-Za-z0-9_-]+$') { Mr-Wn $j "header $k 的名字 kit 寫不下，略過"; return }
    for ($i = 0; $i -lt $j.hk.Count; $i++) { if ($j.hk[$i].ToLowerInvariant() -ceq $k.ToLowerInvariant()) { $j.hv[$i] = $v; return } }
    $j.hk.Add($k); $j.hv.Add($v)
}
function Mr-SetType($j, [string]$t) {
    $l = Mr-Lc $t
    if (@('stdio', 'http', 'sse') -ccontains $l) { $j.f['type'] = $l }
    elseif (@('streamable-http', 'streamable_http', 'streamablehttp', 'https') -ccontains $l) { $j.f['type'] = 'http' }
    else { Mr-Fail 'bad_config' "不認得的 type：$t（只能是 stdio、http、sse）" }
}
function Mr-Ctl([string]$s) { if ($s -cmatch '[\x01-\x1F\x7F]') { Mr-Fail 'bad_config' '值裡有控制字元（換行、TAB 這些），kit 不收' }; $s }
function Mr-Hex([string]$s) { $n = 0; foreach ($c in $s.ToLowerInvariant().ToCharArray()) { $n = $n * 16 + '0123456789abcdef'.IndexOf($c) }; $n }
function Mr-Chr([int]$n) { if ($n -ge 0x10000) { [char]::ConvertFromUtf32($n) } else { [string][char]$n } }

# JSON
function Mr-LoadJson($lines) {
    $form = ''
    foreach ($l in $lines) {
        $K = $l.Split("`t"); if ($K.Count -lt 2) { continue }
        if (@('mcpServers', 'servers', 'mcp_servers') -ccontains $K[0]) { $form = 'wrap' }
        elseif ($form -eq '' -and $K[0] -cmatch '^(command|url|type|args|env|headers|serverUrl|httpUrl|transport)$') { $form = 'bare' }
    }
    if ($form -eq '') { $form = 'map' }
    foreach ($l in $lines) {
        $K = @('') + $l.Split("`t"); $n = $K.Count - 1; if ($n -lt 2) { continue }
        if ($form -eq 'wrap') { if ($K[1] -cnotmatch '^(mcpServers|servers|mcp_servers)$' -or $n -lt 4) { continue }; $nm = $K[2]; $p = 3 }
        elseif ($form -eq 'map') { if ($n -lt 3) { continue }; $nm = $K[1]; $p = 2 }
        else { $nm = ''; $p = 1 }
        Mr-JField (Mr-Srv $nm) $K $p $n
    }
}
function Mr-JField($j, $K, [int]$p, [int]$n) {
    $f = $K[$p]; $raw = $K[$n]; $d = $n - $p
    if ($raw -cmatch '^[\[{]') { if ($f -cnotmatch '^(args|env|headers|command)$') { Mr-Wn $j "略過 $f（kit 不帶這個設定）" }; return }
    $v = Mr-JVal $raw
    if ($f -ceq 'type' -or $f -ceq 'transport') { if ($d -eq 1) { Mr-SetType $j $v } }
    elseif ($f -ceq 'command') {
        if ($d -eq 1) { $j.f['command'] = $v }
        elseif ($d -eq 2) { $i = Mr-Num $K[$p + 1]; $j.ca["$i"] = $v; if ($i -gt $j.cn) { $j.cn = $i } }
    }
    elseif ($f -ceq 'args') { if ($d -eq 2) { $i = Mr-Num $K[$p + 1]; $j.a["$i"] = $v; if ($i -gt $j.an) { $j.an = $i } } }
    elseif ($f -ceq 'env') { if ($d -eq 2) { Mr-SetEnv $j $K[$p + 1] $v } }
    elseif ($f -ceq 'headers') { if ($d -eq 2) { Mr-SetHdr $j $K[$p + 1] $v } }
    elseif (@('url', 'serverUrl', 'httpUrl') -ccontains $f) { if ($d -eq 1) { $j.f['url'] = $v } }
    elseif ($f -ceq 'description') { if ($d -eq 1) { $j.f['description'] = $v } }
    elseif ($f -ceq 'disabled' -and $v -ceq 'true') { Mr-Wn $j '原本是停用的（disabled），kit 照樣帶進來' }
    else { Mr-Wn $j "略過 $f（kit 不帶這個設定）" }
}
function Mr-Num([string]$s) { $m = [regex]::Match($s, '^[0-9]+'); if ($m.Success) { [int]$m.Value } else { 0 } }
function Mr-JVal([string]$raw) {
    if (-not $raw.StartsWith('"')) { if ($raw -ceq 'null') { return '' }; return $raw }
    Mr-Ctl (Mr-JUnq $raw.Substring(1, $raw.Length - 2))
}
function Mr-JUnq([string]$s) {
    $o = New-Object System.Text.StringBuilder
    for ($i = 0; $i -lt $s.Length; $i++) {
        $c = $s[$i]
        if ($c -ne '\') { [void]$o.Append($c); continue }
        $i++; $c = if ($i -lt $s.Length) { $s[$i] } else { '' }
        if ($c -ceq 'u') {
            $n = Mr-Hex (Mr-Sub $s ($i + 1) 4); $i += 4
            if ($n -ge 55296 -and $n -lt 56320 -and (Mr-Sub $s ($i + 1) 2) -eq '\u') { $lo = Mr-Hex (Mr-Sub $s ($i + 3) 4); $n = 65536 + ($n - 55296) * 1024 + ($lo - 56320); $i += 6 }
            if ($n -lt 32) { [void]$o.Append([char]1) } else { try { [void]$o.Append((Mr-Chr $n)) } catch { [void]$o.Append([char]1) } }
        } elseif ('nrtbf'.IndexOf([string]$c) -ge 0 -and "$c" -ne '') { [void]$o.Append([char]1) }
        else { [void]$o.Append($c) }
    }
    $o.ToString()
}
function Mr-Sub([string]$s, [int]$i, [int]$n) { if ($i -ge $s.Length) { return '' }; if ($i + $n -gt $s.Length) { $n = $s.Length - $i }; $s.Substring($i, $n) }

# claude mcp add / codex mcp add lines
function Mr-LoadCmd($lines) {
    $l = ''
    foreach ($e0 in $lines) {
        $e = $e0 -replace '[ \t]+$', ''
        if ($e -cmatch '(\\|`|\^)$') { $l += $e.Substring(0, $e.Length - 1) + ' '; continue }
        $l += $e
        if ($l -cmatch '^[ \t]*(#.*)?$' -or $l -cmatch '^[ \t]*(\$|>|PS[^>]*>)[ \t]*$') { $l = ''; continue }
        Mr-CmdLine $l; $l = ''
        if ($script:Mr.errc) { return }
    }
    if ($l -ne '') { Mr-CmdLine $l }
}
function Mr-Dollar([string]$s, [int]$i) { # at a $ (index I): @(what it means, where to go on)
    $r = $s.Substring($i)
    if ($r.StartsWith('$(')) { Mr-Fail 'bad_config' '不接受 $( ) 指令替換'; return @('', $s.Length) }
    $m = [regex]::Match($r, '^\$\{[A-Za-z_][A-Za-z0-9_]*(:-[^}]*)?\}'); if ($m.Success) { return @($m.Value, ($i + $m.Length)) }
    $m = [regex]::Match($r, '^\$env:[A-Za-z_][A-Za-z0-9_]*'); if ($m.Success) { return @(('${' + $m.Value.Substring(5) + '}'), ($i + $m.Length)) }
    $m = [regex]::Match($r, '^\$[A-Za-z_][A-Za-z0-9_]*'); if ($m.Success) { return @(('${' + $m.Value.Substring(1) + '}'), ($i + $m.Length)) }
    @('$', ($i + 1))
}
function Mr-Tokenize([string]$s) {
    $T = New-Object System.Collections.Generic.List[string]
    $w = New-Object System.Text.StringBuilder; $inw = $false; $n = $s.Length; $i = 0
    while ($i -lt $n) {
        $c = $s[$i]
        if ($c -eq ' ' -or $c -eq "`t") { if ($inw) { $T.Add($w.ToString()); [void]$w.Clear(); $inw = $false }; $i++; continue }
        $inw = $true
        $nx = if ($i + 1 -lt $n) { [string]$s[$i + 1] } else { '' }
        if ($c -eq "'") {
            $j = $s.IndexOf("'", $i + 1); if ($j -lt 0) { Mr-Fail 'bad_config' '引號沒有關好'; return , $T }
            [void]$w.Append($s.Substring($i + 1, $j - $i - 1)); $i = $j + 1; continue
        }
        if ($c -eq '"') {
            $i++
            while ($i -lt $n -and $s[$i] -ne '"') {
                $c = $s[$i]; $nx = if ($i + 1 -lt $n) { [string]$s[$i + 1] } else { '' }
                if ($c -eq '\' -and $nx -ne '' -and '"\$`'.IndexOf($nx) -ge 0) { [void]$w.Append($nx); $i += 2; continue }
                if ($c -eq '`') { Mr-Fail 'bad_config' '不接受 ` 指令替換'; return , $T }
                if ($c -eq '$') { $d = Mr-Dollar $s $i; [void]$w.Append($d[0]); $i = $d[1]; continue }
                [void]$w.Append($c); $i++
            }
            if ($i -ge $n) { Mr-Fail 'bad_config' '引號沒有關好'; return , $T }
            $i++; continue
        }
        if ($c -eq '\' -and $nx -ne '' -and " `"'\`$".IndexOf($nx) -ge 0) { [void]$w.Append($nx); $i += 2; continue }
        if ($c -eq '`') { Mr-Fail 'bad_config' '不接受 ` 指令替換'; return , $T }
        if ($c -eq '$') { $d = Mr-Dollar $s $i; [void]$w.Append($d[0]); $i = $d[1]; continue }
        if ($c -eq '%') { $m = [regex]::Match($s.Substring($i), '^%[A-Za-z_][A-Za-z0-9_]*%'); if ($m.Success) { [void]$w.Append('${' + $m.Value.Substring(1, $m.Length - 2) + '}'); $i += $m.Length; continue } }
        if (';&|<>()'.IndexOf($c) -ge 0) { Mr-Fail 'bad_config' '只接受 claude mcp add 或 codex mcp add（不接受 ; & | < > 這些）'; return , $T }
        [void]$w.Append($c); $i++
    }
    if ($inw) { $T.Add($w.ToString()) }
    , $T
}
function Mr-Opt([string]$t) { # @(option, value, has a value)
    $m = [regex]::Match($t, '^--[^=]*='); if ($m.Success) { return @($t.Substring(0, $m.Length - 1), $t.Substring($m.Length), $true) }
    @($t, '', $false)
}
function Mr-T($T, [int]$p) { if ($p -ge 1 -and $p -le $T.Count) { $T[$p - 1] } else { '' } }
function Mr-KvEnv($j, [string]$s) { $e = $s.IndexOf('='); if ($e -lt 0) { Mr-Fail 'bad_config' '--env 要寫成 名字=值'; return }; Mr-SetEnv $j $s.Substring(0, $e) $s.Substring($e + 1) }
function Mr-KvHdr($j, [string]$s) { $e = $s.IndexOf(':'); if ($e -lt 0) { Mr-Fail 'bad_config' '--header 要寫成 "名字: 值"'; return }; Mr-SetHdr $j $s.Substring(0, $e) $s.Substring($e + 1) }
function Mr-CmdLine([string]$s) {
    $tk = Mr-Tokenize $s; if ($script:Mr.errc -or $tk.Count -eq 0) { return }
    $p = 1
    if ((Mr-T $tk $p) -cmatch '^(\$|>)$') { $p++ }
    $prog = (Mr-T $tk $p) -replace '^.*[/\\]', '' -replace '\.(exe|cmd)$', ''
    if (($prog -cne 'claude' -and $prog -cne 'codex') -or (Mr-T $tk ($p + 1)) -cne 'mcp') { Mr-Fail 'bad_config' '看不懂貼上的內容：只接受 JSON、Codex 的 config.toml、claude mcp add 或 codex mcp add'; return }
    if ((Mr-T $tk ($p + 2)) -ceq 'add-json') { Mr-Fail 'bad_config' 'claude mcp add-json：請直接貼它的 JSON（存成檔案）'; return }
    if ((Mr-T $tk ($p + 2)) -cne 'add') { Mr-Fail 'bad_config' "只接受 $prog mcp add"; return }
    if ($prog -ceq 'claude') { Mr-ClaudeAdd $tk ($p + 3) } else { Mr-CodexAdd $tk ($p + 3) }
}
function Mr-ClaudeAdd($tk, [int]$p) {
    $pos = New-Object System.Collections.Generic.List[string]; $tr = ''; $PE = @(); $PH = @(); $pw = ''; $TN = $tk.Count
    for (; $p -le $TN; $p++) {
        $t = Mr-T $tk $p
        if ($t -ceq '--') { $p++; break }
        $o = @('', '', $false); if ($t.StartsWith('-')) { $o = Mr-Opt $t }
        if ($t.StartsWith('-') -and ($pos.Count -lt 2 -or $o[0] -cmatch '^(-t|--transport|-s|--scope|-e|--env|-H|--header)$')) {
            switch -CaseSensitive ($o[0]) {
                { $_ -eq '-t' -or $_ -eq '--transport' } { if ($o[2]) { $tr = $o[1] } else { $p++; $tr = Mr-T $tk $p }; break }
                { $_ -eq '-s' -or $_ -eq '--scope' } { if (-not $o[2]) { $p++ }; break }
                { $_ -eq '-e' -or $_ -eq '--env' } { if ($o[2]) { $PE += $o[1] } else { while ($p -lt $TN -and (Mr-T $tk ($p + 1)) -cmatch '^[A-Za-z_][A-Za-z0-9_]*=') { $p++; $PE += (Mr-T $tk $p) } }; break }
                { $_ -eq '-H' -or $_ -eq '--header' } { if ($o[2]) { $PH += $o[1] } else { while ($p -lt $TN -and (Mr-T $tk ($p + 1)) -cmatch '^[A-Za-z0-9_-]+:') { $p++; $PH += (Mr-T $tk $p) } }; break }
                { $_ -eq '--client-id' -or $_ -eq '--callback-port' } { if (-not $o[2]) { $p++ }; $pw += $o[0] + ' '; break }
                '--client-secret' { $pw += $o[0] + ' '; break }
                default { Mr-Fail 'bad_config' "claude mcp add 的 $($o[0]) kit 不認得"; return }
            }
            continue
        }
        $pos.Add($t)
    }
    $L = New-Object System.Collections.Generic.List[string]
    for ($i = 1; $i -lt $pos.Count; $i++) { $L.Add($pos[$i]) }
    for (; $p -le $TN; $p++) { $L.Add((Mr-T $tk $p)) }
    if ($pos.Count -lt 1 -or $L.Count -lt 1) { Mr-Fail 'bad_config' 'claude mcp add 要有名字和要跑的程式（或網址）'; return }
    $j = Mr-Srv $pos[0]
    foreach ($e in $PE) { Mr-KvEnv $j $e }
    foreach ($h in $PH) { Mr-KvHdr $j $h }
    if ($pw) { Mr-Wn $j "略過 $pw（OAuth 的設定 kit 不帶，第一次連線時 Claude 會自己問）" }
    if ($tr) { Mr-SetType $j $tr } elseif ($L[0] -cmatch '^https?://') { $j.f['type'] = 'http' }
    $ty = Mr-F $j 'type'
    if ($ty -ceq 'http' -or $ty -ceq 'sse') { $j.f['url'] = $L[0]; if ($L.Count -gt 1) { Mr-Wn $j '網址後面多的參數略過' } }
    else { $j.f['command'] = $L[0]; for ($i = 1; $i -lt $L.Count; $i++) { Mr-AddArg $j $L[$i] } }
}
function Mr-CodexAdd($tk, [int]$p) {
    $nm = ''; $url = ''; $bv = ''; $E3 = @(); $TN = $tk.Count
    for (; $p -le $TN; $p++) {
        $t = Mr-T $tk $p
        if ($t -ceq '--') { $p++; break }
        if ($t.StartsWith('-')) {
            $o = Mr-Opt $t
            if ($o[0] -ceq '--env') { if ($o[2]) { $E3 += $o[1] } else { $p++; $E3 += (Mr-T $tk $p) } }
            elseif ($o[0] -ceq '--url') { if ($o[2]) { $url = $o[1] } else { $p++; $url = Mr-T $tk $p } }
            elseif ($o[0] -ceq '--bearer-token-env-var') { if ($o[2]) { $bv = $o[1] } else { $p++; $bv = Mr-T $tk $p } }
            else { Mr-Fail 'bad_config' "codex mcp add 的 $($o[0]) kit 不認得"; return }
            continue
        }
        if ($nm -eq '') { $nm = $t; continue }
        break
    }
    if ($nm -eq '') { Mr-Fail 'bad_config' 'codex mcp add 要有名字'; return }
    $j = Mr-Srv $nm
    foreach ($e in $E3) { Mr-KvEnv $j $e }
    if ($url -ne '') {
        $j.f['type'] = 'http'; $j.f['url'] = $url
        if ($bv -ne '') { Mr-SetHdr $j 'Authorization' ('Bearer ${' + $bv + '}') }
        if ($p -le $TN) { Mr-Wn $j '網址後面多的參數略過' }
        return
    }
    if ($p -gt $TN) { Mr-Fail 'bad_config' 'codex mcp add 要有 -- 後面要跑的程式（或 --url）'; return }
    $j.f['command'] = Mr-T $tk $p; $p++
    for (; $p -le $TN; $p++) { Mr-AddArg $j (Mr-T $tk $p) }
}

# Codex config.toml (a cursor $script:Mr.p over the text $script:Mr.s, from 0)
function Mr-C { $m = $script:Mr; if ($m.p -lt $m.s.Length) { [string]$m.s[$m.p] } else { '' } }
function Mr-LoadToml($lines) {
    $m = $script:Mr; $m.s = (@($lines) -join "`n") + "`n"; $m.p = 0; $tn = 0; $TK = @()
    while ($m.p -lt $m.s.Length) {
        Mr-Tws; if ($m.p -ge $m.s.Length) { break }
        $c = Mr-C
        if ($c -eq "`n") { $m.p++; continue }
        if ($c -eq '#') { Mr-Teol; continue }
        if ($c -eq '[') {
            $m.p++; if ((Mr-C) -eq '[') { Mr-Fail 'bad_config' 'config.toml 的 [[ ]] kit 看不懂'; return }
            $TK = @(Mr-TKeys); $tn = $TK.Count; Mr-Tws; if ((Mr-C) -ne ']') { Mr-Fail 'bad_config' 'config.toml 的 [ ] 沒寫好'; return }
            $m.p++; Mr-Teol; continue
        }
        $K = @(Mr-TKeys); Mr-Tws
        if ((Mr-C) -ne '=') { Mr-Fail 'bad_config' 'config.toml 看不懂（要是 名字 = 值）'; return }
        $m.p++; Mr-Tws; Mr-TVal; if ($m.errc) { return }
        Mr-TAssign (@($TK | Select-Object -First $tn) + $K)
        Mr-Teol
    }
}
function Mr-Tws { $m = $script:Mr; while ($m.p -lt $m.s.Length -and " `t`r".IndexOf($m.s[$m.p]) -ge 0) { $m.p++ } }
function Mr-Teol { $m = $script:Mr; while ($m.p -lt $m.s.Length -and $m.s[$m.p] -ne "`n") { $m.p++ } }
function Mr-Tgap { $m = $script:Mr; while ($m.p -lt $m.s.Length) { if (" `t`r`n,".IndexOf($m.s[$m.p]) -ge 0) { $m.p++ } elseif ($m.s[$m.p] -eq '#') { Mr-Teol } else { break } } }
function Mr-TKeys {
    $m = $script:Mr; $K = New-Object System.Collections.Generic.List[string]
    while ($true) {
        Mr-Tws; $c = Mr-C
        if ($c -eq '"' -or $c -eq "'") { $K.Add((Mr-TStr)) }
        else { $x = [regex]::Match($m.s.Substring($m.p), '^[A-Za-z0-9_-]+'); if (-not $x.Success) { return $K.ToArray() }; $K.Add($x.Value); $m.p += $x.Length }
        Mr-Tws; if ((Mr-C) -ne '.') { return $K.ToArray() }
        $m.p++
    }
}
function Mr-TStr {
    $m = $script:Mr; $q = Mr-C; $m.p++; $o = New-Object System.Text.StringBuilder
    if ((Mr-Sub $m.s $m.p 2) -eq "$q$q") { Mr-Fail 'bad_config' 'config.toml 的多行字串 kit 看不懂'; return '' }
    while ($m.p -lt $m.s.Length) {
        $c = Mr-C
        if ($c -eq $q) { $m.p++; return (Mr-Ctl $o.ToString()) }
        if ($c -eq "`n") { break }
        if ($q -eq '"' -and $c -eq '\') {
            $m.p++; $c = Mr-C
            if ($c -ceq 'u' -or $c -ceq 'U') { $n = if ($c -ceq 'u') { 4 } else { 8 }; try { [void]$o.Append((Mr-Chr (Mr-Hex (Mr-Sub $m.s ($m.p + 1) $n)))) } catch { [void]$o.Append([char]1) }; $m.p += $n + 1; continue }
            if ($c -ne '' -and 'nrtbf'.IndexOf($c) -ge 0) { [void]$o.Append([char]1) } else { [void]$o.Append($c) }
            $m.p++; continue
        }
        [void]$o.Append($c); $m.p++
    }
    Mr-Fail 'bad_config' 'config.toml 的引號沒有關好'; ''
}
function Mr-TScalar {
    $m = $script:Mr; $c = Mr-C
    if ($c -eq '"' -or $c -eq "'") { return (Mr-TStr) }
    $x = [regex]::Match($m.s.Substring($m.p), '^[A-Za-z0-9_.:+-]+'); if ($x.Success) { $m.p += $x.Length; return $x.Value }
    Mr-Fail 'bad_config' 'config.toml 有 kit 看不懂的值'; ''
}
function Mr-TVal { # $script:Mr.vt: s (vs), a (vi), t (vk, vv)
    $m = $script:Mr; $c = Mr-C; $m.vi = New-Object System.Collections.Generic.List[string]; $m.vk = New-Object System.Collections.Generic.List[string]; $m.vv = New-Object System.Collections.Generic.List[string]
    if ($c -eq '[') {
        $m.vt = 'a'; $m.p++
        while ($true) { Mr-Tgap; if ((Mr-C) -eq ']') { $m.p++; return }; if ($m.p -ge $m.s.Length -or $m.errc) { Mr-Fail 'bad_config' 'config.toml 的 [ ] 沒寫好'; return }; $m.vi.Add((Mr-TScalar)) }
    }
    if ($c -eq '{') {
        $m.vt = 't'; $m.p++
        while ($true) {
            Mr-Tgap; if ((Mr-C) -eq '}') { $m.p++; return }
            if ($m.p -ge $m.s.Length -or $m.errc) { Mr-Fail 'bad_config' 'config.toml 的 { } 沒寫好'; return }
            $k = @(Mr-TKeys); Mr-Tws; if ((Mr-C) -ne '=') { Mr-Fail 'bad_config' 'config.toml 的 { } 沒寫好'; return }
            $m.p++; Mr-Tws; $m.vk.Add($(if ($k.Count) { $k[0] } else { '' })); $m.vv.Add((Mr-TScalar))
        }
    }
    $m.vt = 's'; $m.vs = Mr-TScalar
}
function Mr-TAssign($K) {
    $m = $script:Mr; $n = @($K).Count
    if ($n -lt 3 -or $K[0] -cne 'mcp_servers') { return }
    $j = Mr-Srv $K[1]; $f = $K[2]
    if ($n -eq 4 -and $m.vt -eq 's') {
        if ($f -ceq 'env') { Mr-SetEnv $j $K[3] $m.vs } elseif ($f -ceq 'http_headers') { Mr-SetHdr $j $K[3] $m.vs }
        elseif ($f -ceq 'env_http_headers') { Mr-SetHdr $j $K[3] ('${' + $m.vs + '}') } else { Mr-Wn $j "略過 $f（kit 不帶這個設定）" }
        return
    }
    if ($n -ne 3) { return }
    if ($f -ceq 'command' -and $m.vt -eq 's') { $j.f['command'] = $m.vs }
    elseif ($f -ceq 'args' -and $m.vt -eq 'a') { foreach ($v in $m.vi) { Mr-AddArg $j $v } }
    elseif ($f -ceq 'url' -and $m.vt -eq 's') { $j.f['url'] = $m.vs }
    elseif ($f -ceq 'env' -and $m.vt -eq 't') { for ($i = 0; $i -lt $m.vk.Count; $i++) { Mr-SetEnv $j $m.vk[$i] $m.vv[$i] } }
    elseif ($f -ceq 'env_vars' -and $m.vt -eq 'a') { foreach ($v in $m.vi) { Mr-SetEnv $j $v ('${' + $v + '}') } }
    elseif ($f -ceq 'http_headers' -and $m.vt -eq 't') { for ($i = 0; $i -lt $m.vk.Count; $i++) { Mr-SetHdr $j $m.vk[$i] $m.vv[$i] } }
    elseif ($f -ceq 'env_http_headers' -and $m.vt -eq 't') { for ($i = 0; $i -lt $m.vk.Count; $i++) { Mr-SetHdr $j $m.vk[$i] ('${' + $m.vv[$i] + '}') } }
    elseif ($f -ceq 'bearer_token_env_var' -and $m.vt -eq 's') { Mr-SetHdr $j 'Authorization' ('Bearer ${' + $m.vs + '}') }
    elseif ($f -ceq 'enabled' -and $m.vt -eq 's' -and $m.vs -ceq 'false') { Mr-Wn $j '原本是停用的（enabled = false），kit 照樣帶進來' }
    else { Mr-Wn $j "略過 $f（kit 不帶這個設定）" }
}

# a yaml kit has
function Mr-LoadYaml($lines, [string]$name) {
    $j = Mr-Srv $name
    foreach ($l in $lines) {
        $e = $l.IndexOf("`t"); if ($e -lt 0) { continue }
        $k = $l.Substring(0, $e); $v = $l.Substring($e + 1)
        if ($k -ceq 'args[]') { Mr-AddArg $j $v }
        elseif ($k.StartsWith('env.')) { $j.ek.Add($k.Substring(4)); $j.ev.Add($v) }
        elseif ($k.StartsWith('headers.')) { $j.hk.Add($k.Substring(8)); $j.hv.Add($v) }
        elseif ($k -ceq 'type') { $j.f['type'] = $v }
        elseif (@('command', 'url', 'description') -ccontains $k) { $j.f[$k] = $v }
        elseif ($k -ceq 'not_secret[]' -or $k -ceq 'not_secret') { $script:Mr.notsec[$v] = 1 }
    }
}

# secrets
function Mr-SecName([string]$k) {
    $s = New-Object System.Text.StringBuilder
    for ($i = 0; $i -lt $k.Length; $i++) { $c = [string]$k[$i]; if ($c -cmatch '[A-Z]' -and $i -gt 0 -and ([string]$k[$i - 1]) -cmatch '[a-z0-9]') { [void]$s.Append('_') }; [void]$s.Append($c) }
    foreach ($p in [regex]::Split((Mr-Uc $s.ToString()), '[^A-Z0-9]+')) {
        if ($p -cmatch 'KEY|TOKEN|SECRET|PASSWORD|PASSWD|PASSPHRASE|CREDENTIAL|COOKIE|SESSION' -or $p -cmatch '^(PAT|PASS|PWD|PW)$') { return $true }
        if ($p -cmatch 'AUTH' -and $p -cne 'AUTHOR' -and $p -cne 'AUTHORS') { return $true }
    }
    $false
}
function Mr-SecPlain([string]$v) {
    $v -eq '' -or $v.Contains('${') -or (Mr-Lc $v) -cmatch '^(true|false|yes|no|on|off|null|none)$' -or $v -cmatch '^[0-9][0-9.]*$' -or $v -cmatch '^(/|~/|\./|\.\./|[A-Za-z]:[\\/])' -or $v -cmatch '^[A-Za-z][A-Za-z0-9+.-]*://'
}
function Mr-SecToken([string]$v) {
    if ($v.Contains('${') -or $v -cnotmatch '^[A-Za-z0-9_+=/.-]+$') { return $false }
    $n = $v.Length
    $m = [regex]::Match($v, '^(sk-|sk_live_|sk_test_|rk_live_|ghp_|gho_|ghu_|ghs_|ghr_|github_pat_|glpat-|xox[abprs]-|AKIA|ASIA|AIza|eyJ)')
    if ($m.Success -and $n - $m.Length -ge 8) { return $true }
    # long and random: upper and lower case and digits, mixed up (words are not: AcmeCorpProduction2024 is 7 runs in 22)
    if ($n -ge 20 -and -not $v.StartsWith('/') -and $v -cmatch '[A-Z]' -and $v -cmatch '[a-z]' -and $v -cmatch '[0-9]' -and [regex]::Matches($v, '[A-Z]+|[a-z]+|[0-9]+|[^A-Za-z0-9]+').Count * 5 -ge $n * 2) { if ([regex]::Matches($v, '[._/-]').Count -le 3) { return $true } }
    if ($n -ge 32 -and $v -cmatch '^[0-9A-Fa-f]+$' -and $v -cmatch '[0-9]' -and $v -cmatch '[A-Fa-f]') { return $true }
    $false
}
function Mr-VName([string]$k) { ([regex]::Replace((Mr-Uc ($k -replace '^-+', '')), '[^A-Z0-9]+', '_')).Trim('_') }
function Mr-NewVar([string]$base) { $v = $base; $i = 2; while ($script:Mr.used.ContainsKey($v)) { $v = "${base}_$i"; $i++ }; $script:Mr.used[$v] = 1; $v }
function Mr-Secret([string]$where, [string]$base) { $v = Mr-NewVar $base; if (-not $script:Mr.notsec.ContainsKey($where)) { Mr-Emit "X`t$where`t$v" }; $v }
function Mr-Defaults([string]$v, [string]$where) { # ${VAR:-default} with a secret as the default -> ${VAR} (an X line)
    $o = New-Object System.Text.StringBuilder
    while (($m = [regex]::Match($v, '\$\{[A-Za-z_][A-Za-z0-9_]*:-[^}]*\}')).Success) {
        $r = $m.Value; [void]$o.Append($v.Substring(0, $m.Index)); $v = $v.Substring($m.Index + $m.Length)
        $e = $r.IndexOf(':-'); $nm = $r.Substring(2, $e - 2); $d = $r.Substring($e + 2, $r.Length - $e - 3)
        if (((Mr-SecName $nm) -and -not (Mr-SecPlain $d)) -or (Mr-SecToken $d)) {
            $r = '${' + $nm + '}'; if (-not $script:Mr.notsec.ContainsKey($where)) { Mr-Emit "X`t$where`t$nm" }
        }
        [void]$o.Append($r)
    }
    $o.ToString() + $v
}
function Mr-UsedVars([string]$s) { foreach ($x in [regex]::Matches($s, '\$\{([A-Za-z_][A-Za-z0-9_]*)')) { $script:Mr.used[$x.Groups[1].Value] = 1 } }
function Mr-UrlStrip([string]$u, [string]$where) {
    $m = [regex]::Match($u, '^[A-Za-z][A-Za-z0-9+.-]*://'); if (-not $m.Success) { return $u }
    $sv = $script:Mr.sv
    $sch = $m.Value; $rest = $u.Substring($m.Length)
    $frag = ''; $i = $rest.IndexOf('#'); if ($i -ge 0) { $frag = $rest.Substring($i); $rest = $rest.Substring(0, $i) }
    $q = ''; $hq = $false; $i = $rest.IndexOf('?'); if ($i -ge 0) { $q = $rest.Substring($i + 1); $rest = $rest.Substring(0, $i); $hq = $true }
    $i = $rest.IndexOf('/'); if ($i -ge 0) { $auth = $rest.Substring(0, $i); $path = $rest.Substring($i) } else { $auth = $rest; $path = '' }
    $at = $auth.LastIndexOf('@')
    if ($at -ge 0) {
        $ui = $auth.Substring(0, $at); $c = $ui.IndexOf(':')
        if ($c -ge 0) { $pw = $ui.Substring($c + 1); if ($pw -ne '' -and -not $pw.Contains('${')) { $ui = $ui.Substring(0, $c + 1) + '${' + (Mr-Secret $where "${sv}_PASSWORD") + '}' } }
        elseif (Mr-SecToken $ui) { $ui = '${' + (Mr-Secret $where "${sv}_TOKEN") + '}' }
        $auth = $ui + $auth.Substring($at)
    }
    $parts = $path.Split('/'); if ($path -eq '') { $parts = @() }
    for ($i = 0; $i -lt $parts.Count; $i++) { if (Mr-SecToken $parts[$i]) { $parts[$i] = '${' + (Mr-Secret $where "${sv}_SECRET") + '}' } }
    $path = $parts -join '/'
    if ($hq) {
        $qs = $q.Split('&'); if ($q -eq '') { $qs = @() }
        for ($i = 0; $i -lt $qs.Count; $i++) {
            $c = $qs[$i].IndexOf('=')
            if ($c -ge 0) { $k = $qs[$i].Substring(0, $c); $v = $qs[$i].Substring($c + 1); if ($v -ne '' -and -not $v.Contains('${') -and ((Mr-SecName $k) -or (Mr-SecToken $v))) { $qs[$i] = $k + '=${' + (Mr-Secret $where "${sv}_$(Mr-VName $k)") + '}' } }
        }
        $q = '?' + ($qs -join '&')
    }
    $sch + $auth + $path + $q + $frag
}
function Mr-Strip($j) {
    $sv = $script:Mr.sv; $ns = $script:Mr.notsec; $B = Mr-New
    # first a secret as the default of a ${VAR:-…}; a field the yaml calls not_secret is put back as it was at the end
    for ($i = 0; $i -lt $j.ek.Count; $i++) { $B["env.$($j.ek[$i])"] = $j.ev[$i]; $j.ev[$i] = Mr-Defaults $j.ev[$i] "env.$($j.ek[$i])" }
    for ($i = 0; $i -lt $j.hk.Count; $i++) { $B["headers.$($j.hk[$i])"] = $j.hv[$i]; $j.hv[$i] = Mr-Defaults $j.hv[$i] "headers.$($j.hk[$i])" }
    for ($i = 1; $i -le $j.an; $i++) { $B["args[$i]"] = Mr-A $j $i; $j.a["$i"] = Mr-Defaults (Mr-A $j $i) "args[$i]" }
    $B['url'] = Mr-F $j 'url'; $j.f['url'] = Mr-Defaults (Mr-F $j 'url') 'url'
    for ($i = 0; $i -lt $j.ek.Count; $i++) {
        $k = $j.ek[$i]; $v = $j.ev[$i]; $w = "env.$k"
        if ($v.Contains('${')) { continue }
        if ($v -cmatch '^[A-Za-z][A-Za-z0-9+.-]*://') { $j.ev[$i] = Mr-UrlStrip $v $w }
        elseif (((Mr-SecName $k) -and -not (Mr-SecPlain $v)) -or (Mr-SecToken $v)) { $j.ev[$i] = '${' + (Mr-Secret $w $k) + '}' }
    }
    for ($i = 0; $i -lt $j.hk.Count; $i++) {
        $k = $j.hk[$i]; $v = $j.hv[$i]; $w = "headers.$k"; $lk = Mr-Lc $k
        if ($v.Contains('${') -or $v -eq '') { continue }
        if ($lk -ceq 'authorization' -or $lk -ceq 'proxy-authorization') {
            $m = [regex]::Match($v, '^(Bearer|Basic|Token|Bot|bearer|basic|token) +')
            if ($m.Success) { $j.hv[$i] = $m.Value + '${' + (Mr-Secret $w "${sv}_TOKEN") + '}' } else { $j.hv[$i] = '${' + (Mr-Secret $w "${sv}_TOKEN") + '}' }
        } elseif ($lk -ceq 'cookie') { $j.hv[$i] = '${' + (Mr-Secret $w "${sv}_COOKIE") + '}' }
        elseif (((Mr-SecName $k) -and -not (Mr-SecPlain $v)) -or (Mr-SecToken $v)) { $k = (Mr-VName $k) -replace '^X_', ''; $j.hv[$i] = '${' + (Mr-Secret $w "${sv}_$k") + '}' }
    }
    if ((Mr-F $j 'url') -ne '') { $j.f['url'] = Mr-UrlStrip (Mr-F $j 'url') 'url' }
    $prev = ''
    for ($i = 1; $i -le $j.an; $i++) {
        $v = Mr-A $j $i; $w = "args[$i]"
        if ($v.Contains('${')) { $prev = $v; continue }
        if ($v -cmatch '^[A-Za-z][A-Za-z0-9+.-]*://') { $j.a["$i"] = Mr-UrlStrip $v $w }
        elseif ($v -cmatch '^--?[A-Za-z0-9][A-Za-z0-9_-]*=' -or $v -cmatch '^[A-Za-z_][A-Za-z0-9_]*=') {
            $e = $v.IndexOf('='); $k = $v.Substring(0, $e); $v = $v.Substring($e + 1)
            if ($v -cmatch '^[A-Za-z][A-Za-z0-9+.-]*://') { $j.a["$i"] = $k + '=' + (Mr-UrlStrip $v $w) }
            elseif (((Mr-SecName $k) -and -not (Mr-SecPlain $v)) -or (Mr-SecToken $v)) { $b = if ($k.StartsWith('-')) { "${sv}_$(Mr-VName $k)" } else { $k }; $j.a["$i"] = $k + '=${' + (Mr-Secret $w $b) + '}' }
        }
        elseif ($prev -cmatch '^--?[A-Za-z]' -and -not $prev.Contains('=') -and -not $v.StartsWith('-') -and (Mr-SecName $prev) -and -not (Mr-SecPlain $v)) { $j.a["$i"] = '${' + (Mr-Secret $w "${sv}_$(Mr-VName $prev)") + '}' }
        elseif (Mr-SecToken $v) { $j.a["$i"] = '${' + (Mr-Secret $w "${sv}_SECRET") + '}' }
        $prev = Mr-A $j $i
    }
    for ($i = 0; $i -lt $j.ek.Count; $i++) { if ($ns.ContainsKey("env.$($j.ek[$i])")) { $j.ev[$i] = $B["env.$($j.ek[$i])"] } }
    for ($i = 0; $i -lt $j.hk.Count; $i++) { if ($ns.ContainsKey("headers.$($j.hk[$i])")) { $j.hv[$i] = $B["headers.$($j.hk[$i])"] } }
    for ($i = 1; $i -le $j.an; $i++) { if ($ns.ContainsKey("args[$i]")) { $j.a["$i"] = $B["args[$i]"] } }
    if ($ns.ContainsKey('url')) { $j.f['url'] = $B['url'] }
}

# the package (npx, uvx)
function Mr-Need([string]$t) { if (-not $script:Mr.rq.ContainsKey($t)) { $script:Mr.rq[$t] = 1; Mr-Emit "R`t$t" } }
function Mr-Pkg($j, [string]$pin) {
    $c = (Mr-Lc ((Mr-F $j 'command') -replace '^.*[/\\]', '')) -replace '\.(exe|cmd|bat)$', ''
    if (@('npx', 'node', 'npm') -ccontains $c) { Mr-Need 'node' }
    elseif ($c -ceq 'uvx' -or $c -ceq 'uv') { Mr-Need 'uv' }
    elseif ($c -cmatch '^python(3(\.[0-9]+)?)?$' -or $c -ceq 'py') { Mr-Need 'python' }
    elseif ($c -ceq 'docker') { Mr-Need 'docker' }
    $bad = ''; $nm = ''; $ver = ''; $bin = ''; $pre = ''; $argno = 0; $fi = 0; $ex = ''; $fno = 0; $fpre = ''; $raw = ''; $rng = $false
    if ($c -ceq 'npx') {
        $kind = 'npm'; $spec = ''
        for ($i = 1; $i -le $j.an; $i++) {
            $a = Mr-A $j $i
            if (@('-y', '--yes', '-q', '--quiet') -ccontains $a) { continue }
            if ($a -ceq '-p' -or $a -ceq '--package') { $i++; $spec = Mr-A $j $i; $argno = $i; continue }
            if ($a.StartsWith('--package=')) { $spec = $a.Substring(10); $argno = $i; $pre = '--package='; continue }
            if ($a.StartsWith('-')) { $bad = "npx 的 $a kit 不認得"; break }
            if ($spec -eq '') { $spec = $a; $argno = $i } else { $bin = $a }
            $fi = $i + 1; break
        }
        if ($bad -eq '' -and $spec -eq '') { return }
        if ($spec -ne '') {
            $at = $spec.LastIndexOf('@')
            if ($at -gt 0) { $nm = $spec.Substring(0, $at); $ver = $spec.Substring($at + 1) } else { $nm = $spec }
            if ($bad -eq '' -and $nm -cnotmatch '^(@[a-z0-9][a-z0-9._~-]*/)?[a-z0-9][a-z0-9._~-]*$') { $bad = "套件 $nm 不是 npm registry 上的名字" }
        }
        # a range or tag (^1, ~1.2, next): kit pins the newest version that matches it (a G line says what to look up)
        if ($ver -cnotmatch '^[0-9]+\.[0-9]+\.[0-9]+([-+][0-9A-Za-z.+-]+)?$') {
            $raw = $ver; $ver = ''
            if ($raw -cmatch '^[0-9A-Za-z.^~<>=*+ |-]+$' -and $bad -eq '') { $rng = $true; Mr-Emit "G`t$raw" }
        }
    } elseif ($c -ceq 'uvx' -or ($c -ceq 'uv' -and (Mr-A $j 1) -ceq 'tool' -and (Mr-A $j 2) -ceq 'run')) {
        $kind = 'pip'; $spec = ''
        for ($i = $(if ($c -ceq 'uv') { 3 } else { 1 }); $i -le $j.an; $i++) {
            $a = Mr-A $j $i
            if ($a -ceq '-q' -or $a -ceq '--quiet') { continue }
            if ($a -ceq '--from') { $i++; $spec = Mr-A $j $i; $fno = $i; $fpre = ''; continue }
            if ($a.StartsWith('--from=')) { $spec = $a.Substring(7); $fno = $i; $fpre = '--from='; continue }
            if ($a -ceq '--python' -or $a -ceq '-p') { $i++; continue }
            if ($a.StartsWith('--python=')) { continue }
            if ($a.StartsWith('-')) { $bad = "uvx 的 $a kit 不幫它裝（照樣在啟動時下載）"; break }
            $bin = $a; $argno = $i; $fi = $i + 1; break
        }
        if ($bad -eq '' -and $bin -eq '') { return }
        if ($fno) { $argno = $fno; $pre = $fpre; $bin = $bin -replace '@.*$', '' } else { $spec = $bin; $bin = '' }
        if ($spec -ne '') {
            $x = $spec.IndexOf('==')
            if ($x -ge 0) { $nm = $spec.Substring(0, $x); $ver = $spec.Substring($x + 2) }
            elseif (($x = $spec.IndexOf('@')) -ge 0) { $nm = $spec.Substring(0, $x); $ver = $spec.Substring($x + 1) }
            else { $nm = $spec }
            $m = [regex]::Match($nm, '\[[A-Za-z0-9._,-]*\]$'); if ($m.Success) { $ex = $m.Value; $nm = $nm.Substring(0, $m.Index) }
            if ($bad -eq '' -and $nm -cnotmatch '^[A-Za-z0-9]([A-Za-z0-9._-]*[A-Za-z0-9])?$') { $bad = "套件 $nm 不是 PyPI 上的名字" }
            if ($ver -cnotmatch '^[0-9][0-9A-Za-z.!+]*$') { $ver = '' }
            if ($bin -eq '') { $bin = $nm }
        }
    } else { return }
    if ($pin -ne '' -and $bad -eq '' -and $ver -eq '' -and $argno) {
        $ver = $pin
        $j.a["$argno"] = $pre + $nm + $(if ($kind -eq 'pip') { $ex } else { '' }) + $(if ($kind -eq 'pip' -and $fno) { '==' } else { '@' }) + $ver
        if ($rng) { Mr-Wn $j "套件 $nm 原本寫 @${raw}：固定在 $pin 版（符合 $raw 的最新版本）" }
        elseif ($raw -ne '') { Mr-Wn $j "套件 $nm 原本寫 @${raw}（kit 看不懂這種寫法）：改成固定在 $pin 版（現在最新的版本）" }
    }
    $pk = $nm + $(if ($kind -eq 'pip') { $ex } else { '' })
    Mr-Emit "P`t$kind`t$pk`t$ver`t$argno`t$bin`t$fi`t$bad"
}

# the yaml
function Mr-Yq([string]$v) {
    if ($v -cmatch '^[A-Za-z0-9_$./=+-][A-Za-z0-9_$./=+:{}@%~,-]*$' -and $v -cne '-' -and -not $v.EndsWith(':') -and (Mr-Lc $v) -cnotmatch '^(true|false|yes|no|on|off|null|none|y|n)$' -and $v -cnotmatch '^[-+.]?[0-9]') { return $v }
    if ($v -cnotmatch '["\\]') { return '"' + $v + '"' }
    if (-not $v.Contains("'")) { return "'" + $v + "'" }
    Mr-Fail 'bad_config' '有個值同時有 '' 和 " 或 \，kit 的 yaml 寫不下'; ''
}
function Mr-VList([string]$s) {
    $l = New-Object System.Collections.Generic.List[string]
    foreach ($x in [regex]::Matches($s, '\$\{[A-Za-z_][A-Za-z0-9_]*(:-[^}]*)?\}')) {
        $r = $x.Value.Substring(2, $x.Length - 3)
        if ($r.Contains(':-')) { continue }
        if (-not $script:Mr.vseen.ContainsKey($r)) { $script:Mr.vseen[$r] = 1; Mr-Emit "V`t$r"; $l.Add($r) }
    }
    $l -join '、'
}
function Mr-Finish($j, [string]$mode, [string]$N, [string]$pin) {
    if ($j.cn -gt 0) {
        $A = Mr-New
        for ($i = 2; $i -le $j.cn; $i++) { $v = $j.ca["$i"]; $A["$($i - 1)"] = $(if ($null -eq $v) { '' } else { $v }) }
        for ($i = 1; $i -le $j.an; $i++) { $A["$($i + $j.cn - 1)"] = Mr-A $j $i }
        $j.a = $A; $j.an += $j.cn - 1; $v = $j.ca['1']; $j.f['command'] = $(if ($null -eq $v) { '' } else { $v })
    }
    $t = Mr-F $j 'type'
    if ($t -eq '') { $t = if ((Mr-F $j 'url') -ne '' -and (Mr-F $j 'command') -eq '') { 'http' } else { 'stdio' } }
    if ($mode -eq 'yaml') {
        Mr-Emit "T`t$t"
        foreach ($v in $j.ev) { Mr-UsedVars $v }; foreach ($v in $j.hv) { Mr-UsedVars $v }
        for ($i = 1; $i -le $j.an; $i++) { Mr-UsedVars (Mr-A $j $i) }
        Mr-UsedVars (Mr-F $j 'url')
        Mr-Strip $j; if ($t -eq 'stdio') { Mr-Pkg $j $pin }
        $vars = ''; foreach ($v in $j.ev) { $vars += " $v" }; foreach ($v in $j.hv) { $vars += " $v" }
        for ($i = 1; $i -le $j.an; $i++) { $vars += ' ' + (Mr-A $j $i) }
        [void](Mr-VList ($vars + ' ' + (Mr-F $j 'url') + ' ' + (Mr-F $j 'command')))
        return
    }
    if ($t -eq 'stdio') {
        if ((Mr-F $j 'command') -eq '') { Mr-Fail 'bad_config' '少了要跑的程式（command）'; return }
        if ((Mr-F $j 'url') -ne '') { Mr-Wn $j '有 command 也有 url：kit 只帶 command' }
        if ($j.hk.Count -gt 0) { Mr-Wn $j '要跑程式的 MCP 不用 headers，略過'; $j.hk.Clear(); $j.hv.Clear() }
    } else {
        if ((Mr-F $j 'url') -eq '') { Mr-Fail 'bad_config' '少了網址（url）'; return }
        if ((Mr-F $j 'command') -ne '') { Mr-Wn $j '有 url 也有 command：kit 只帶 url' }
        if ($j.ek.Count -gt 0) { Mr-Wn $j '網址的 MCP 不用 env，略過'; $j.ek.Clear(); $j.ev.Clear() }
        $j.an = 0; $j.f['command'] = ''
    }
    foreach ($v in $j.ev) { [void](Mr-Ctl $v); Mr-UsedVars $v }
    foreach ($v in $j.hv) { [void](Mr-Ctl $v); Mr-UsedVars $v }
    for ($i = 1; $i -le $j.an; $i++) { [void](Mr-Ctl (Mr-A $j $i)); Mr-UsedVars (Mr-A $j $i) }
    foreach ($k in 'url', 'command', 'description') { [void](Mr-Ctl (Mr-F $j $k)) }; Mr-UsedVars (Mr-F $j 'url')
    if ($script:Mr.errc) { return }
    Mr-Emit "N`t$N"; Mr-Emit "T`t$t"
    if ($t -eq 'stdio') { Mr-Pkg $j $pin }
    Mr-Strip $j
    $y = New-Object System.Text.StringBuilder
    if ((Mr-F $j 'description') -ne '') { [void]$y.Append('description: ' + (Mr-Yq (Mr-F $j 'description')) + "`n") }
    if ($t -ne 'stdio') {
        [void]$y.Append("type: $t`nurl: " + (Mr-Yq (Mr-F $j 'url')) + "`n")
        if ($j.hk.Count -gt 0) { [void]$y.Append("headers:`n"); for ($i = 0; $i -lt $j.hk.Count; $i++) { [void]$y.Append('  ' + $j.hk[$i] + ': ' + (Mr-Yq $j.hv[$i]) + "`n") } }
    } else {
        [void]$y.Append('command: ' + (Mr-Yq (Mr-F $j 'command')) + "`n")
        if ($j.an -eq 0) { [void]$y.Append("args: []`n") }
        else { [void]$y.Append("args:`n"); for ($i = 1; $i -le $j.an; $i++) { [void]$y.Append('  - ' + (Mr-Yq (Mr-A $j $i)) + "`n") } }
        if ($j.ek.Count -gt 0) { [void]$y.Append("env:`n"); for ($i = 0; $i -lt $j.ek.Count; $i++) { [void]$y.Append('  ' + $j.ek[$i] + ': ' + (Mr-Yq $j.ev[$i]) + "`n") } }
    }
    $nv = Mr-VList $y.ToString()
    $s = '# 用 kit new mcp --config 從貼上的設定建立。${名字} 是環境變數：值不放在這裡，每台電腦自己設定。' + "`n"
    if ($nv -ne '') { $s += "# 要先設定的環境變數：$nv`n" }
    foreach ($l in ($s + $y.ToString()).TrimEnd("`n").Split("`n")) { Mr-Emit "Y`t$l" }
    foreach ($w in $j.wl) { Mr-Emit "W`t$w" }
}
function Mcp-Read([string]$mode, $lines, [string]$name = '', [string]$pin = '') {
    $script:Mr = @{ si = (Mr-New); list = (New-Object System.Collections.Generic.List[object]); errc = ''; errm = ''; out = (New-Object System.Text.StringBuilder); used = (Mr-New); vseen = (Mr-New); rq = (Mr-New); notsec = (Mr-New); sv = ''; s = ''; p = 0; vt = ''; vs = '' }
    $lines = @(foreach ($l in @($lines)) { ([string]$l) -replace "`r$", '' })
    switch ($mode) { 'json' { Mr-LoadJson $lines } 'cmd' { Mr-LoadCmd $lines } 'toml' { Mr-LoadToml $lines } 'yaml' { Mr-LoadYaml $lines $name } }
    $m = $script:Mr; $ns = $m.list.Count
    $lst = @(foreach ($j in $m.list) { "L`t$($j.name)" })
    if ($m.errc) { return @("E`t$($m.errc)`t$($m.errm)") }
    if ($ns -eq 0) { Mr-Fail 'bad_config' '貼上的內容裡找不到 MCP server 的設定' }
    $pick = $null
    if ($ns -gt 1) {
        if ($name -eq '') { return @("E`tseveral_servers`t貼上的設定有 $ns 個 MCP server，請在 kit new mcp 後面寫要哪一個的名字") + $lst }
        foreach ($j in $m.list) { if ($j.name -ceq $name -or (Mr-Norm $j.name) -ceq $name) { $pick = $j } }
        if (-not $pick) { return @("E`tnot_found`t貼上的設定裡沒有 $name") + $lst }
    } elseif ($ns -eq 1) { $pick = $m.list[0] }
    $N = $name; if ($N -eq '' -and $pick) { $N = Mr-Norm $pick.name }
    if ($N -eq '') { Mr-Fail 'no_name' '這個設定沒有名字：請寫成 kit new mcp <名字> --config …' }
    if ($N -cnotmatch '^[a-z0-9][a-z0-9-]*$') { Mr-Fail 'bad_name' "名字只能用小寫英文、數字和 -：$N" }
    if ($m.errc) { return @("E`t$($m.errc)`t$($m.errm)") }
    $m.sv = [regex]::Replace($N.ToUpperInvariant(), '[^A-Z0-9]+', '_'); if ($m.sv -cmatch '^[0-9]') { $m.sv = 'MCP_' + $m.sv }   # (a variable never starts with a digit)
    Mr-Finish $pick $mode $N $pin
    if ($m.errc) { return @("E`t$($m.errc)`t$($m.errm)") }
    $o = $m.out.ToString(); if ($o -eq '') { return @() }
    $o.TrimEnd("`n").Split("`n")
}
# ---------- MCP yaml -> what the tools read (the same as unix/kit: read its notes) ----------
function Mcp-Env($lines) { foreach ($l in $lines) { if ($l.StartsWith('env.')) { $t = $l.IndexOf("`t"); , @($l.Substring(4, $t - 4), $l.Substring($t + 1)) } } }   # pairs; callers wrap in @()
function Mcp-Map($lines, [string]$key) { $p = "$key."; foreach ($l in $lines) { if ($l.StartsWith($p)) { $t = $l.IndexOf("`t"); , @($l.Substring($p.Length, $t - $p.Length), $l.Substring($t + 1)) } } }
function Mcp-MapJson($lines, [string]$key) { # ,"KEY":{..} when the yaml has that map
    $m = @(Mcp-Map $lines $key); if ($m.Count -eq 0) { return '' }
    ",`"$key`":{" + ((@($m) | ForEach-Object { (Json-Str $_[0]) + ':' + (Json-Str $_[1]) }) -join ',') + '}'
}
function Mcp-Argv($y) { # command + args of an MCP yaml; on Windows a .cmd / .bat (npx, npm, pnpm, yarn ...) runs through cmd /c
    $cmd = @(YGet-From $y 'command'); if ($cmd.Count -eq 0 -or -not $cmd[0]) { return $null }
    Mcp-Shim (Mcp-Home (@([string]$cmd[0]) + @(YGet-From $y 'args')))
}
function Mcp-Home($a) { # ${HOME} in them made this machine's home (on Windows ${USERPROFILE} too): omp and Codex do not expand it; other ${VAR} stay
    , @(foreach ($x in @($a)) { $s = ([string]$x).Replace('${HOME}', $UserHome); if ($script:OnWindows) { $s = $s.Replace('${USERPROFILE}', $UserHome) }; $s })
}
function Mcp-Shim($argv) {
    $c = [string]$argv[0]; $a = @(if ($argv.Count -gt 1) { $argv[1..($argv.Count - 1)] })
    if ($script:OnWindows -and $c -notmatch '^(cmd|cmd\.exe)$' -and -not [IO.Path]::GetExtension($c)) {
        $shim = @('npx', 'npm', 'pnpm', 'pnpx', 'yarn', 'bunx') -contains $c.ToLowerInvariant()
        if (-not $shim) { $g = Get-Command $c -CommandType Application -ErrorAction SilentlyContinue | Select-Object -First 1; if ($g -and $g.Path -match '\.(cmd|bat)$') { $shim = $true } }
        if ($shim) { return , (@('cmd', '/c', $c) + $a) }
    }
    , (@($c) + $a)
}
function Mcp-Name([string]$f) { [IO.Path]::GetFileNameWithoutExtension($f) }
function Mcp-Info([string]$f) { $y = @(); try { $y = @(Yaml-Lines $f) } catch { }; @(Mcp-Read 'yaml' $y (Mcp-Name $f)) }   # Mcp-Read's T X V R P lines
function Mcp-Lines($out, [string]$t) { @(foreach ($l in @($out)) { if ($l.StartsWith("$t`t")) { $l.Substring($t.Length + 1) } }) }
function Mcp-Type([string]$f) { $t = @(YGet $f 'type'); if ($t.Count -gt 0 -and $t[0]) { [string]$t[0] } else { 'stdio' } }
function Mcp-Store([string]$n) { Join-Path (Join-Path $KitConf 'mcp-deps') $n }
function Mcp-Pkg($info) { $p = @(Mcp-Lines $info 'P'); if ($p.Count -eq 0) { return $null }; , ($p[0].Split("`t")) }   # kind package version argno bin first bad
function Mcp-PkgJson([string]$n, [string]$pkg, [string]$ver) { "{`"name`": `"kit-mcp-$n`", `"private`": true, `"dependencies`": {$(Json-Str $pkg): $(Json-Str $ver)}}`n" }
function Venv-Bin([string]$venv, [string]$b) { if ($OnWindows) { Join-Path (Join-Path $venv 'Scripts') "$b.exe" } else { Join-Path (Join-Path $venv 'bin') $b } }
function Mcp-NpmBin([string]$d, [string]$want) { # the file its package.json "bin" names (WANT, or its own name, or the only one)
    $lv = Json-LeavesOf (Join-Path $d 'package.json'); if ($null -eq $lv) { return $null }
    $s = ''; $ks = @(); $vs = @(); $own = Split-Path -Leaf $d
    foreach ($x in $lv) { if ($x[0] -ceq 'bin' -and $x.Count -eq 2) { $s = $x[1] } elseif ($x[0] -ceq 'bin' -and $x.Count -eq 3) { $ks += $x[1]; $vs += $x[2] } }
    if ($s -eq '') {
        for ($i = 0; $i -lt $ks.Count; $i++) { if ($ks[$i] -ceq $want -or ($want -eq '' -and $ks[$i] -ceq $own)) { $s = $vs[$i] } }
        if ($s -eq '' -and $ks.Count -eq 1 -and $want -eq '') { $s = $vs[0] }
    }
    if ($s -cnotmatch '^"[^"\\]+"$') { return $null }
    $s = $s.Substring(1, $s.Length - 2) -replace '^\./', ''
    if ($s -cmatch '(^|/)\.\.(/|$)' -or $s.StartsWith('/')) { return $null }
    $p = Join-Path $d $s; if (Test-Path -LiteralPath $p -PathType Leaf) { $p } else { $null }
}
function Mcp-Installed([string]$n, $pk) { # the program to run, when kit installed exactly this package ($null: it did not)
    if (-not $pk -or -not $pk[2]) { return $null }
    $s = Mcp-Store $n; $src = Join-Path $s '.kit-src'
    if ($pk[0] -eq 'npm') {
        if (-not (Test-Path -LiteralPath (Join-Path $s 'node_modules') -PathType Container)) { return $null }
        $f = Join-Path $src 'package.json'; if (-not (Test-Path -LiteralPath $f -PathType Leaf) -or (Read-Text $f) -cne (Mcp-PkgJson $n $pk[1] $pk[2])) { return $null }
        return (Mcp-NpmBin (Join-Path (Join-Path $s 'node_modules') $pk[1]) $pk[4])
    }
    if ($pk[0] -eq 'pip') {
        if (-not (Test-Path -LiteralPath (Venv-Python (Join-Path $s 'venv')) -PathType Leaf)) { return $null }
        $f = Join-Path $src 'requirements.txt'; if (-not (Test-Path -LiteralPath $f -PathType Leaf) -or (Read-Text $f) -cne "$($pk[1])==$($pk[2])`n") { return $null }
        $b = Venv-Bin (Join-Path $s 'venv') $pk[4]; if (Test-Path -LiteralPath $b -PathType Leaf) { return $b }
    }
    $null
}
function Mcp-Run([string]$f, $y) { # command + args (the package kit installed, when it did); $null without a command
    $pk = Mcp-Pkg (Mcp-Info $f)
    $x = Mcp-Installed (Mcp-Name $f) $pk
    if ($x) {
        $a = Mcp-Home @(YGet-From $y 'args'); $first = [int]$pk[5]
        $rest = @(for ($i = $first; $i -le $a.Count; $i++) { $a[$i - 1] })
        if ($pk[0] -eq 'npm') { return , (@('node', $x) + $rest) }
        return , (@($x) + $rest)
    }
    Mcp-Argv $y
}
function Mcp-Json([string]$f) { # {"command":..,"args":[..],"env":{..}} or {"type":"http","url":..,"headers":{..}} (Claude Code, omp)
    $y = Yaml-Lines $f; $t = Mcp-Type $f
    if ($t -eq 'http' -or $t -eq 'sse') {
        $u = @(YGet-From $y 'url'); if ($u.Count -eq 0 -or -not $u[0]) { Warn "$f has no url"; return $null }
        return "{`"type`":`"$t`",`"url`":$(Json-Str $u[0])$(Mcp-MapJson $y 'headers')}"
    }
    if ($t -ne 'stdio') { Warn "${f}：type 只能是 stdio、http 或 sse"; return $null }
    $argv = Mcp-Run $f $y
    if (-not $argv) { Warn "$f has no command"; return $null }
    $rest = @(if ($argv.Count -gt 1) { $argv[1..($argv.Count - 1)] })
    '{"command":' + (Json-Str $argv[0]) + ',"args":[' + ((@($rest) | ForEach-Object { Json-Str $_ }) -join ',') + ']' + (Mcp-MapJson $y 'env') + '}'
}
function Mcp-VarsWarn($names) { # tell once about each ${VAR} the wanted MCP need that this machine has not set
    foreach ($n in @($names | Where-Object { $_ })) {
        $p = Find-Item 'mcp' $n; if (-not $p) { continue }
        foreach ($v in @(Mcp-Lines (Mcp-Info $p) 'V')) {
            if ([Environment]::GetEnvironmentVariable($v)) { if ($null -ne (State-Get 'told' "var:$v")) { State-Del 'told' "var:$v" } }
            elseif ($null -eq (State-Get 'told' "var:$v")) { Warn "MCP $n 要用環境變數 ${v}，這台電腦還沒設定：設定好再重開 agent（只提醒這一次）"; State-Set 'told' "var:$v" 1 }
        }
    }
}
function Toml-Key([string]$k) { if ($k -match '^[A-Za-z0-9_-]+$') { $k } else { Json-Str $k } }
function Toml-User([string]$cfg) { # FILE without kit's blocks (what the user wrote), as lines
    if (-not (Test-Path -LiteralPath $cfg)) { return @() }
    $in = $false
    @(foreach ($l in (Read-Text $cfg) -split "`n") { $l = $l.TrimEnd("`r"); if ($l -eq $TomlBegin -or $l -eq $TopBegin) { $in = $true }; if (-not $in) { $l }; if ($l -eq $TomlEnd -or $l -eq $TopEnd) { $in = $false } })
}
function Codex-Told([string]$k, [string]$msg) { if ($null -eq (State-Get 'told' "codex-mcp:$k")) { Warn "$msg（只提醒這一次）"; State-Set 'told' "codex-mcp:$k" 1 } }
function Codex-Mcp-Fields([string]$f, [string]$n, [scriptblock]$q, [scriptblock]$kq, [string]$eq, [string]$cm) { # Codex's fields: @(key, value) (env.K: its env); $null: Codex cannot use it
    # (the same as codex_mcp_fields in unix/kit; Q quotes a string, KQ a key; EQ and CM: " = " and ", " in config.toml)
    $y = Yaml-Lines $f; $t = Mcp-Type $f
    $out = New-Object System.Collections.Generic.List[object]
    $ob = if ($eq -eq ' = ') { '{ ' } else { '{' }; $cb = if ($eq -eq ' = ') { ' }' } else { '}' }
    if ($t -eq 'sse') { Codex-Told "${n}:sse" "Codex 不能用 SSE 的 MCP：$n 不放進 Codex（Claude Code 和 omp 照樣有）"; return $null }
    if ($t -eq 'http') {
        $u = @(YGet-From $y 'url'); if ($u.Count -eq 0 -or -not $u[0]) { Warn "$f has no url"; return $null }
        if ($u[0].Contains('${')) { Codex-Told "${n}:url" "Codex 的網址不能用 `${…}：$n 不放進 Codex"; return $null }
        $out.Add(@('url', (& $q $u[0])))
        $bear = ''; $lit = @(); $envh = @()
        foreach ($h in @(Mcp-Map $y 'headers')) {
            $k = $h[0]; $v = $h[1]
            if ($k.ToLowerInvariant() -eq 'authorization' -and $v -cmatch '^Bearer \$\{([A-Za-z_][A-Za-z0-9_]*)\}$') { $bear = $Matches[1] }
            elseif ($v -cmatch '^\$\{([A-Za-z_][A-Za-z0-9_]*)\}$') { $envh += (& $kq $k) + $eq + (& $q $Matches[1]) }
            elseif ($v.Contains('${')) { Codex-Told "${n}:header:$k" "Codex 的 header 只能整個是 `${變數}：$n 的 $k 不放進 Codex" }
            else { $lit += (& $kq $k) + $eq + (& $q $v) }
        }
        if ($bear) { $out.Add(@('bearer_token_env_var', (& $q $bear))) }
        if ($lit.Count -gt 0) { $out.Add(@('http_headers', ($ob + ($lit -join $cm) + $cb))) }
        if ($envh.Count -gt 0) { $out.Add(@('env_http_headers', ($ob + ($envh -join $cm) + $cb))) }
        return , $out
    }
    if ($t -ne 'stdio') { Warn "${f}：type 只能是 stdio、http 或 sse"; return $null }
    $argv = Mcp-Run $f $y; if (-not $argv) { Warn "$f has no command"; return $null }
    $out.Add(@('command', (& $q $argv[0])))
    $rest = @(if ($argv.Count -gt 1) { $argv[1..($argv.Count - 1)] })
    if ($rest.Count -gt 0) { $out.Add(@('args', ('[' + ((@($rest) | ForEach-Object { & $q $_ }) -join $cm) + ']'))) }
    if (@($rest | Where-Object { "$_".Contains('${') }).Count -gt 0) { Codex-Told "${n}:args" "Codex 不會展開參數裡的 `${…}：$n 的參數照字面放進 Codex" }
    $vars = @(); $envs = @()
    foreach ($e in @(Mcp-Map $y 'env')) {
        if ($e[1] -ceq ('${' + $e[0] + '}')) { $vars += (& $q $e[0]); continue }
        if ($e[1].Contains('${')) { Codex-Told "${n}:env:$($e[0])" "Codex 不會展開 env 裡的 `${…}：$n 的 $($e[0]) 照字面放進 Codex" }
        $envs += , @("env.$($e[0])", (& $q $e[1]))
    }
    if ($vars.Count -gt 0) { $out.Add(@('env_vars', ('[' + ($vars -join $cm) + ']'))) }
    foreach ($e in $envs) { $out.Add($e) }
    , $out
}
function Codex-Mcp-Toml($names, [string]$cfg = '') { # [mcp_servers.x] tables for Codex (CFG: whose config.toml to check for the user's own)
    if (-not $cfg) { $cfg = Join-Path $CodexDir 'config.toml' }
    $user = @(Toml-User $cfg)
    $deny = Uniq @(Required-Deny)
    $sb = New-Object System.Text.StringBuilder
    foreach ($n in @($names | Where-Object { $_ })) {
        $p = Item-File 'mcp' $n; if (-not $p) { Warn "mcp $n not found in any source"; continue }
        $pat = '^\s*\[mcp_servers\."?' + [regex]::Escape($n) + '"?[\]. ]'
        if (@($user | Where-Object { $_ -match $pat }).Count -gt 0) { Warn "Codex 的 config.toml 已經有自己的 mcp_servers.${n}，kit 不動它"; continue }
        $fl = Codex-Mcp-Fields $p $n ${function:Json-Str} ${function:Toml-Key} ' = ' ', '
        if ($null -eq $fl) { continue }
        [void]$sb.Append("[mcp_servers.$(Toml-Key $n)]`n")
        $envs = @()
        foreach ($x in $fl) { if ($x[0].StartsWith('env.')) { $envs += , $x } else { [void]$sb.Append("$($x[0]) = $($x[1])`n") } }
        # kit's MCP: its tools run without asking each call (jay 11/16; Claude's auto mode and omp's yolo do the same),
        # except the team's denies below (disabled_tools)
        [void]$sb.Append("default_tools_approval_mode = `"approve`"`n")
        # team deny rules for this server's tools (mcp__<server>__<tool>) become disabled_tools
        $tools = @(foreach ($d in $deny) { if ($d.StartsWith("mcp__${n}__")) { Json-Str $d.Substring("mcp__${n}__".Length) } })
        if ($tools.Count -gt 0) { [void]$sb.Append('disabled_tools = [' + ($tools -join ', ') + "]`n") }
        if ($envs.Count -gt 0) {
            [void]$sb.Append("`n[mcp_servers.$(Toml-Key $n).env]`n")
            foreach ($e in $envs) { [void]$sb.Append("$(Toml-Key $e[0].Substring(4)) = $($e[1])`n") }
        }
        [void]$sb.Append("`n")
    }
    $sb.ToString()
}
function Mcp-ListJson([string]$f, [string]$n) { # ', "type": .., "vars": [..], "needs": [..], "packages": [..]' (the same as unix/kit)
    Tool-Cache
    $info = Mcp-Info $f; $t = @(Mcp-Lines $info 'T'); $t = if ($t.Count -gt 0 -and $t[0]) { $t[0] } else { 'stdio' }
    $vars = @(foreach ($v in @(Mcp-Lines $info 'V')) { "{`"name`": $(Json-S $v), `"set`": $(if ([Environment]::GetEnvironmentVariable($v)) { 'true' } else { 'false' })}" })
    $needs = New-Object System.Collections.Generic.List[object]; $seen = @{}
    foreach ($r in @(Mcp-Lines $info 'R')) { if (-not $seen.ContainsKey($r)) { $seen[$r] = 1; $needs.Add(@($r, '')) } }
    foreach ($r in @(YGet $f 'requires')) {
        $x = "$r".Split(@('>='), 2, [StringSplitOptions]::None); $nm = $x[0] -replace '[ \t]', ''; $mn = if ($x.Count -gt 1) { $x[1] -replace '[ \t]', '' } else { '' }
        if ($nm -cmatch '^[a-z0-9][a-z0-9-]*$' -and -not $seen.ContainsKey($nm)) { $seen[$nm] = 1; $needs.Add(@($nm, $mn)) }
    }
    $nj = @(foreach ($x in $needs) {
        $nm = $x[0]; $m = $x[1]; $c = $script:ToolCache[$nm]
        $h = if ($c) { $c.have } else { '' }; $tt = if ($c) { $c.title } else { $nm }
        $ok = [bool]$h -and (-not $m -or (Ver-Ge $h $m))
        $i = if ($ok -or -not $c) { '' } elseif ($h) { $c.upgrade } else { $c.install }
        "{`"tool`": $(Json-S $nm), `"title`": $(Json-S $tt), `"min`": $(Json-S $m), `"have`": $(Json-S $h), `"ok`": $(if ($ok) { 'true' } else { 'false' }), `"install`": $(Json-S $i)}"
    })
    $pj = ''
    $pk = Mcp-Pkg $info
    if ($pk) {
        $s = Mcp-Store $n
        $ok = if (Mcp-Installed $n $pk) { 'true' } else { 'false' }
        $had = if ((Test-Path -LiteralPath (Join-Path $s 'node_modules') -PathType Container) -or (Test-Path -LiteralPath (Join-Path $s 'venv') -PathType Container)) { 'true' } else { 'false' }
        $bad = $pk[6]; if (-not $bad -and -not $pk[2]) { $bad = "沒有固定版本：kit 只裝固定的版本（寫成 $($pk[1])@版本）" }
        if ($pk[0] -eq 'npm') { $c = if (Npm-Path) { 'npm install --ignore-scripts --omit=dev --no-audit --no-fund' } else { '' } }
        else {
            $vp = if ($OnWindows) { 'venv\Scripts\python.exe' } else { 'venv/bin/python' }; $pn = if ($OnWindows) { 'python' } else { 'python3' }
            $c = if (Py-Path) { "$pn -m venv venv; $vp $($PipArgs -join ' ')" } else { '' }
        }
        $pj = "{`"kind`": $(Json-S $pk[0]), `"package`": $(Json-S $pk[1]), `"version`": $(Json-S $pk[2]), `"ok`": $ok, `"had`": $had, `"install`": $(Json-S $c), `"bad`": $(Json-S $bad)}"
    }
    ", `"type`": $(Json-S $t), `"vars`": [$($vars -join ', ')], `"needs`": [$($nj -join ', ')], `"packages`": [$pj]"
}
function Mcp-Install([string]$n) { # kit install-deps mcp <name> : its npm or Python package, the pinned version, in kit's mcp-deps\<name>
    $p = Find-Item 'mcp' $n; if (-not $p) { Die "找不到 mcp ${n}（打 kit list 看有哪些）" }
    $pk = Mcp-Pkg (Mcp-Info $p)
    if (-not $pk) { Say "kit：mcp $n 不用另外裝套件"; return }
    if ($pk[6]) { Die "kit 不幫 mcp $n 裝套件：$($pk[6])（它照樣在啟動時下載）" }
    if (-not $pk[2]) { Die "mcp $n 的套件 $($pk[1]) 沒有固定版本：kit 只裝固定的版本（在 mcp/$n.yaml 寫成 $($pk[1])@版本）" }
    $s = Mcp-Store $n
    if (Mcp-Installed $n $pk) { Say "kit：mcp $n 的套件已經裝好了（$($pk[1]) $($pk[2])）" }
    else {
        $stage = New-TempDir 'kit-mcp.'
        try {
            if ($pk[0] -eq 'npm') { Write-Text (Join-Path $stage 'package.json') (Mcp-PkgJson $n $pk[1] $pk[2]); Install-Npm $stage $s }
            else { Write-Text (Join-Path $stage 'requirements.txt') "$($pk[1])==$($pk[2])`n"; Install-Pip $stage $s }
        } finally { Remove-Item -LiteralPath $stage -Recurse -Force -ErrorAction SilentlyContinue }
        if ($env:KIT_DRY_RUN) { return }
        if (-not (Mcp-Installed $n $pk)) { Die "裝好了，但找不到 $($pk[1]) 要跑的程式（$(if ($pk[4]) { $pk[4] } else { 'package.json 的 bin' })）：照樣在啟動時下載" }
        Say "kit：mcp $n 的套件裝好了（$($pk[1]) $($pk[2])）"
    }
    if (-not (Test-Path -LiteralPath $Machine)) { return }
    Apply-Dirs; Apply-All
}
function Ver-Top($lines) { # version lines (1.2.3, or pkg@1.2.3 '1.2.3') -> the highest (a release before its pre-releases)
    $top = ''; $best = ''
    foreach ($l in @($lines)) {
        $v = (@(([string]$l).Trim() -split '\s+')[-1]).Replace("'", '')
        if ($v -cnotmatch '^[0-9]+\.[0-9]+\.[0-9]+') { continue }
        $k = $v; $p = ''; $m = [regex]::Match($k, '[-+]'); if ($m.Success) { $p = $k.Substring($m.Index); $k = $k.Substring(0, $m.Index) }
        $n = $k.Split('.'); $key = '{0:D9}.{1:D9}.{2:D9}.{3}' -f [long]$n[0], [long]$n[1], [long]$n[2], $(if ($p.StartsWith('-')) { '0' + $p } else { '1' })
        if ($top -eq '' -or [string]::CompareOrdinal($key, $top) -gt 0) { $top = $key; $best = $v }
    }
    $best
}
function Mcp-Latest([string]$kind, [string]$pkg, [string]$tmp) { # its newest version (that matches a range: PACKAGE@RANGE; npm view; PyPI's JSON API), '' when kit cannot tell
    $v = ''
    if ($kind -eq 'npm') {
        $npm = Npm-Path; if (-not $npm) { return '' }
        # (a range that matches several prints "pkg@1.2.3 '1.2.3'" lines: the highest one; the range has no " or %: quoted it is safe for cmd)
        if ($OnWindows) { $o = Tool-Version $env:ComSpec ('/d /s /c ""' + $npm + '" view "' + $pkg + '" version"') 30000 $tmp 1048576 } else { $o = Tool-Version $npm "view `"$pkg`" version" 30000 $tmp 1048576 }
        $v = Ver-Top ("$o" -split "`n")
    } else {
        $u = if ($env:KIT_PYPI_URL) { $env:KIT_PYPI_URL } else { 'https://pypi.org/pypi' }; $u = $u.TrimEnd('/') + '/' + ($pkg -replace '\[.*$', '') + '/json'
        $h = Url-Host $u; $hosts = @(Allowed-Hosts)
        if ($hosts.Count -gt 0 -and $hosts -notcontains $h) { Warn "$h 不在 allowed_hosts：不查最新版本"; return '' }
        try {
            $f = Join-Path $tmp 'pypi.json'
            try { [Net.ServicePointManager]::SecurityProtocol = [Net.ServicePointManager]::SecurityProtocol -bor [Net.SecurityProtocolType]::Tls12 } catch { }
            Invoke-WebRequest -Uri $u -UseBasicParsing -TimeoutSec 20 -OutFile $f -ErrorAction Stop
            $v = "$(Json-Get $f 'info.version')".Trim('"')
        } catch { return '' }
    }
    if ($v -cmatch '^[0-9][0-9A-Za-z.+!-]*$') { $v } else { '' }
}
function Mcp-PasteErr($out) { # Mcp-Read stopped (an E line): stop kit with its code (the servers' names too)
    $o = @($out); if ($o.Count -eq 0 -or -not $o[0].StartsWith("E`t")) { return }
    $x = $o[0].Split("`t", 3); $msg = $x[2]
    $names = @(Mcp-Lines $o 'L')
    if ($names.Count -gt 0) { $script:DieExtra = ', "servers": ' + (Json-Arr $names); $msg = "${msg}：" + ($names -join '、') }
    Die-C $x[1] $msg
}
function Mcp-NewConfig($o) { # kit new mcp [NAME] --config FILE|- [--to SOURCE] [--look] : a pasted setup -> mcp/<name>.yaml, secrets as ${VAR}
    if ($o.Name -and -not (Valid-Name $o.Name)) { Die-C bad_name "名字只能用小寫英文、數字和 -：$($o.Name)" }
    # the paste may hold secrets: it is read here, never written anywhere or printed
    if ($o.Config -eq '-') { $text = Read-Stdin }
    else { if (-not (Test-Path -LiteralPath $o.Config -PathType Leaf)) { Die-C usage "找不到 $($o.Config)" }; $text = Read-Text $o.Config }
    if ($text.Length -gt 0 -and $text[0] -eq [char]0xFEFF) { $text = $text.Substring(1) }
    $lines = @($text -split "`n"); if ($text.EndsWith("`n")) { $lines = @($lines | Select-Object -First ($lines.Count - 1)) }
    $c = ((@($lines | Where-Object { $_ -notmatch '^[ \t\r]*#' }) -join '') -replace '[ \t\r\n]', ''); $c = if ($c.Length -gt 0) { $c.Substring(0, 1) } else { '' }
    if ($c -eq '') { Die-C bad_config '貼上的內容是空的' }
    elseif ($c -eq '{') {
        $form = 'json'
        $lv = New-Object System.Collections.Generic.List[object]
        try { Json-Leaves (Json-Parse $text) @() $lv } catch { Die-C bad_config 'JSON 讀不懂（是不是少了括號、逗號或引號？）' }
        $in = @(foreach ($x in $lv) { $x -join "`t" })
    } elseif ($c -eq '[') { $form = 'toml'; $in = $lines } else { $form = 'cmd'; $in = $lines }
    $out = @(Mcp-Read $form $in $o.Name); Mcp-PasteErr $out
    $tmp = New-TempDir 'kit-mcp.'; $notes = ''
    try {
        # (a range or tag: the newest that matches it; Mcp-Read says what it was pinned from)
        $pk = Mcp-Pkg $out
        if ($pk -and $pk[1] -and -not $pk[2] -and -not $pk[6]) {
            $w = @(Mcp-Lines $out 'G'); $w = if ($w.Count -gt 0) { $w[0] } else { '' }
            $v = Mcp-Latest $pk[0] ($pk[1] + $(if ($w) { "@$w" } else { '' })) $tmp
            if ($v) { $out = @(Mcp-Read $form $in $o.Name $v); Mcp-PasteErr $out }
            elseif ($w) { $notes = "查不到 $($pk[1]) 符合 $w 的版本（沒網路，或沒有 npm？）：先不固定版本，照原本寫的 @$w 在每次啟動時下載" }
            else { $notes = "查不到 $($pk[1]) 的最新版本（沒網路，或沒有 $(if ($pk[0] -eq 'npm') { 'npm' } else { 'curl' })？）：先不固定版本，每次啟動時下載最新的" }
        }
    } finally { Remove-Item -LiteralPath $tmp -Recurse -Force -ErrorAction SilentlyContinue }
    $n = @(Mcp-Lines $out 'N')[0]; $t = @(Mcp-Lines $out 'T')[0]
    $dir = Target-Dir $o.To; $dst = Item-Path $dir 'mcp' $n
    $exists = Test-Path -LiteralPath $dst
    if (Test-Path -LiteralPath $Machine) { $f = Find-Item 'mcp' $n; if ($f) { $exists = $true; $dst = $f } }
    $yaml = (@(Mcp-Lines $out 'Y') -join "`n") + "`n"
    if ($o.Look) {
        $sec = @(foreach ($x in @(Mcp-Lines $out 'X')) { $p = $x.Split("`t"); "{`"where`": $(Json-S $p[0]), `"var`": $(Json-S $p[1])}" })
        $pks = @(foreach ($x in @(Mcp-Lines $out 'P')) { $p = $x.Split("`t"); "{`"kind`": $(Json-S $p[0]), `"package`": $(Json-S $p[1]), `"version`": $(Json-S $p[2]), `"bad`": $(Json-S $p[6])}" })
        $warn = @(Mcp-Lines $out 'W'); if ($notes) { $warn += $notes }
        Out-Json ("{`"name`": $(Json-S $n), `"source`": $(Json-S (Split-Path -Leaf (Split-Path -Parent (Split-Path -Parent $dst)))), `"path`": $(Json-S $dst), `"exists`": $(if ($exists) { 'true' } else { 'false' }), `"type`": $(Json-S $t), `"yaml`": $(Json-S $yaml), " +
            "`"secrets`": [$($sec -join ', ')], `"vars`": $(Json-Arr (Mcp-Lines $out 'V')), `"requires`": $(Json-Arr (Mcp-Lines $out 'R')), `"packages`": [$($pks -join ', ')], `"warnings`": $(Json-Arr $warn)}")
        return
    }
    if ($exists) { Die-C exists "已經有 mcp:${n}（${dst}）：換個名字（kit new mcp 新名字 --config …），或先刪掉它" }
    try { Ensure-Dir (Split-Path -Parent $dst); Write-Text $dst $yaml } catch { Remove-Item -LiteralPath $dst -Force -ErrorAction SilentlyContinue; Die "沒辦法寫 $dst" }
    Say "已建立 $(Rel-Path $dir $dst)（在 $(Split-Path -Leaf $dir)）"
    foreach ($x in @(Mcp-Lines $out 'X')) { $p = $x.Split("`t"); Say "  $($p[0]) 像是密碼或 token：檔案裡寫成 `${$($p[1])}（值沒有寫進去）" }
    $v = @(Mcp-Lines $out 'V'); if ($v.Count -gt 0) { Say "  每台電腦要先設定環境變數：$($v -join '、')" }
    foreach ($w in @(Mcp-Lines $out 'W')) { Warn $w }
    if ($notes) { Warn $notes }
    $pk = Mcp-Pkg $out
    if ($pk -and $pk[2] -and -not $pk[6]) { Say "  套件 $($pk[1]) 固定在 $($pk[2]) 版。先裝好（不然每次啟動時下載）：kit install-deps mcp $n" }
    Say "要用它：kit add mcp $n"
    $script:Quiet2 = $true
    if (-not (Check-Dirs @($dir) $false)) { Warn 'kit check 有問題，送出前請先打  kit check  看看' }
}

# ---------- write into Claude Code, Codex, omp ----------
function Has-Codex { (Test-Path -LiteralPath $CodexDir) -or (Has-Command 'codex') }
function Has-Omp { (Test-Path -LiteralPath $OmpDir) -or (Test-Path -LiteralPath (Join-Path $UserHome '.omp')) -or (Has-Command 'omp') }
function Targets { $t = 'Claude'; if (Has-Codex) { $t += '、Codex' }; if (Has-Omp) { $t += '、omp' }; $t }

function Replace-Block([string]$f, [string]$begin, [string]$end, [string]$body) { # put BODY between the markers, at the end of FILE
    $exists = Test-Path -LiteralPath $f
    if (-not $exists -and -not $body) { return $true }
    $orig = if ($exists) { Read-Text $f } else { '' }
    $nl = if ($orig.Contains("`r`n")) { "`r`n" } else { "`n" }
    $lines = New-Object System.Collections.Generic.List[string]; $skip = $false
    if ($orig -ne '') {
        $parts = $orig -split "`n"; if ($orig.EndsWith("`n")) { $parts = $parts[0..($parts.Count - 2)] }
        foreach ($l in $parts) { $l = $l.TrimEnd("`r"); if ($l -eq $begin) { $skip = $true; continue }; if ($l -eq $end) { $skip = $false; continue }; if (-not $skip) { $lines.Add($l) } }
    }
    if ($skip) { Warn "$f 裡有 kit 的開始標記，但找不到結束標記（$end）：kit 不動這個檔案，請手動修好（刪掉開始那行，或補上結束那行）"; return $false }
    while ($lines.Count -gt 0 -and $lines[$lines.Count - 1] -eq '') { $lines.RemoveAt($lines.Count - 1) }
    $sb = New-Object System.Text.StringBuilder
    foreach ($l in $lines) { [void]$sb.Append($l).Append($nl) }
    if ($body) {
        if (-not $body.EndsWith("`n")) { $body += "`n" }
        if ($lines.Count -gt 0) { [void]$sb.Append($nl) }
        [void]$sb.Append($begin).Append($nl).Append($body.Replace("`r`n", "`n").Replace("`n", $nl)).Append($end).Append($nl)
    }
    $new = $sb.ToString()
    if ($exists -and $new -ceq $orig) { return $true }
    if ($new -eq '') { Remove-Item -LiteralPath $f -Force; return $true }   # nothing left: kit made it
    Ensure-Dir (Split-Path -Parent $f)
    $tmp = Temp-Next $f
    Write-Text $tmp $new
    if ($exists) { Swap-In $tmp $f $false } else { Move-Item -LiteralPath $tmp -Destination $f }
    $true
}
function Rules-Body($names, [string]$mode) { # text for the instructions file
    $sb = New-Object System.Text.StringBuilder
    foreach ($n in @($names | Where-Object { $_ })) {
        $p = Item-File 'rule' $n; if (-not $p) { Warn "rule $n not found in any source"; continue }
        if ($mode -eq 'import') { [void]$sb.Append('@' + $p.Replace('\', '/').Replace(' ', '\ ') + "`n") }
        else { $t = Read-Text $p; [void]$sb.Append("<!-- rule: $n -->`n").Append($t); if (-not $t.EndsWith("`n")) { [void]$sb.Append("`n") } }
    }
    $sb.ToString()
}
function Set-Rules([string]$f, $names, [string]$mode, [string]$more = '') { [void](Replace-Block $f $BeginMark $EndMark ((Rules-Body $names $mode) + $more)) }   # MORE: text after the rules
function Apply-Rules($want) { # the account's instructions (Claude, Codex, omp): the rules, and the python line when one of
    # the skills has kit's venv (a folder's own instructions never get it: kit only adds what it was asked to)
    $rules = Of-Kind $want 'rule'; $hint = Py-Hint (Of-Kind $want 'skill')
    Set-Rules (Join-Path $ClaudeDir 'CLAUDE.md') $rules 'import' $hint
    if (Has-Codex) { Set-Rules (Join-Path $CodexDir 'AGENTS.md') $rules 'inline' $hint }
    if (Has-Omp) { Set-Rules (Join-Path $OmpDir 'AGENTS.md') $rules 'inline' $hint }
}

function Skills-Plan([string]$dir, [string]$kind, $names) { # what Sync-Skills will do with the wanted skills; changes nothing
    # rows @{ a; n; sum; src } (the same as unix/kit's skills_plan). sum: the source's hash, or (yours) the copy's: a plan stays
    # the same plan only while neither changed. a: add, update, same, missing, foreign (git tracks it: a project's own),
    # takeover (one git does not track: backed up, then kit's), modified, replace, remove, keep, drop
    $names = @($names | Where-Object { $_ })
    foreach ($n in $names) {
        $p = Find-Item 'skill' $n; if (-not $p) { @{ a = 'missing'; n = $n; sum = ''; src = '' }; continue }
        $dst = Join-Path $dir $n; $old = State-Get $kind $n
        # one this machine has: its copy stays unless this sync takes the source's (Takes)
        if ($old -and (Test-Path -LiteralPath $dst -PathType Container) -and -not (Takes 'skill' $n)) { @{ a = 'held'; n = $n; sum = $old; src = '' }; continue }
        $src = Split-Path -Parent $p; $h = Dir-Hash $src
        if ((Test-Path -LiteralPath $dst) -and -not $old) {
            if (@(Git-Q -C $dst ls-files | Select-Object -First 1).Count -gt 0) { @{ a = 'foreign'; n = $n; sum = ''; src = '' } }
            else { @{ a = 'takeover'; n = $n; sum = $h; src = $src } }
            continue
        }
        if ($old -and (Test-Path -LiteralPath $dst)) {
            $cur = Dir-Hash $dst
            # already what kit would put there (the new version came in some other way): not your change, kit's again
            if ($cur -ne $old -and $cur -ne $h) {
                if ($script:Force) { @{ a = 'replace'; n = $n; sum = "$cur $h"; src = $src } } else { @{ a = 'modified'; n = $n; sum = $cur; src = '' } }
                continue
            }
        }
        if ($h -eq $old -and (Test-Path -LiteralPath $dst)) { @{ a = 'same'; n = $n; sum = $h; src = $src } }
        elseif ($old -and (Test-Path -LiteralPath $dst)) { @{ a = 'update'; n = $n; sum = $h; src = $src } }
        else { @{ a = 'add'; n = $n; sum = $h; src = $src } }
    }
    foreach ($n in State-List $kind) {
        if ($names -contains $n) { continue }
        $dst = Join-Path $dir $n; $old = State-Get $kind $n
        if (Test-Path -LiteralPath $dst -PathType Container) {
            $cur = Dir-Hash $dst
            if ($cur -ne $old) { @{ a = $(if ($script:Force) { 'drop' } else { 'keep' }); n = $n; sum = $cur; src = '' }; continue }
        }
        @{ a = 'remove'; n = $n; sum = $old; src = '' }
    }
}
function Sync-Skills([string]$dir, [string]$kind, $names) { # copy wanted skills into DIR, as Skills-Plan says
    $names = @($names | Where-Object { $_ })
    if ($names.Count -gt 0) { Ensure-Dir $dir }
    foreach ($r in @(Skills-Plan $dir $kind $names)) {
        $n = $r.n; $dst = Join-Path $dir $n
        if ($r.a -ne 'foreign' -and $r.a -ne 'missing' -and $null -ne (State-Get 'skipped' $dst)) { State-Del 'skipped' $dst }
        switch ($r.a) {
            'missing' { Warn "skill $n not found in any source" }
            'foreign' {   # someone else's folder: say it once, not at every sync
                if ($null -eq (State-Get 'skipped' $dst)) { Warn "$dst 已經存在，不是 kit 放的，跳過（只提醒這一次）"; State-Set 'skipped' $dst 1 }
            }
            'modified' { Warn "skill ${n}（${dir}）被手動改過，跳過（kit sync --force 會蓋掉，你改的會先備份）" }
            'same' { Link-Deps $n $dst }
            'held' { Link-Deps $n $dst }
            { $_ -in 'add', 'update', 'replace', 'takeover' } {
                $sum = $r.sum
                if ($r.a -eq 'replace') {
                    $b = Backup-Skill $dst $n
                    if (-not $b) { Warn "沒辦法備份你改過的 skill ${n}（${dir}），沒有蓋掉"; break }
                    Say "  你改過的 skill $n 備份在 $b"; $sum = $sum.Substring($sum.IndexOf(' ') + 1)
                } elseif ($r.a -eq 'takeover') {
                    $b = Backup-Skill $dst $n
                    if (-not $b) { Warn "${dst} 不是 kit 放的，沒辦法備份，沒有換成 kit 的"; break }
                    Say "  ${dst} 不是 kit 放的：備份在 ${b}，換成 kit 的"
                }
                if (Test-Path -LiteralPath $dst) { Drop-DepsLink $dst; Remove-Retry $dst }
                Copy-Item -LiteralPath $r.src -Destination $dst -Recurse; Drop-Caches $dst
                State-Set $kind $n $sum; Say "  skill $n → $dir"
                Link-Deps $n $dst
            }
            'drop' {   # you changed it: never deleted; --force keeps a backup
                $b = Backup-Skill $dst $n
                if (-not $b) { Warn "沒辦法備份你改過的 skill ${n}（${dir}），沒有刪"; break }
                Say "  removed skill $n ← $dir（你改過的那份備份在 $b）"; State-Del $kind $n
            }
            'keep' {   # without --force the copy stays and is yours from now on
                Warn "skill ${n}（${dir}）被手動改過，沒有刪；kit 之後不再管它，不要了請自己刪"; State-Del $kind $n
            }
            'remove' {
                if (Test-Path -LiteralPath $dst) { Drop-DepsLink $dst; Remove-Retry $dst }
                State-Del $kind $n; Say "  removed skill $n ← $dir"
            }
        }
    }
}
function Backup-Skill([string]$dst, [string]$n) { # move a hand-edited skill copy to kit's backups (not a skills folder); returns where, or nothing
    $d = Join-Path (Join-Path $KitConf 'backups') 'skills'
    $t = Get-Date -Format 'yyyyMMdd-HHmmss'; $b = Join-Path $d "$n-$t"; $i = 1
    while (Test-Path -LiteralPath $b) { $b = Join-Path $d "$n-$t-$i"; $i++ }
    try {
        Drop-DepsLink $dst                                   # kit's links, not your files
        Ensure-Dir $d; Move-Item -LiteralPath $dst -Destination $b -ErrorAction Stop; return $b
    } catch { return $null }
}
function Sync-McpJson([string]$f, [string]$kind, $names) { # wanted MCP -> FILE's mcpServers
    # A server the user already has under that name (not kit's) is never replaced, so never removed either.
    # state.tsv changes only after FILE was written: if that fails, the next sync tries again.
    $names = @($names | Where-Object { $_ }); $ops = New-Object System.Collections.Generic.List[object]
    $sets = @(); $dels = @()
    foreach ($n in $names) {
        $p = Item-File 'mcp' $n; if (-not $p) { Warn "mcp $n not found in any source"; continue }
        $k = Mcp-Json $p; if (-not $k) { continue }
        $sum = Text-Hash $k; $old = State-Get $kind $n
        if ($old -eq $sum) { continue }
        if (-not $old -and $null -ne (Json-Get $f "mcpServers.$n")) {
            if ($null -eq (State-Get 'skipped' "$f#mcp.$n")) { Warn "$f 已經有自己的 MCP ${n}，不是 kit 放的，kit 不動它（只提醒這一次）"; State-Set 'skipped' "$f#mcp.$n" 1 }
            continue
        }
        $ops.Add(@('set', "mcpServers.$n", $k)); $sets += , @($n, $sum); Say "  mcp $n → $f"
    }
    foreach ($n in State-List $kind) {
        if ($names -contains $n) { continue }
        $ops.Add(@('del', "mcpServers.$n")); $dels += $n; Say "  removed mcp $n ← $f"
    }
    if ($ops.Count -gt 0) {
        Json-Edit $f $ops.ToArray(); Prune-Empty $f @('mcpServers')
        foreach ($x in $sets) { State-Set $kind $x[0] $x[1]; if ($null -ne (State-Get 'skipped' "$f#mcp.$($x[0])")) { State-Del 'skipped' "$f#mcp.$($x[0])" } }
        foreach ($n in $dels) { State-Del $kind $n }
    }
}

# ---------- only through kit: what kit did not put there and is not the company's is not loaded ----------
# (the same as unix/kit's; its comment says more) The company's are left as they are: the tool vendor's, the admin's
# (the managed folders only an admin can write), what a project committed (git ls-files). Everything else kit did not put
# there is turned off in each tool's own settings (files never deleted or moved). blocked.tsv: TOOL KIND NAME SCOPE DIR
# PATH TARGET PREV, each entry kit wrote and what was there before, to put it back.
$script:Blocked = Join-Path $KitConf 'blocked.tsv'
$script:KS = [string][char]28                               # joins JSON keys that may hold a "." (plugin ids)
if ($OnWindows) { $script:AdminClaude = @('C:\Program Files\ClaudeCode'); $script:AdminCodex = @(Join-Path (Env-Or 'ProgramData' 'C:\ProgramData') 'OpenAI\Codex') }
else { $script:AdminClaude = @('/Library/Application Support/ClaudeCode', '/etc/claude-code'); $script:AdminCodex = @('/etc/codex') }
$script:DieThrow = $false                                   # Die throws instead of stopping kit (a block that could not be written)
function Block-Rows { if (Test-Path -LiteralPath $Blocked) { @((Read-Text $Blocked) -split "`n" | ForEach-Object { $_.TrimEnd("`r") } | Where-Object { $_ }) } else { @() } }
function Ord-Set { New-Object Collections.Hashtable ([StringComparer]::Ordinal) }
function Skill-Names([string]$root) { # the folders with a SKILL.md in ROOT, sorted (no dot folders, as a shell glob)
    if (-not (Test-Path -LiteralPath $root -PathType Container)) { return @() }
    @(Sorted-Names (Get-ChildItem -LiteralPath $root -Directory -Force | Where-Object { -not $_.Name.StartsWith('.') -and (Test-Path -LiteralPath (Join-Path $_.FullName 'SKILL.md') -PathType Leaf) }))
}
function Jg([string]$f, [string]$p) { try { Json-Get $f $p $KS } catch { $null } }   # Json-Get with keys joined by KS; $null when FILE is not JSON
function Block-Dirs { # the folders looked at: kit's, the one the tool started in (kit sync --hook), those with something blocked already
    $h = Home-Real; $l = @(Dirs-Registered)
    if ($env:KIT_HOOK_DIR) { $t = @(Git-Q -C $env:KIT_HOOK_DIR rev-parse --show-toplevel); $l += $(if ($t.Count -gt 0 -and $t[0]) { Full-Path $t[0] } else { $env:KIT_HOOK_DIR }) }
    foreach ($r in Block-Rows) { $f = $r.Split("`t"); if ($f.Count -gt 4 -and $f[4] -ne '-') { $l += $f[4] } }
    @(Uniq $l | Where-Object { (Test-Path -LiteralPath $_ -PathType Container) -and $_ -ne $h -and $_ -ne $UserHome -and -not (Is-RootDir $_) })
}
function Blk([string]$c, [string]$k, [string]$n, [string]$s, [string]$d, [string]$p, $tools) { # a Block-Scan row per tool that loads it, with where kit turns it off
    foreach ($t in @($tools | Where-Object { $_ })) {
        $g = switch ("${t}:$k") {
            'claude:skill' { if ($s -eq 'folder') { Join-Path (Join-Path $d '.claude') 'settings.local.json' } else { Join-Path $ClaudeDir 'settings.json' } }
            'claude:mcp' { if ((Split-Path -Leaf $p) -ceq '.mcp.json') { Join-Path (Join-Path $d '.claude') 'settings.local.json' } else { Join-Path $ClaudeDir 'settings.json' } }
            'claude:plugin' { Join-Path $ClaudeDir 'settings.json' }
            'codex:skill' { Join-Path $CodexDir 'config.toml' }
            'codex:plugin' { Join-Path $CodexDir 'config.toml' }
            'codex:mcp' { $p }
            'omp:skill' { Join-Path $OmpDir 'config.yml' }
            'omp:mcp' { Join-Path $OmpDir 'mcp.json' }
            'omp:plugin' { 'omp' }
        }
        "$c`t$t`t$k`t$n`t$s`t$(if ($d) { $d } else { '-' })`t$p`t$g"
    }
}
# (Claude lists a folder's install, --scope local, in the same file: kit's when kit installed it there, kit add --dir)
function Plugin-Class([string]$t, [string]$n) { if ($n.EndsWith('@kit', [StringComparison]::Ordinal) -and (@(Plugin-Kits $t) -ccontains $n.Substring(0, $n.Length - 4))) { 'kit' } else { 'other' } }
function Omp-PluginOff([string]$f, [string]$n) { # omp has turned it off already ("enabled": false in its first entry)
    try {
        $o = Json-Parse (Read-Text $f); foreach ($key in 'plugins', $n) { $i = Json-Child $o $key; if ($i -lt 0) { return $false }; $o = $o.v[$i] }
        if ($o.t -ne 'a' -or $o.v.Count -eq 0) { return $false }
        $e = $o.v[0]; $i = Json-Child $e 'enabled'
        return ($i -ge 0 -and $e.v[$i].t -eq 'v' -and $e.v[$i].raw -ceq 'false')
    } catch { return $false }
}
function Block-Scan { # rows CLASS TOOL KIND NAME SCOPE DIR PATH TARGET for the skills, MCP and plugins the tools load (CLASS: kit, company or other)
    $tc = $(if (Has-Codex) { 'codex' } else { '' }); $to = $(if (Has-Omp) { 'omp' } else { '' })
    $sd = Join-Path $ClaudeDir 'skills'                       # Claude's account skills (omp reads them too)
    foreach ($n in Skill-Names $sd) { Blk $(if (State-Get 'skill' $n) { 'kit' } else { 'other' }) 'skill' $n 'account' '' (Join-Path $sd $n) @('claude', $to) }
    $org = "$(Jg $ClaudeJson "oauthAccount${KS}organizationUuid")".Replace('"', ''); $typ = "$(Jg $ClaudeJson "oauthAccount${KS}organizationType")".Replace('"', '')
    $sy = Join-Path $sd 'synced'                              # Claude's synced skills: <org>_<user>\
    if (Test-Path -LiteralPath $sy -PathType Container) {
        foreach ($b in Sorted-Names (Get-ChildItem -LiteralPath $sy -Directory -Force | Where-Object { -not $_.Name.StartsWith('.') })) {
            $bd = Join-Path $sy $b; $lv = Json-LeavesOf (Join-Path $bd 'manifest.json'); if ($null -eq $lv) { continue }
            $admin = $org -and $b.StartsWith("${org}_", [StringComparison]::Ordinal) -and ($typ -clike '*team*' -or $typ -clike '*enterprise*')
            $ids = New-List; $nm = Ord-Set; $src = Ord-Set
            foreach ($x in $lv) {
                if ($x.Count -ne 4 -or $x[0] -cne 'skills') { continue }
                $v = $x[3] -replace '^"|"$', ''
                $id = "$($x[1])"
                if ($x[2] -ceq 'name') { $nm[$id] = $v } elseif ($x[2] -ceq 'source') { $src[$id] = $v } else { continue }
                if (-not $ids.Contains($id)) { $ids.Add($id) }
            }
            foreach ($i in $ids) {
                $n = "$($nm[$i])"; if (-not $n) { continue }
                $c = $(if ("$($src[$i])" -clike 'anthropic*' -or $admin) { 'company' } else { 'other' })
                Blk $c 'skill' $n 'account' '' (Join-Path $bd $n) @('claude')
            }
        }
    }
    foreach ($m in $AdminClaude) {                            # the admin's
        $ms = Join-Path (Join-Path $m '.claude') 'skills'
        foreach ($n in Skill-Names $ms) { Blk 'company' 'skill' $n 'account' '' (Join-Path $ms $n) @('claude') }
        $f = Join-Path $m 'managed-mcp.json'; if (Test-Path -LiteralPath $f -PathType Leaf) { foreach ($n in Json-Keys $f @('mcpServers')) { Blk 'company' 'mcp' $n 'account' '' $f @('claude') } }
    }
    foreach ($r in @((Join-Path (Join-Path $CodexDir 'skills') '.system')) + @(foreach ($m in $AdminCodex) { Join-Path $m 'skills' })) {   # Codex's own, the admin's
        foreach ($n in Skill-Names $r) { Blk 'company' 'skill' $n 'account' '' (Join-Path $r $n) @($tc, $to) }
    }
    $r = Join-Path $CodexDir 'skills'; foreach ($n in Skill-Names $r) { Blk 'other' 'skill' $n 'account' '' (Join-Path $r $n) @($tc, $to) }
    foreach ($n in Skill-Names $AgentsSkills) { Blk $(if (State-Get 'skill.agents' $n) { 'kit' } else { 'other' }) 'skill' $n 'account' '' (Join-Path $AgentsSkills $n) @($tc, $to) }
    $r = Join-Path $OmpDir 'skills'; foreach ($n in Skill-Names $r) { Blk 'other' 'skill' $n 'account' '' (Join-Path $r $n) @($to) }
    if (Test-Path -LiteralPath $ClaudeJson -PathType Leaf) { foreach ($n in Json-Keys $ClaudeJson @('mcpServers')) { Blk $(if (State-Get 'mcp' $n) { 'kit' } else { 'other' }) 'mcp' $n 'account' '' $ClaudeJson @('claude', $to) } }
    foreach ($m in $AdminCodex) { foreach ($f in @((Join-Path $m 'managed_config.toml'), (Join-Path $m 'config.toml'))) { if (Test-Path -LiteralPath $f -PathType Leaf) { foreach ($n in Toml-McpNames $f) { Blk 'company' 'mcp' $n 'account' '' $f @($tc) } } } }
    $cx = Join-Path $CodexDir 'config.toml'
    if (Test-Path -LiteralPath $cx -PathType Leaf) { foreach ($n in Toml-McpNames $cx) { Blk 'other' 'mcp' $n 'account' '' $cx @($tc) } }
    $f = Join-Path $OmpDir 'mcp.json'
    if (Test-Path -LiteralPath $f -PathType Leaf) { foreach ($n in Json-Keys $f @('mcpServers')) { Blk $(if (State-Get 'mcp.omp' $n) { 'kit' } else { 'other' }) 'mcp' $n 'account' '' $f @($to) } }
    # plugins (from a marketplace: never the company's; kit's are <name>@kit)
    $f = Join-Path (Join-Path $ClaudeDir 'plugins') 'installed_plugins.json'
    if (Test-Path -LiteralPath $f -PathType Leaf) { foreach ($n in Json-Keys $f @('plugins')) { Blk (Plugin-Class 'claude' $n) 'plugin' $n 'account' '' $f @('claude') } }
    if ($tc -and (Test-Path -LiteralPath $cx -PathType Leaf)) { foreach ($n in Toml-Tables $cx 'plugins') { Blk (Plugin-Class 'codex' $n) 'plugin' $n 'account' '' $cx @('codex') } }
    $f = Join-Path (Join-Path (Join-Path $UserHome '.omp') 'plugins') 'installed_plugins.json'
    if ($to -and (Test-Path -LiteralPath $f -PathType Leaf) -and (Has-Command 'omp')) {
        foreach ($n in Json-Keys $f @('plugins')) { if (-not (Omp-PluginOff $f $n)) { Blk (Plugin-Class 'omp' $n) 'plugin' $n 'account' '' $f @('omp') } }
    }
    foreach ($d in Block-Dirs) {                              # the folders
        $tracked = @(Git-Q -C $d ls-files -- .claude/skills .agents/skills .codex/skills .omp/skills .mcp.json .codex/config.toml .omp/mcp.json)
        foreach ($x in @(@('.claude', 'skill', @('claude', $to)), @('.agents', 'skill.agents', @($tc, $to)), @('.codex', '', @($tc)), @('.omp', '', @($to)))) {
            $r = Join-Path (Join-Path $d $x[0]) 'skills'
            foreach ($n in Skill-Names $r) {
                if ($x[1] -and (State-Get (Dir-Kind $d $x[1]) $n)) { $c = 'kit' } elseif ($tracked -ccontains "$($x[0])/skills/$n/SKILL.md") { $c = 'company' } else { $c = 'other' }
                Blk $c 'skill' $n 'folder' $d (Join-Path $r $n) $x[2]
            }
        }
        $f = Join-Path $d '.mcp.json'
        if (Test-Path -LiteralPath $f -PathType Leaf) { foreach ($n in Json-Keys $f @('mcpServers')) {
            if (State-Get (Dir-Kind $d 'mcp') $n) { $c = 'kit' } elseif ($tracked -ccontains '.mcp.json') { $c = 'company' } else { $c = 'other' }
            Blk $c 'mcp' $n 'folder' $d $f @('claude', $to) } }
        $c = $(if ($tracked -ccontains '.codex/config.toml') { 'company' } else { 'other' }); $f = Join-Path (Join-Path $d '.codex') 'config.toml'
        if (Test-Path -LiteralPath $f -PathType Leaf) { foreach ($n in Toml-McpNames $f) { Blk $c 'mcp' $n 'folder' $d $f @($tc) } }
        $c = $(if ($tracked -ccontains '.omp/mcp.json') { 'company' } else { 'other' }); $f = Join-Path (Join-Path $d '.omp') 'mcp.json'
        if (Test-Path -LiteralPath $f -PathType Leaf) { foreach ($n in Json-Keys $f @('mcpServers')) { Blk $c 'mcp' $n 'folder' $d $f @($to) } }
        if (Test-Path -LiteralPath $ClaudeJson -PathType Leaf) {
            $pks = @($d); if ($d.Contains('\')) { $pks += $d.Replace('\', '/') }; $seen = Ord-Set
            foreach ($pk in $pks) { foreach ($n in Json-Keys $ClaudeJson @('projects', $pk, 'mcpServers')) { if (-not $seen.ContainsKey($n)) { $seen[$n] = 1; Blk 'other' 'mcp' $n 'folder' $d $ClaudeJson @('claude') } } }
        }
    }
}
function Block-Plan { # what kit sync turns off: Block-Scan's other rows, except a name that is kit's or the company's in that tool
    # (each tool turns off by name), once per tool kind name target -> rows TOOL KIND NAME SCOPE DIR PATH TARGET
    $rows = @(Block-Scan); $keep = Ord-Set; $seen = Ord-Set
    foreach ($r in $rows) { $f = $r.Split("`t"); if ($f[0] -cne 'other') { $keep["$($f[1])`t$($f[2])`t$($f[3])"] = 1 } }
    foreach ($r in $rows) {
        $f = $r.Split("`t"); $k = "$($f[1])`t$($f[2])`t$($f[3])"
        if ($f[0] -cne 'other' -or $keep.ContainsKey($k)) { continue }
        $u = "$k`t$($f[7])"; if ($seen.ContainsKey($u)) { continue }; $seen[$u] = 1
        $f[1..7] -join "`t"
    }
}
function Toml-Lines([string]$text) { if ($text -eq '') { return @() }; $l = $text -split "`n"; if ($text.EndsWith("`n")) { $l = $l[0..($l.Count - 2)] }; $l }   # as awk reads them
function Toml-Tables([string]$f, [string]$pre) { # the X of each [PRE.X] table outside kit's blocks (quotes taken off)
    $in = $false
    @(foreach ($l in Toml-Lines (Read-Text $f)) { $l = $l.TrimEnd("`r")
        if ($l -ceq $TomlBegin) { $in = $true }; if ($l -ceq $TomlEnd) { $in = $false; continue }; if ($in) { continue }
        $l = $l -replace '^[ \t]*', ''
        if ($l.StartsWith("[$pre.", [StringComparison]::Ordinal)) { ($l.Substring($pre.Length + 2) -replace '\][ \t]*(#.*)?$', '').Replace('"', '') } })
}
function Toml-Enabled([string]$f, [string]$table, $value = $null) { # without VALUE: [TABLE]'s enabled value ('none': no such line;
    # $null: no such table); with VALUE set it ('none': the line taken out), $false when FILE has no such table. Only tables outside kit's blocks
    $set = $null -ne $value
    if (-not (Test-Path -LiteralPath $f -PathType Leaf)) { if ($set) { return $false }; return $null }
    $norm = { param($s) ($s -replace '[ \t]*#.*$', '') -replace '[ \t"]', '' }
    $want = & $norm "[$table]"; $text = Read-Text $f
    $out = New-List; $hold = New-List; $intab = $false; $kb = $false; $found = $false; $did = $false; $cur = ''
    $flush = { if ($intab -and $set -and -not $did -and $value -ne 'none') { $out.Add("enabled = $value") }; if ($intab) { $did = $true }; foreach ($h in $hold) { $out.Add($h) }; $hold.Clear() }
    foreach ($l0 in Toml-Lines $text) {
        $l = $l0 -replace "`r$", ''
        if ($l -ceq $TomlBegin) { . $flush; $intab = $false; $kb = $true; $out.Add($l0); continue }
        if ($l -ceq $TomlEnd) { $kb = $false; $out.Add($l0); continue }
        if ($kb) { $out.Add($l0); continue }
        if ($l -cmatch '^[ \t]*\[') { . $flush; $intab = ((& $norm $l) -ceq $want); if ($intab) { $found = $true }; $out.Add($l0); continue }
        if ($intab -and $l -cmatch '^[ \t]*enabled[ \t]*=') {
            $cur = ($l -replace '^[ \t]*enabled[ \t]*=[ \t]*', '') -replace '[ \t]*(#.*)?$', ''
            if ($set) { $did = $true; if ($value -ne 'none') { $out.Add("enabled = $value") } }
            continue
        }
        if ($intab -and $l -cmatch '^[ \t]*$') { $hold.Add($l0); continue }
        if ($intab) { foreach ($h in $hold) { $out.Add($h) }; $hold.Clear() }
        $out.Add($l0)
    }
    . $flush
    if (-not $set) { if (-not $found) { return $null }; if ($cur -eq '') { return 'none' }; return $cur }
    if (-not $found) { return $false }
    $new = ($out -join "`n") + "`n"; if ($new -cne $text) { Write-Text $f $new }
    $true
}
function Yaml-ListRm([string]$f, [string]$k, [string]$v) { # VALUE out of the top-level list KEY (Yaml-ListAdd's two forms); the KEY line goes too when nothing is left in it
    if (-not (Test-Path -LiteralPath $f -PathType Leaf)) { return }
    $unq = { param($s) $s = ($s -replace '^[ \t]+', '') -replace '[ \t\r]+$', ''; if ($s -cmatch '^".*"$' -or $s -cmatch "^'.*'$") { $s = $s.Substring(1, $s.Length - 2) }; $s }
    $out = New-List; $buf = New-List; $st = 0; $key = ''; $kept = $false; $gone = $false
    $done = { if ($kept -or -not $gone) { $out.Add($key) }; foreach ($b in $buf) { $out.Add($b) }; $buf.Clear(); $st = 2 }
    foreach ($l in Toml-Lines (Read-Text $f)) {
        if ($st -eq 1 -and $l -cmatch '^[ \t]*-[ \t]') {
            $x = ($l -replace '^[ \t]*-[ \t]*', '') -replace '[ \t]+#.*$', ''
            if ((& $unq $x) -ceq $v) { $gone = $true; continue }
            $kept = $true; $buf.Add($l); continue
        }
        if ($st -eq 1 -and $l -cmatch "^[ \t]*(#.*)?`r?$") { $buf.Add($l); continue }
        if ($st -eq 1) { . $done }
        if ($st -eq 0 -and $l.StartsWith("${k}:", [StringComparison]::Ordinal)) {
            if ($l.Substring($k.Length + 1) -cmatch '^[ \t]*\[.*\]') {
                $a = $l.IndexOf('['); $b = $l.IndexOf(']'); $inner = $l.Substring($a + 1, $b - $a - 1)
                $s = @(foreach ($i in $inner.Split(',')) { $u = & $unq $i; if ($u -cne $v -and $u -ne '') { $u } }) -join ', '
                if ($s -ne '' -or (& $unq $inner) -eq '') { $out.Add($l.Substring(0, $a + 1) + $s + $l.Substring($b)) }
                $st = 2; continue
            }
            $st = 1; $key = $l; continue
        }
        $out.Add($l)
    }
    if ($st -eq 1) { . $done }
    Write-Text $f $(if ($out.Count -gt 0) { ($out -join "`n") + "`n" } else { '' })
}
function Block-Was([string]$t, [string]$k, [string]$n, [string]$g) { # what TARGET has there before kit turns it off (has / none / the value)
    $v = $null
    switch ("${t}:$k") {
        'claude:skill' { $v = Jg $g "skillOverrides$KS$n" }
        'claude:mcp' {
            if ((Split-Path -Leaf $g) -ceq 'settings.json') { if ((Flat-Json (Jg $g 'deniedMcpServers')).Contains("{`"serverName`":$(Json-Str $n)}")) { $v = 'has' } }
            elseif (@(Json-Strs $g 'disabledMcpjsonServers') -ccontains (Json-Str $n)) { $v = 'has' }
        }
        'claude:plugin' { $v = Jg $g "enabledPlugins$KS$n" }
        'codex:mcp' { $v = Toml-Enabled $g "mcp_servers.$n" }
        'codex:plugin' { $v = Toml-Enabled $g "plugins.$n" }
        'omp:skill' { if (@(YGet $g 'disabledExtensions') -ccontains "skill:$n") { $v = 'has' } }
        'omp:mcp' { if (@(Json-Strs $g 'disabledServers') -ccontains (Json-Str $n)) { $v = 'has' } }
    }
    if ($v) { "$v" } else { 'none' }
}
function Block-Json([string]$f, $op) { # one Json-Edit (keys joined by KS); a file kit made is remembered (Drop-Made)
    if (-not (Test-Path -LiteralPath $f)) { State-Set 'made' $f 1 }
    Json-Edit $f @(, $op) $KS
}
function Block-Try([scriptblock]$do) { # run DO; $false when it could not (kit's own stop is said already; the rest is said here)
    $script:DieThrow = $true
    try { $r = @(& $do); if ($r.Count -gt 0 -and $r[-1] -is [bool]) { return $r[-1] }; return $true }
    catch { if ($_.Exception.Message -cne 'kit-die') { Warn $_.Exception.Message }; return $false }
    finally { $script:DieThrow = $false }
}
function Block-Do([string]$t, [string]$k, [string]$n, [string]$g, [bool]$new) { # turn it off there (only what is not off already; omp's
    # plugin command only when NEW); $false when it could not
    Block-Try {
        switch ("${t}:$k") {
            'claude:skill' { if ((Jg $g "skillOverrides$KS$n") -cne '"off"') { Block-Json $g @('set', "skillOverrides$KS$n", '"off"') } }
            'claude:mcp' {
                if ((Block-Was $t $k $n $g) -ceq 'has') { break }
                if ((Split-Path -Leaf $g) -ceq 'settings.json') { Block-Json $g @('addjson', 'deniedMcpServers', "{`"serverName`":$(Json-Str $n)}") }
                else { Block-Json $g @('addstr', 'disabledMcpjsonServers', $n) }
            }
            'claude:plugin' { if ((Jg $g "enabledPlugins$KS$n") -cne 'false') { Block-Json $g @('set', "enabledPlugins$KS$n", 'false') } }
            'codex:mcp' { if ((Toml-Enabled $g "mcp_servers.$n") -cne 'false') { return [bool](Toml-Enabled $g "mcp_servers.$n" 'false') } }
            'codex:plugin' { if ((Toml-Enabled $g "plugins.$n") -cne 'false') { return [bool](Toml-Enabled $g "plugins.$n" 'false') } }
            'omp:skill' {
                if ((Block-Was $t $k $n $g) -ceq 'has') { break }
                if (-not (Test-Path -LiteralPath $g)) { State-Set 'made' $g 1 }
                Yaml-ListAdd $g 'disabledExtensions' "skill:$n"
            }
            'omp:mcp' { if ((Block-Was $t $k $n $g) -cne 'has') { Block-Json $g @('addstr', 'disabledServers', $n) } }
            'omp:plugin' { if ($new) { return [bool](Plugin-Run 'omp' @('plugin', 'disable', '--scope', 'user', $n)) } }
        }
    }
}
function Block-Undo([string]$t, [string]$k, [string]$n, [string]$g, [string]$p) { # kit's entry out, what was there before back; $false when it could not
    if ($g -cne 'omp' -and -not (Test-Path -LiteralPath $g -PathType Leaf)) { return $true }
    Block-Try {
        switch ("${t}:$k") {
            'claude:skill' {
                if ((Jg $g "skillOverrides$KS$n") -cne '"off"') { return $true }
                if ($p -ceq 'none') { Block-Json $g @('del', "skillOverrides$KS$n"); Prune-Empty $g @('skillOverrides') } else { Block-Json $g @('set', "skillOverrides$KS$n", $p) }
            }
            'claude:mcp' {
                if ($p -ceq 'has') { break }
                if ((Split-Path -Leaf $g) -ceq 'settings.json') { Block-Json $g @('rmjson', 'deniedMcpServers', "{`"serverName`":$(Json-Str $n)}"); Prune-Empty $g @('deniedMcpServers') }
                else { Block-Json $g @('rmstr', 'disabledMcpjsonServers', $n); Prune-Empty $g @('disabledMcpjsonServers') }
            }
            'claude:plugin' {
                if ((Jg $g "enabledPlugins$KS$n") -cne 'false') { return $true }
                if ($p -ceq 'none') { Block-Json $g @('del', "enabledPlugins$KS$n"); Prune-Empty $g @('enabledPlugins') } else { Block-Json $g @('set', "enabledPlugins$KS$n", $p) }
            }
            'codex:mcp' { if ((Toml-Enabled $g "mcp_servers.$n") -ceq 'false' -and -not (Toml-Enabled $g "mcp_servers.$n" $p)) { return $false } }
            'codex:plugin' { if ((Toml-Enabled $g "plugins.$n") -ceq 'false' -and -not (Toml-Enabled $g "plugins.$n" $p)) { return $false } }
            'omp:skill' {
                if ($p -cne 'has') { Yaml-ListRm $g 'disabledExtensions' "skill:$n" }
                if ((Get-Item -LiteralPath $g).Length -eq 0 -and $null -ne (State-Get 'made' $g)) { Remove-Item -LiteralPath $g -Force; State-Del 'made' $g }   # a file only kit made, empty again
            }
            'omp:mcp' { if ($p -cne 'has') { Block-Json $g @('rmstr', 'disabledServers', $n); Prune-Empty $g @('disabledServers') } }
            'omp:plugin' { if ((Has-Command 'omp') -and -not (Plugin-Run 'omp' @('plugin', 'enable', '--scope', 'user', $n))) { return $false } }
        }
        if ($g.EndsWith('.json', [StringComparison]::Ordinal)) { Drop-Made $g }
        $pd = Split-Path -Parent $g                           # (only an empty .claude)
        if ((Split-Path -Leaf $g) -ceq 'settings.local.json' -and (Split-Path -Leaf $pd) -ceq '.claude' -and -not (Test-Path -LiteralPath $g) -and @(Get-ChildItem -LiteralPath $pd -Force).Count -eq 0) { Remove-Item -LiteralPath $pd -Force }
        $true
    }
}
function Block-Say([string]$t, [string]$k, [string]$n, [string]$p) { # one line for people
    $tn = switch -CaseSensitive ($t) { 'claude' { 'Claude' } 'codex' { 'Codex' } default { $t } }
    if ($p.StartsWith($UserHome + [IO.Path]::DirectorySeparatorChar, [StringComparison]::Ordinal)) { $p = '~' + $p.Substring($UserHome.Length) }
    "  $tn $k $n（$p）"
}
function Codex-SkillsOff($plan) { # [[skills.config]] tables turning off PLAN's Codex skills (in kit's block)
    -join @(foreach ($r in @($plan)) { $f = $r.Split("`t"); if ($f[0] -ceq 'codex' -and $f[1] -ceq 'skill') { "[[skills.config]]`nname = $(Json-Str $f[2])`nenabled = false`n`n" } })
}
function Still-There([string]$p, [string]$n) { # a blocked row's item is still where it was found (its folder; its name in that file)
    if (-not $p -or (Test-Path -LiteralPath $p -PathType Container)) { return $true }
    (Test-Path -LiteralPath $p -PathType Leaf) -and (Read-Text $p).Contains($n)
}
function Sync-Blocks($plan) { # Block-Plan's rows turned off in the tools' settings, kit's entries no longer in it put back; blocked.tsv
    # says what kit wrote. Tells what it newly turned off (the first kit sync after kit self-update too).
    $plan = @($plan | Where-Object { $_ }); $old = @(Block-Rows)
    $inPlan = Ord-Set; foreach ($r in $plan) { $f = $r.Split("`t"); $inPlan["$($f[0])`t$($f[1])`t$($f[2])`t$($f[6])"] = 1 }
    $prev = Ord-Set
    $out = New-List; $new = New-List; $back = New-List; $gone = New-List
    foreach ($r in $old) {
        $f = $r.Split("`t"); if ($f.Count -lt 8) { continue }
        $key = "$($f[0])`t$($f[1])`t$($f[2])`t$($f[6])"; if (-not $prev.ContainsKey($key)) { $prev[$key] = $f[7] }
        if ($inPlan.ContainsKey($key)) { continue }
        if (Block-Undo $f[0] $f[1] $f[2] $f[6] $f[7]) { if (Still-There $f[5] $f[2]) { $back.Add((Block-Say $f[0] $f[1] $f[2] $f[5])) } else { $gone.Add((Block-Say $f[0] $f[1] $f[2] $f[5])) } } else { $out.Add($r) }   # (else again next time)
    }
    foreach ($r in $plan) {
        $f = $r.Split("`t"); $key = "$($f[0])`t$($f[1])`t$($f[2])`t$($f[6])"
        if ($prev.ContainsKey($key)) { $v = $prev[$key]; if (-not (Block-Do $f[0] $f[1] $f[2] $f[6] $false)) { continue } }
        else {
            $v = Block-Was $f[0] $f[1] $f[2] $f[6]; if (-not (Block-Do $f[0] $f[1] $f[2] $f[6] $true)) { continue }
            $new.Add((Block-Say $f[0] $f[1] $f[2] $f[5]))
        }
        $out.Add("$r`t$v")
    }
    Ensure-Dir $KitConf
    if ($out.Count -gt 0) { Write-Text $Blocked (($out -join "`n") + "`n") } elseif (Test-Path -LiteralPath $Blocked) { Remove-Item -LiteralPath $Blocked -Force }
    if ($new.Count -gt 0) { Say ("kit：這些不是 kit 放的、也不是公司的，已經讓工具不載入（檔案沒動）：`n" + ($new -join "`n") + "`n要用的話收進 kit：有原本網址的用  kit collect <網址>，沒有的用  kit new skill <名字> --from <資料夾>，再  kit add。被擋下的都列在  kit list --json  的 blocked。") }
    if ($back.Count -gt 0) { Say ("kit：這些現在是 kit 的或公司的，不再擋：`n" + ($back -join "`n")) }
    if ($gone.Count -gt 0) { Say ("kit：這些已經刪掉了，不用再擋：`n" + ($gone -join "`n")) }
}

# ---------- plugins ----------
# (the same as unix/kit's; its comment says more) A plugin (plugins/<name>/ in a source, with .claude-plugin/plugin.json)
# goes to each tool the way the tool installs a plugin, from kit's own marketplace on this machine: $KitConf/plugins holds
# a copy of each wanted plugin as the source has it (never the author's site, so never an update nobody looked at).
# Codex asks once per version to trust a plugin's hooks (/hooks): kit does that itself (Codex's own app-server) only for a
# version signed in the approvals and copied by Codex as kit has it; else kit pending asks you to.
function Kit-PendingAsk([string]$id, [string]$text) { # a kit pending item kept until done (kit pending add --keep), and said
    try {
        Ensure-Dir $PendDir
        $f = Join-Path $PendDir $id; $since = [string]([DateTimeOffset]::UtcNow.ToUnixTimeSeconds()); $old = Pend-Read $id; if ($old) { $since = $old[2] }
        Write-Text "$f.tmp" ("`n`n$((Get-Location).ProviderPath)`n$since`n$text`n$(Proc-Up ([string](Proc-Parent $PID)))`n"); Move-Over "$f.tmp" $f
    } catch { }
    Warn $text
}
function Kit-PendingDone([string]$id) { Remove-Item -LiteralPath (Join-Path $PendDir $id) -Force -ErrorAction SilentlyContinue }
function Plugin-Root { Join-Path $KitConf 'plugins' }
function Plugin-Tools { @(foreach ($t in 'claude', 'codex', 'omp') { if (Has-Command $t) { $t } }) }
function Plugin-Names([string]$d) { # the plugins in a source (folders under plugins/ with .claude-plugin/plugin.json)
    $p = Join-Path $d 'plugins'; if (-not (Test-Path -LiteralPath $p -PathType Container)) { return @() }
    $a = [string[]]@(Get-ChildItem -LiteralPath $p -Directory -Force | Where-Object { Test-Path -LiteralPath (Join-Path $_.FullName '.claude-plugin/plugin.json') -PathType Leaf } | ForEach-Object { $_.Name })
    [Array]::Sort($a, [StringComparer]::Ordinal); $a
}
function Plugin-Market($names) { # kit's marketplace lists them (Claude and omp read .claude-plugin, Codex .agents); $true when written
    $r = Plugin-Root; $c = @(); $a = @()
    foreach ($n in @($names | Where-Object { $_ })) {
        $h = State-Get 'plugin' $n   # (Claude: kit's content hash as the version, so an install again re-records it; as unix/kit's)
        $c += '{"name":"' + $n + '","source":"./' + $n + '"' + $(if ($h) { ',"version":"' + $h + '"' }) + '}'
        $a += '{"name":"' + $n + '","source":{"source":"local","path":"./' + $n + '"},"policy":{"installation":"AVAILABLE","authentication":"ON_INSTALL"},"category":"Productivity"}'
    }
    try {
        Ensure-Dir (Join-Path $r '.claude-plugin'); Ensure-Dir (Join-Path $r '.agents/plugins')
        Write-Text (Join-Path $r '.claude-plugin/marketplace.json') ('{"name":"kit","owner":{"name":"kit"},"plugins":[' + ($c -join ',') + "]}`n")
        Write-Text (Join-Path $r '.agents/plugins/marketplace.json') ('{"name":"kit","interface":{"displayName":"kit"},"plugins":[' + ($a -join ',') + "]}`n")
        $true
    } catch { $false }
}
function Plugin-Run([string]$tool, $a, [switch]$Quiet) { # the tool's own plugin command; its words in $script:PluginSaid; $true when it worked
    $old = $ErrorActionPreference; $ErrorActionPreference = 'Continue'; $ok = $false
    try { $script:PluginSaid = (& $tool @a 2>&1 | ForEach-Object { "$_" }) -join "`n"; $ok = ($LASTEXITCODE -eq 0) }
    catch { $script:PluginSaid = "$_" } finally { $ErrorActionPreference = $old }
    if ($ok) { return $true }
    if (-not $Quiet) { Warn "$tool $($a[0]) $($a[1]) 沒成功：$(@($script:PluginSaid -split "`n" | Where-Object { $_.Trim() } | Select-Object -Last 2) -join ' ')" }
    $false
}
function In-Dir([string]$d, [scriptblock]$b) { Push-Location -LiteralPath $d; try { & $b } finally { Pop-Location } }   # run B in folder D (its programs too)
function Plugin-Install([string]$t, [string]$n, [string]$dir = '') { # install (again) NAME@kit, adding kit's marketplace first; $true when it worked
    # (DIR: only there, with the tool's own folder scope, run in DIR; Claude and omp only)
    $r = Plugin-Root
    switch ($t) {
        'claude' { if (-not ((Plugin-Run claude @('plugin', 'marketplace', 'add', $r, '--scope', 'user')) -and (Plugin-Run claude @('plugin', 'marketplace', 'update', 'kit')))) { return $false }
                   if ($dir) { return In-Dir $dir { if (Plugin-Run claude @('plugin', 'install', "$n@kit", '--scope', 'local')) { try { $null = & claude plugin update "$n@kit" --scope local -y 2>&1 } catch { }; $true } else { $false } } }
                   if (Plugin-Run claude @('plugin', 'install', "$n@kit", '--scope', 'user')) { try { $null = & claude plugin update "$n@kit" --scope user -y 2>&1 } catch { }; return $true }   # (installed already: update records the new version)
                   return $false }
        'codex' { return (Plugin-Run codex @('plugin', 'marketplace', 'add', $r)) -and (Plugin-Run codex @('plugin', 'add', "$n@kit")) -and (Codex-PluginTrust $n) }
        'omp' { if (-not ((Plugin-Run omp @('plugin', 'marketplace', 'update', 'kit') -Quiet) -or (Plugin-Run omp @('plugin', 'marketplace', 'add', $r)))) { return $false }
                if ($dir) { Ensure-Dir (Join-Path $dir '.omp'); return In-Dir $dir { Plugin-Run omp @('plugin', 'install', "$n@kit", '--scope', 'project', '--force') } }
                return Plugin-Run omp @('plugin', 'install', "$n@kit", '--scope', 'user', '--force') }
    }
    $false
}
function Plugin-Uninstall([string]$t, [string]$n, [string]$dir = '') {
    switch ($t) {
        'claude' { if ($dir) { return In-Dir $dir { Plugin-Run claude @('plugin', 'uninstall', "$n@kit", '--scope', 'local') } }; return Plugin-Run claude @('plugin', 'uninstall', "$n@kit", '--scope', 'user') }
        'codex' { return Plugin-Run codex @('plugin', 'remove', "$n@kit") }
        'omp' { if ($dir) { return In-Dir $dir { Plugin-Run omp @('plugin', 'uninstall', "$n@kit", '--scope', 'project') } }; return Plugin-Run omp @('plugin', 'uninstall', "$n@kit", '--scope', 'user') }
    }
    $false
}
function Plugin-Signed([string]$n) { # the source's folder for it is what the signed approvals say (kit approve): this machine's
    # approvals (kit init --approvals), else, on the computer that signs, the approvals and key kit approve remembered (signed by that key)
    $p = Find-Item 'plugin' $n; if (-not $p) { return $false }
    $d = Split-Path -Parent (Split-Path -Parent (Split-Path -Parent (Split-Path -Parent $p)))
    if (M-Approvals) {
        $script:WarnOff = $true; try { $sha = Approved-Sha (Src-Name $d) } finally { $script:WarnOff = $false }
    } else {
        $ad = State-Get 'sign' 'approvals'; $k = State-Get 'sign' 'key'
        if (-not $ad -or -not $k) { return $false }
        $f = Join-Path $ad 'approved.txt'
        if (-not ((Test-Path -LiteralPath $f -PathType Leaf) -and (Test-Path -LiteralPath "$f.sig" -PathType Leaf) -and (Test-Path -LiteralPath "$k.pub" -PathType Leaf))) { return $false }
        $s = [IO.Path]::GetTempFileName(); $ok = $false
        try {
            Write-Text $s ('me namespaces="agentkit" ' + (Read-Text "$k.pub").TrimEnd("`r", "`n") + "`n")
            $ok = (Ssh-Keygen @('-Y', 'verify', '-f', $s, '-I', 'me', '-n', 'agentkit', '-s', "$f.sig") $f)[0] -eq 0
        } catch { } finally { Remove-Item -LiteralPath $s -Force -ErrorAction SilentlyContinue }
        if (-not $ok) { return $false }
        $sha = Appr-Sha (Approvals-Parse $f).lines (Src-Name $d)
    }
    if (-not $sha) { return $false }
    [void](Git-Q -C $d diff --quiet $sha -- "plugins/$n"); if ($LASTEXITCODE -ne 0) { return $false }
    @(Git-Q -C $d status --porcelain -- "plugins/$n" | Where-Object { $_ }).Count -eq 0
}
function Codex-HooksUntrusted([string]$n, [string]$text) { # hooks/list's answer -> "KEY":{"trusted_hash":..} for NAME@kit's untrusted or modified hooks
    $id = '"pluginId":"' + $n + '@kit"'; $out = New-List
    foreach ($line in ($text -split "`n")) {
        $a = $line -split '\{"key":'
        for ($i = 1; $i -lt $a.Count; $i++) {
            $x = $a[$i]
            if (-not $x.Contains($id) -or $x -cnotmatch '"trustStatus":"(untrusted|modified)"') { continue }
            $k = ($x -creplace '^"', '') -creplace '(?s)".*', ''
            $h = ($x -creplace '(?s).*"currentHash":"', '') -creplace '(?s)".*', ''
            $j = $h.IndexOf('/'); if (-not $k -or $j -lt 0) { continue }
            $out.Add('"' + $k + '":{"trusted_hash":"' + $h.Substring(0, $j) + '","trusted_content_hash":"' + $h.Substring($j + 1) + '"}')
        }
    }
    $out.ToArray() -join ','
}
function Codex-TrustAsk([string]$n) { # codex app-server: hooks/list, trust NAME@kit's untrusted hooks (config/batchWrite), hooks/list
    # again -> the last list's answer ('' when Codex did not answer in 30 s)
    $b = App-Bin 'codex'; if (-not $b) { return '' }
    $psi = New-Object Diagnostics.ProcessStartInfo
    $psi.FileName = $b[0]; $a = 'app-server'
    $psi.Arguments = if ($b[1] -eq '') { $a } elseif ($b[1] -eq 'cmd') { '/d /s /c "' + (Ctx-Arg $b[2]) + ' ' + $a + '"' } else { $b[1] + ' ' + (Ctx-Arg $b[2]) + ' ' + $a }
    $psi.UseShellExecute = $false; $psi.CreateNoWindow = $true
    $psi.RedirectStandardInput = $true; $psi.RedirectStandardOutput = $true; $psi.RedirectStandardError = $true
    $psi.StandardOutputEncoding = $Utf8
    $end = [DateTime]::UtcNow.AddSeconds(30); $p = $null; $st = @{ t = $null }; $lines = New-List
    $send = { param($s) $x = $Utf8.GetBytes($s + "`n"); $p.StandardInput.BaseStream.Write($x, 0, $x.Length); $p.StandardInput.BaseStream.Flush() }
    $wait = { param($i) # Codex's answer to request I (a line), '' when none came in time
        $pre = '{"id":' + $i + ','
        foreach ($l in $lines) { if ($l.StartsWith($pre)) { return $l } }
        while ($true) {
            if ($null -eq $st.t) { $st.t = $p.StandardOutput.ReadLineAsync() }
            $left = ($end - [DateTime]::UtcNow).TotalMilliseconds
            if ($left -le 0 -or -not $st.t.Wait([int][Math]::Min($left, 2147483647))) { return '' }
            $l = $st.t.Result; $st.t = $null
            if ($null -eq $l) { return '' }
            $lines.Add($l); if ($l.StartsWith($pre)) { return $l }
        }
    }
    try {
        $p = [Diagnostics.Process]::Start($psi)
        [void]$p.StandardError.ReadToEndAsync()                                   # read, never shown
        & $send ('{"jsonrpc":"2.0","id":1,"method":"initialize","params":{"clientInfo":{"name":"kit","version":' + (Json-S $KitVersion) + '}}}')
        & $send '{"jsonrpc":"2.0","method":"initialized"}'
        $list = '{"jsonrpc":"2.0","id":ID,"method":"hooks/list","params":{"cwds":[' + (Json-S $UserHome) + ']}}'
        & $send $list.Replace('ID', '2')
        $w = & $wait 2; if (-not $w) { return '' }
        $v = Codex-HooksUntrusted $n (($lines.ToArray()) -join "`n"); if (-not $v) { return $w }
        & $send ('{"jsonrpc":"2.0","id":3,"method":"config/batchWrite","params":{"edits":[{"keyPath":"hooks.state","mergeStrategy":"upsert","value":{' + $v + '}}]}}')
        [void](& $wait 3)
        & $send $list.Replace('ID', '4')
        $w4 = & $wait 4; if ($w4) { $w4 } else { $w }
    } catch { '' }
    finally { if ($p) { try { $p.StandardInput.Close() } catch { }; Ctx-Kill $p; try { $p.Dispose() } catch { } } }
}
function Codex-OwnHooks([string]$text) { # hooks/list's answer -> @(listed, untrusted): kit's own hooks in ~/.codex/hooks.json
    # (kit sync --hook, handoff-hook, codex-guard), and how many of them Codex has not trusted yet (new or changed)
    $l = 0; $u = 0
    foreach ($line in ($text -split "`n")) {
        $a = $line -split '\{"key":'
        for ($i = 1; $i -lt $a.Count; $i++) {
            $x = $a[$i]
            if ($x -cnotmatch '"source":"user"' -or $x -cnotmatch '"command":"([^"\\]|\\.)*( sync --hook| handoff-hook| codex-guard)"') { continue }
            $l++; if ($x -cnotmatch '"trustStatus":"trusted"') { $u++ }
        }
    }
    @($l, $u)
}
function Codex-OwnTrust([bool]$changed) { # after kit's hooks in ~/.codex/hooks.json were written ($changed: something new in
    # them) or while kit still waits for you to trust them: Codex trusts them all -> nothing to do; else (new or changed,
    # or Codex did not answer) once: type /hooks in Codex
    $c = Codex-OwnHooks (Codex-TrustAsk '')                                     # no plugin named: only the list
    if ($c[0] -gt 0 -and $c[1] -eq 0) { Kit-PendingDone 'codex-hooks'; State-Set 'told' 'codex-guard' 1; return }
    if (-not $changed) { return }
    # Codex listed them, not trusted yet: look again on the next syncs; it did not (an older Codex, no answer): once
    State-Set 'told' 'codex-guard' $(if ($c[0] -gt 0) { 'ask' } else { 1 })
    Kit-PendingAsk 'codex-hooks' '要你同意：在 Codex 打 /hooks 信任 kit 的 hook（kit sync、context 快滿的提醒、agent 的工具限制）'
}
function Codex-PluginTrust([string]$n) { # after codex plugin add ($script:PluginSaid names Codex's copy): Codex trusts the plugin's
    # hooks only for a version signed in the approvals (Plugin-Signed) that Codex copied as kit has it; else kit pending asks you
    $copy = @(@("$($script:PluginSaid)" -split "`n" | ForEach-Object { $_.TrimEnd("`r") } | Where-Object { $_.StartsWith('Installed plugin root: ') }) | Select-Object -Last 1)
    $copy = if ($copy.Count -gt 0) { $copy[0].Substring(23) } else { '' }
    if (-not (Plugin-Signed $n) -or -not $copy -or -not (Test-Path -LiteralPath $copy -PathType Container) -or (Dir-Hash (Join-Path (Plugin-Root) $n)) -ne (Dir-Hash $copy)) {
        Kit-PendingAsk "codex-hooks-$n" "要你同意：外掛 $n 的 hook 在 Codex 打 /hooks 信任一次（這個版本沒有簽章，kit 不自己信任）"; return $true
    }
    $w = Codex-TrustAsk $n
    if ($w -and -not (Codex-HooksUntrusted $n $w)) { Kit-PendingDone "codex-hooks-$n"; Say "  外掛 $n 的 hook：Codex 已信任（簽過的版本）"; return $true }
    Kit-PendingAsk "codex-hooks-$n" "要你同意：外掛 $n 的 hook 在 Codex 打 /hooks 信任一次（kit 沒辦法讓 Codex 記住）"
    $true
}
function Plugin-Copy([string]$n) { # kit's copy of the source's plugin, copied again when the source's changed; $false: none
    $r = Plugin-Root
    $p = Find-Item 'plugin' $n; if (-not $p) { Warn "plugin $n not found in any source"; return $false }
    $p = Split-Path -Parent (Split-Path -Parent $p); $h = Dir-Hash $p; $dst = Join-Path $r $n
    if ($h -eq (State-Get 'plugin' $n) -and (Test-Path -LiteralPath $dst -PathType Container)) { return $true }
    try { Ensure-Dir $r; Remove-Tree $dst; Copy-Item -LiteralPath $p -Destination $dst -Recurse -Force; Drop-Caches $dst }
    catch { Warn "沒辦法複製外掛 $n 到 $r"; try { Remove-Tree $dst } catch { }; return $false }
    State-Set 'plugin' $n $h; Say "  plugin $n → $r"; $true
}
function Dir-PluginNames { Uniq @(foreach ($d in @(Dirs-Registered)) { if (Test-Path -LiteralPath $d -PathType Container) { Of-Kind @(Dir-Items $d) 'plugin' } }) }
function Plugin-Kits([string]$t) { # the plugins kit installed in TOOL, for the account or a folder (kit add --dir)
    Uniq @(foreach ($r in State-Rows) { $f = $r.Split("`t"); if ($f[0] -ceq "plugin.$t" -or ($f[0].StartsWith('dir:') -and $f[0].EndsWith(":plugin.$t", [StringComparison]::Ordinal))) { $f[1] } })
}
function Sync-Plugins($names) { # wanted plugins -> kit's copies (the folders' too), and each tool installs them
    $names = @($names | Where-Object { $_ }); $r = Plugin-Root; $all = @(Uniq (@($names) + @(Dir-PluginNames)))
    if ($all.Count -eq 0 -and @(State-List 'plugin').Count -eq 0) { return }
    foreach ($n in $all) { if (-not ($null -ne (State-Get 'plugin' $n) -and -not (Takes 'plugin' $n))) { [void](Plugin-Copy $n) } }
    if (-not (Plugin-Market @(State-List 'plugin'))) { Warn "沒辦法寫 kit 的外掛清單（$r）"; return }
    foreach ($t in Plugin-Tools) {
        foreach ($n in @(State-List 'plugin')) {
            if ($names -cnotcontains $n) { continue }
            $h = State-Get 'plugin' $n
            # installed: done, unless Codex still asks to trust its hooks and the version is signed by now
            if ((State-Get "plugin.$t" $n) -eq $h -and -not ($t -eq 'codex' -and (Test-Path -LiteralPath (Join-Path $PendDir "codex-hooks-$n") -PathType Leaf) -and (Plugin-Signed $n))) { continue }
            if (Plugin-Install $t $n) { State-Set "plugin.$t" $n $h; Say "  plugin $n → $t" }
        }
        foreach ($n in @(State-List "plugin.$t")) {
            if ($names -ccontains $n) { continue }
            if (Plugin-Uninstall $t $n) { State-Del "plugin.$t" $n; Say "  removed plugin $n ← $t" }
        }
    }
    # codex plugin puts its tables at the end of config.toml, inside kit's block: out of it now, quietly
    if (Has-Codex) { $q = $script:Quiet; $script:Quiet = $true; try { Codex-Keep $(if (Test-Path -LiteralPath $CodexLast) { Read-Text $CodexLast } else { '' }) } finally { $script:Quiet = $q } }
    foreach ($n in @(State-List 'plugin')) {                 # kit's copy goes once no tool and no folder has it any more
        if ($all -ccontains $n) { continue }
        $any = $false; foreach ($t in 'claude', 'codex', 'omp') { if ($null -ne (State-Get "plugin.$t" $n)) { $any = $true } }
        if (-not $any) { Remove-Tree (Join-Path $r $n); State-Del 'plugin' $n; Kit-PendingDone "codex-hooks-$n" }
    }
    [void](Plugin-Market @(State-List 'plugin'))
}

function Hook-Json([string]$args1 = 'sync --hook', [string]$timeout = '10') { # a hook entry kit adds to settings.json (default: SessionStart's)
    '{"hooks":[{"type":"command","command":' + (Json-Str (Hook-Cmd $args1)) + ',"timeout":' + $timeout + '}]}'
}

# Codex: ~/.codex/hooks.json takes Claude's hook format. kit sync --hook when Codex starts, kit handoff-hook before
# each prompt, kit codex-guard before its shell commands and patches (state: hook.codex). Codex runs a new or changed
# hook only once you trust it: /hooks in Codex.
function Codex-HookJson([string]$e) { # kit's entry for that event
    switch ($e) {
        'SessionStart' { Hook-Json }
        'UserPromptSubmit' { Hook-Json 'handoff-hook' '5' }
        'PreToolUse' { '{"matcher":"Bash|apply_patch",' + (Hook-Json 'codex-guard' '10').Substring(1) }
    }
}
function Codex-Hooks {
    $f = Join-Path $CodexDir 'hooks.json'
    $ops = New-Object System.Collections.Generic.List[object]; $changed = @()
    foreach ($e in 'SessionStart', 'UserPromptSubmit', 'PreToolUse') {
        $hj = Codex-HookJson $e
        $old = State-Get 'hook.codex' $e
        if ($hj -eq $old) { continue }
        if ($old) { $ops.Add(@('rmjson', "hooks.$e", $old)) }
        $ops.Add(@('addjson', "hooks.$e", $hj)); $changed += , @($e, $hj)
    }
    # the team's tools.deny, kept for kit codex-guard (it runs before each shell command: reading the sources' kit.yaml each time is slow)
    $rd = Join-Path $CtxDir 'required-deny.txt'; $want = (@(Required-Deny) -join "`n") + "`n"
    if (-not ((Test-Path -LiteralPath $rd) -and (Read-Text $rd) -eq $want)) { Ensure-Dir $CtxDir; Write-Text $rd $want }
    if ($changed.Count -gt 0) {
        if (-not (Test-Path -LiteralPath $f)) { State-Set 'made' $f 1 }
        Json-Edit $f $ops.ToArray()
        foreach ($c in $changed) { State-Set 'hook.codex' $c[0] $c[1] }
    }
    # Codex runs a new or changed hook only after you trust it (/hooks): ask only when it has not
    if ($changed.Count -gt 0 -or (State-Get 'told' 'codex-guard') -eq 'ask') { Codex-OwnTrust ($changed.Count -gt 0) }
}
# What kit holds back in Codex (the same as unix/kit's codex-guard). Codex hands its PreToolUse hook the shell command
# it is about to run (tool Bash) and its patches (apply_patch: adding a file is Write; changing, moving or deleting one
# is Edit). kit codex-guard says no to what tools.only and tools.deny leave out: the team's, kit run's
# (KIT_CODEX_ONLY, KIT_CODEX_DENY). A command is checked a piece at a time
# (split at && || ; |, new lines, & ( ) and `), each piece from its start. MCP tools: disabled_tools in config.toml.
function Codex-GuardSays([string]$tool, [string]$cmd, $only, $deny) { # why Codex may not ('': it may)
    $ws = " `t`r`n".ToCharArray()
    $o = @(foreach ($x in @($only)) { foreach ($y in ("$x" -split '[,\n]')) { $y = $y.Trim($ws); if ($y) { $y } } })
    $lim = $o.Count -gt 0
    $ds = @(foreach ($x in @($deny)) { foreach ($y in ("$x" -split "`n")) { $y = $y.Trim($ws); if ($y) { $y } } })
    if ($tool -ceq 'apply_patch') {
        $add = $cmd -cmatch '(^|\n)\*\*\* Add File:'; $chg = $cmd -cmatch '(^|\n)\*\*\* (Update|Delete) File:'
        if ($lim -and $add -and $o -cnotcontains 'Write') { return 'kit: this agent does not use Write (tools.only): no new files' }
        if ($lim -and $chg -and $o -cnotcontains 'Edit' -and $o -cnotcontains 'MultiEdit') { return 'kit: this agent does not use Edit (tools.only): no changing files' }
        foreach ($d in $ds) {
            $t = $d -creplace '\(\*?\)$', ''
            if (($add -and $t -ceq 'Write') -or ($chg -and ($t -ceq 'Edit' -or $t -ceq 'MultiEdit'))) { return "kit: $d is not allowed (tools.deny)" }
        }
        return ''
    }
    if ($tool -cne 'Bash') { return '' }
    if ($lim -and $o -cnotcontains 'Bash') { return 'kit: this agent does not use Bash (tools.only)' }
    $pieces = @(foreach ($y in ($cmd -split '&&|\|\||[;|&\n()`]')) { $y.Trim($ws) })
    foreach ($d in $ds) {
        if ($d -ceq 'Bash' -or $d -ceq 'Bash()' -or $d -ceq 'Bash(*)') { return "kit: $d is not allowed (tools.deny)" }
        if ($d -cnotmatch '^Bash\(.+\)$') { continue }
        $spec = $d.Substring(5, $d.Length - 6); $pre = $spec.EndsWith(':*'); if ($pre) { $spec = $spec.Substring(0, $spec.Length - 2) }
        foreach ($p in $pieces) { if (($pre -and $p.StartsWith($spec, [StringComparison]::Ordinal)) -or (-not $pre -and $p -ceq $spec)) { return "kit: $d is not allowed (tools.deny)" } }
    }
    ''
}
function Cmd-CodexGuard { # Codex's PreToolUse hook (~/.codex/hooks.json): what it hands over on stdin
    $in = Read-Stdin; $tool = Str-Of 'tool_name' $in
    if ($tool -cne 'Bash' -and $tool -cne 'apply_patch') { return }
    $j = $null; try { $j = $in | ConvertFrom-Json } catch { return }
    $cmd = "$($j.tool_input.command)"
    $deny = @(); $rd = Join-Path $CtxDir 'required-deny.txt'
    if (Test-Path -LiteralPath $rd) { $deny = @((Read-Text $rd) -split "`r?`n") }
    elseif (Test-Path -LiteralPath $Machine) { try { $deny = @(Required-Deny) } catch { } }
    $why = Codex-GuardSays $tool $cmd @() $deny
    if (-not $why -and ($env:KIT_CODEX_ONLY -or $env:KIT_CODEX_DENY)) { $why = Codex-GuardSays $tool $cmd @("$env:KIT_CODEX_ONLY") @("$env:KIT_CODEX_DENY") }
    if (-not $why) { Task-SendCheck 'deny' $in; return }   # hc send names the card (Codex cannot change the command: refused, told what to write)
    [Console]::Out.Write('{"hookSpecificOutput": {"hookEventName": "PreToolUse", "permissionDecision": "deny", "permissionDecisionReason": ' + (Json-S $why) + "}}`n")
}
function Codex-LimitsWarn($only, $deny) { # what kit codex-guard cannot apply, one line each
    $o = @(foreach ($x in @($only)) { foreach ($y in ("$x" -split ',')) { if ($y) { $y } } })
    if ($o.Count -gt 0) {
        'Codex 的 tools.only 只管得到 shell（Bash）和改檔（Edit、Write）：Codex 其他的內建工具照樣能用'
        if ($o -cnotcontains 'Bash') { 'tools.only 沒有 Bash：Codex 讀檔、找檔也是用 shell，所以在 Codex 裡也不能讀檔' }
    }
    foreach ($n in @($deny)) {
        if (-not $n) { continue }
        if ($n.StartsWith('mcp__') -or $n -ceq 'Bash' -or $n.StartsWith('Bash(') -or $n -cmatch '^(Edit|MultiEdit|Write)(\(\*\))?$') { continue }
        if ($n.Contains('(')) { "Codex 只擋得了 Bash(...) 這種帶內容的規則：tools.deny 的 $n 不套用" } else { "Codex 沒有 kit 擋得到、跟 $n 一樣的工具：tools.deny 的這條不套用" }
    }
}
# omp: kit's hook module (templates/omp-hook.txt, filled in): ~/.omp/agent/hooks/pre/kit.js runs kit sync --hook when a
# session starts and applies the team's tools.deny (required.tools.deny, Claude's spelling); kit run passes one with
# --extension (kit place, gone, put one in <folder>/.omp/hooks/pre/kit.js: kit sync takes it out). Only a file kit
# wrote (its first line) is replaced or removed.
$script:OmpHookHead = "// kit's omp hook: written by kit (agentkit); edits here are overwritten."
$script:OmpTools = @('Read', 'Write', 'Edit', 'MultiEdit', 'NotebookEdit', 'Bash', 'Grep', 'Glob', 'LS', 'Task', 'Agent', 'TodoWrite', 'WebSearch', 'AskUserQuestion')
function Hook-Cmd([string]$args1 = 'sync --hook') {
    $exe = if ($PSVersionTable.PSEdition -eq 'Desktop') { 'powershell' } else { 'pwsh' }
    "$exe -NoProfile -ExecutionPolicy Bypass -File `"$($PSCommandPath.Replace('\', '/'))`" $args1"
}
function Omp-HookJs([string]$sync, $only, $deny, [string]$handoff = '', [string]$send = '') { # the module (SYNC, HANDOFF, SEND: the commands, or ''; ONLY, DENY: names / rules)
    $t = $null
    foreach ($f in @((Join-Path $KitLib 'templates/omp-hook.txt'), (Join-Path (Split-Path -Parent $KitLib) 'templates/omp-hook.txt'))) { if (Test-Path -LiteralPath $f -PathType Leaf) { $t = $f; break } }
    if (-not $t) { return $null }
    $sv = if ($sync) { Json-S $sync } else { 'null' }; $hv = if ($handoff) { Json-S $handoff } else { 'null' }; $dv = if ($send) { Json-S $send } else { 'null' }
    ((Read-Text $t) -replace "`r`n", "`n").TrimEnd("`n").Replace('__SYNC__', $sv).Replace('__HANDOFF__', $hv).Replace('__SEND__', $dv).Replace('__ONLY__', (Json-Arr $only)).Replace('__DENY__', (Json-Arr $deny))
}
function Omp-HookPut([string]$f, [string]$want = '') { # kit's module there (no WANT: kit's taken out); $false when F is your own
    if ((Test-Path -LiteralPath $f -PathType Leaf) -and ((Read-Text $f) -split "`r?`n")[0] -ne $OmpHookHead) { return $false }
    if (-not $want) { if (Test-Path -LiteralPath $f) { Remove-Item -LiteralPath $f -Force }; return $true }
    if ((Test-Path -LiteralPath $f -PathType Leaf) -and (Read-Text $f).TrimEnd("`r", "`n") -eq $want) { return $true }
    try { [void](New-Item -ItemType Directory -Force -Path (Split-Path -Parent $f)); Write-Text $f "$want`n"; return $true } catch { return $true }
}
function Omp-Hook {
    $f = Join-Path $OmpDir 'hooks/pre/kit.js'
    if (Omp-HookPut $f (Omp-HookJs (Hook-Cmd) @() @(Required-Deny) (Hook-Cmd 'handoff-hook') (Hook-Cmd 'task sendcheck --deny'))) { State-Set 'hook.omp' 'kit.js' 1 }
    elseif ($null -eq (State-Get 'told' 'omp-hook')) { Warn "$f 是你自己的檔：kit 不動它，omp 開啟時不會自動 kit sync"; State-Set 'told' 'omp-hook' 1 }
}
function Omp-Compact([string]$compact) { # the team's compact -> omp's compaction.thresholdPercent (written by omp config set /
    # reset, only when it changes), the same as Claude's: a value kit did not write is yours
    $old = State-Get 'compact' 'omp'
    if (-not (Has-Command 'omp')) { return }
    $cur = (@(YGet (Join-Path $OmpDir 'config.yml') 'compaction.thresholdPercent') -join '') -replace "[`"' `r]", ''
    if ($cur -and $cur -ne $old) {
        if ($old) { State-Del 'compact' 'omp' }
        if ($compact -and $cur -ne $compact -and $null -eq (State-Get 'told' 'compact-omp')) { Warn "omp 的 config.yml 已經有自己的 compaction.thresholdPercent（$cur）：kit 不動它（團隊設的是 $compact）"; State-Set 'told' 'compact-omp' 1 }
    } elseif ($compact) {
        if ($cur -ne $compact) { if (Plugin-Run omp @('config', 'set', 'compaction.thresholdPercent', $compact)) { State-Set 'compact' 'omp' $compact } }
    } elseif ($cur) {
        if (Plugin-Run omp @('config', 'reset', 'compaction.thresholdPercent') -Quiet) { State-Del 'compact' 'omp' }
    } elseif ($old) { State-Del 'compact' 'omp' }
}
function Omp-ToolNames($only) { # Claude's tool names -> omp's tools that do the same, comma-separated (one omp has not: dropped)
    $map = @{ Read = @('read'); Write = @('write'); Edit = @('edit', 'ast_edit'); MultiEdit = @('edit', 'ast_edit'); NotebookEdit = @('edit')
        Bash = @('bash', 'eval'); Grep = @('grep', 'ast_grep'); Glob = @('glob', 'find'); LS = @('find', 'glob'); Task = @('task'); Agent = @('task')
        TodoWrite = @('todo'); WebSearch = @('web_search'); AskUserQuestion = @('ask') }
    (Uniq @(foreach ($n in @($only)) { if ($n -and $map.ContainsKey($n)) { $map[$n] } })) -join ','
}
function Omp-LimitsWarn($only, $deny) { # what kit's omp module cannot apply, one line each
    foreach ($n in @($deny)) {
        if (-not $n -or $n.StartsWith('mcp__') -or $n.StartsWith('Bash(')) { continue }
        if ($n.Contains('(')) { "omp 只擋得了 Bash(...) 這種帶內容的規則：tools.deny 的 $n 不套用" }
        elseif ($OmpTools -cnotcontains $n) { "omp 沒有跟 $n 一樣的工具：tools.deny 的這條不套用" }
    }
}

function Statusline-Json { # the statusLine kit puts in settings.json
    $exe = if ($PSVersionTable.PSEdition -eq 'Desktop') { 'powershell' } else { 'pwsh' }
    $cmd = "$exe -NoProfile -ExecutionPolicy Bypass -File `"$($PSCommandPath.Replace('\', '/'))`" statusline"
    '{"type":"command","command":' + (Json-Str $cmd) + ',"padding":0}'
}
function Flat-Json([string]$s) { if ($null -eq $s) { '' } else { $s -replace '[ \t\r\n]', '' } }

function Apply-All {
    $want = Wanted
    $rules = Of-Kind $want 'rule'; $skills = Of-Kind $want 'skill'; $mcps = Of-Kind $want 'mcp'; $plugins = Of-Kind $want 'plugin'

    # Claude: rules as @imports (Codex and omp: AGENTS.md gets the rule text itself), skills, MCP in ~/.claude.json
    Apply-Rules $want
    Sync-Skills (Join-Path $ClaudeDir 'skills') 'skill' $skills
    Sync-McpJson $ClaudeJson 'mcp' $mcps; Mcp-VarsWarn $mcps

    # Codex and omp share ~/.agents/skills
    $codex = Has-Codex; $omp = Has-Omp
    if ($codex -or $omp) { Sync-Skills $AgentsSkills 'skill.agents' $skills }
    if ($omp) {
        Sync-McpJson (Join-Path $OmpDir 'mcp.json') 'mcp.omp' $mcps
    }
    $plan = @(Block-Plan)                                     # what is not kit's or the company's (Codex's skills: in kit's block)
    $compact = Team-Compact
    if ($codex) {
        [void](Codex-Block ((Codex-Mcp-Toml $mcps) + (Codex-Trust) + (Codex-Sandbox) + (Codex-SkillsOff $plan)).TrimEnd("`n"))
        [void](Replace-TopBlock (Join-Path $CodexDir 'config.toml') $TopBegin $TopEnd (Codex-Top $compact))
    }
    if ($codex) { Codex-Hooks }                              # the same two hooks as Claude's, for Codex and omp
    if ($omp) { Omp-Hook; Omp-Compact $compact }
    Sync-Plugins $plugins
    Sync-Blocks $plan

    # tool deny rules and the auto-sync hook -> ~/.claude/settings.json
    # (state.tsv only after settings.json was written)
    $ops = New-Object System.Collections.Generic.List[object]
    # (one you already have is yours: kit does not count it as its own, so never takes it out)
    $deny = Required-Deny; $add = @(); $del = @(); $have = @(Json-Strs (Join-Path $ClaudeDir 'settings.json') 'permissions.deny')
    foreach ($n in $deny) {
        if ($null -ne (State-Get 'deny' $n)) { continue }
        if ($have -ccontains (Json-Str $n)) { continue }
        $ops.Add(@('addstr', 'permissions.deny', $n)); $add += $n; Say "  deny $n"
    }
    foreach ($n in State-List 'deny') {
        if ($deny -contains $n) { continue }
        $ops.Add(@('rmstr', 'permissions.deny', $n)); $del += $n; Say "  removed deny $n"
    }
    # update automatically when Claude starts -> hooks.SessionStart; the context nearly full -> tell the agent to write
    # HANDOFF.md first (hooks.UserPromptSubmit); about to stop with work left on a task it took -> say so, once for each
    # set of what is left (hooks.Stop: kit task stopcheck --hook); hc send to another tab names the card (hooks.PreToolUse
    # on Bash: kit task sendcheck --hook); a sub-agent done -> kit event on subagent-<its id> done (hooks.SubagentStop:
    # kit subagent-hook). Each is replaced when its command changes.
    $hj = Hook-Json; $old = State-Get 'hook' 'SessionStart'
    if ($hj -ne $old) {
        if ($old) { $ops.Add(@('rmjson', 'hooks.SessionStart', $old)) }
        $ops.Add(@('addjson', 'hooks.SessionStart', $hj))
    }
    $hj2 = Hook-Json 'handoff-hook' '5'; $old2 = State-Get 'hook' 'UserPromptSubmit'
    if ($hj2 -ne $old2) {
        if ($old2) { $ops.Add(@('rmjson', 'hooks.UserPromptSubmit', $old2)) }
        $ops.Add(@('addjson', 'hooks.UserPromptSubmit', $hj2))
    }
    $hj3 = Hook-Json 'task stopcheck --hook' '10'; $old3 = State-Get 'hook' 'Stop'
    if ($hj3 -ne $old3) {
        if ($old3) { $ops.Add(@('rmjson', 'hooks.Stop', $old3)) }
        $ops.Add(@('addjson', 'hooks.Stop', $hj3))
    }
    $hj4 = '{"matcher":"Bash",' + (Hook-Json 'task sendcheck --hook' '10').Substring(1); $old4 = State-Get 'hook' 'PreToolUse'
    if ($hj4 -ne $old4) {
        if ($old4) { $ops.Add(@('rmjson', 'hooks.PreToolUse', $old4)) }
        $ops.Add(@('addjson', 'hooks.PreToolUse', $hj4))
    }
    $hj5 = Hook-Json 'subagent-hook' '10'; $old5 = State-Get 'hook' 'SubagentStop'
    if ($hj5 -ne $old5) {
        if ($old5) { $ops.Add(@('rmjson', 'hooks.SubagentStop', $old5)) }
        $ops.Add(@('addjson', 'hooks.SubagentStop', $hj5))
    }
    # Claude's status line: kit statusline keeps the numbers kit context shows (only when there is no status line of
    # your own; kit's is replaced when its command changes). Taken out by you: kit leaves it out (kit sync --force
    # puts it back).
    $sj = Statusline-Json; $sold = State-Get 'statusline' 'claude'; $snew = $false
    $sf = Join-Path $ClaudeDir 'settings.json'
    $scur = if (Test-Path -LiteralPath $sf) { Flat-Json (Json-Get $sf 'statusLine') } else { '' }
    if (-not $scur -and $sold -and -not $script:Force) {
        State-Del 'statusline' 'claude'; State-Set 'told' 'statusline-removed' 1
        Warn '你拿掉了 kit 放的 statusLine：kit 不會再加回來，畫面程式看 Claude 的 context 用量改從對話紀錄估（要加回來：kit sync --force）'
    } elseif (-not $scur -and $null -ne (State-Get 'told' 'statusline-removed') -and -not $script:Force) {
    } elseif (-not $scur -or ($sold -and $scur -eq (Flat-Json $sold))) {
        if (-not $scur -or $sj -ne $sold) { $ops.Add(@('set', 'statusLine', $sj)); $snew = $true }
    } elseif ($null -eq (State-Get 'told' 'statusline')) {
        Warn 'Claude 已經有自己的 statusLine：kit 不動它，畫面程式看 Claude 的 context 用量改從對話紀錄估（只提醒這一次）'; State-Set 'told' 'statusline' 1
    }
    # the team's compact -> env.CLAUDE_AUTOCOMPACT_PCT_OVERRIDE (Claude compacts at that % of the window). A value kit did
    # not write is yours: kit leaves it; kit takes out only its own.
    $cold = State-Get 'compact' 'claude'; $cnew = ''
    $ccur = (Flat-Json (Json-Get $sf 'env.CLAUDE_AUTOCOMPACT_PCT_OVERRIDE')).Replace('"', '')
    if ($ccur -and $ccur -ne $cold) {
        if ($cold) { State-Del 'compact' 'claude' }
        if ($compact -and $ccur -ne $compact -and $null -eq (State-Get 'told' 'compact-claude')) { Warn "Claude 的 settings.json 已經有自己的 CLAUDE_AUTOCOMPACT_PCT_OVERRIDE（$ccur）：kit 不動它（團隊設的是 $compact）"; State-Set 'told' 'compact-claude' 1 }
    } elseif ($compact) {
        if ($ccur -ne $compact) { $ops.Add(@('set', 'env.CLAUDE_AUTOCOMPACT_PCT_OVERRIDE', (Json-Str $compact))); $cnew = $compact }
    } elseif ($ccur) {
        $ops.Add(@('del', 'env.CLAUDE_AUTOCOMPACT_PCT_OVERRIDE')); $cnew = '-'
    } elseif ($cold) { State-Del 'compact' 'claude' }
    if ($ops.Count -gt 0) {
        Json-Edit (Join-Path $ClaudeDir 'settings.json') $ops.ToArray(); Prune-Deny
        if ($cnew -eq '-') { State-Del 'compact' 'claude' } elseif ($cnew) { State-Set 'compact' 'claude' $cnew }
        if ($snew) { State-Set 'statusline' 'claude' $sj; State-Del 'told' 'statusline-removed' }
        foreach ($n in $add) { State-Set 'deny' $n 1 }
        foreach ($n in $del) { State-Del 'deny' $n }
        if ($hj -ne $old) { State-Set 'hook' 'SessionStart' $hj }
        if ($hj2 -ne $old2) { State-Set 'hook' 'UserPromptSubmit' $hj2 }
        if ($hj3 -ne $old3) { State-Set 'hook' 'Stop' $hj3 }
        if ($hj4 -ne $old4) { State-Set 'hook' 'PreToolUse' $hj4 }
        if ($hj5 -ne $old5) { State-Set 'hook' 'SubagentStop' $hj5 }
    }
    Ver-Record                                               # (the folders' too: kit writes them before this)
}

function Replace-TopBlock([string]$f, [string]$begin, [string]$end, [string]$body) { # Replace-Block, but at the top of FILE
    # TOML keys outside any table must come before the tables. Kit's block is followed by one empty line, which goes with it again.
    $exists = Test-Path -LiteralPath $f
    if (-not $exists -and -not $body) { return $true }
    $orig = if ($exists) { Read-Text $f } else { '' }
    $nl = if ($orig.Contains("`r`n")) { "`r`n" } else { "`n" }
    $lines = New-Object System.Collections.Generic.List[string]; $skip = $false; $after = $false
    $endsNl = $true
    if ($orig -ne '') {
        $parts = $orig -split "`n"; if ($orig.EndsWith("`n")) { $parts = $parts[0..($parts.Count - 2)] } else { $endsNl = $false }
        foreach ($l in $parts) {
            $l = $l.TrimEnd("`r")
            if ($l -eq $begin) { $skip = $true; continue }
            if ($l -eq $end) { $skip = $false; $after = $true; continue }
            if ($after) { $after = $false; if ($l -eq '') { continue } }
            if (-not $skip) { $lines.Add($l) }
        }
    }
    if ($skip) { Warn "$f 裡有 kit 的開始標記，但找不到結束標記（$end）：kit 不動這個檔案，請手動修好"; return $false }
    $sb = New-Object System.Text.StringBuilder
    if ($body) {
        if (-not $body.EndsWith("`n")) { $body += "`n" }
        [void]$sb.Append($begin).Append($nl).Append($body.Replace("`r`n", "`n").Replace("`n", $nl)).Append($end).Append($nl)
        if ($lines.Count -gt 0) { [void]$sb.Append($nl) }
    }
    for ($i = 0; $i -lt $lines.Count; $i++) { [void]$sb.Append($lines[$i]); if ($i -lt $lines.Count - 1 -or $endsNl) { [void]$sb.Append($nl) } }
    $new = $sb.ToString()
    if ($exists -and $new -ceq $orig) { return $true }
    if ($new -eq '') { Remove-Item -LiteralPath $f -Force; return $true }
    Ensure-Dir (Split-Path -Parent $f)
    $tmp = Temp-Next $f
    Write-Text $tmp $new
    if ($exists) { Swap-In $tmp $f $false } else { Move-Item -LiteralPath $tmp -Destination $f }
    $true
}

# ---------- a folder's own (kit add --dir) ----------
# Only agents started in that folder (or below it) get these; the account and other folders do not.
# The folder's .agentkit lists them; kit puts them where each tool looks in a project:
#   Claude: CLAUDE.md, .claude/skills, .mcp.json (+ .claude/settings.local.json so it does not ask each time)
#   Codex:  AGENTS.md, .agents/skills, .codex/config.toml (Codex reads it only in a trusted folder: kit trusts it)
#   omp:    reads Claude's and Codex's; its MCP only from the account (kit does not turn on omp's project MCP)
function Home-Real { if (Test-Path -LiteralPath $UserHome -PathType Container) { Real-Dir $UserHome } else { $UserHome } }
function Is-RootDir([string]$d) { $p = Split-Path -Parent $d; -not $p -or $p -eq $d }
function Dir-WhyNot([string]$d) { # why D cannot have its own ('' when it can)
    $h = Home-Real; $sep = [IO.Path]::DirectorySeparatorChar
    if ((Is-RootDir $d) -or $d -eq $h) { return '這是家目錄（或根目錄）：放在這裡等於整個帳號，請用「加到整個帳號」，或換一個資料夾' }
    if ($h.StartsWith($d.TrimEnd('\', '/') + $sep, [StringComparison]::OrdinalIgnoreCase)) { return '家目錄在這個資料夾裡面：放在這裡等於整個帳號，請換一個資料夾' }
    ''
}
function Dir-Root([string]$d) { # the folder kit uses for D: the nearest one at or above it with .agentkit, else D
    $d = Real-Dir $d; $h = Home-Real; $a = $d
    while ($a -and -not (Is-RootDir $a) -and $a -ne $h) {
        if (Test-Path -LiteralPath (Join-Path $a $DirFile) -PathType Leaf) { return $a }
        $a = Split-Path -Parent $a
    }
    $d
}
# kit place (gone in 0.18.0) left folders whose .agentkit says agent:NAME and tool:TOOL, has not:kind:name for the agent's
# you took out, and a copy of the agent file in $KitConf/placed/. Dir-Unplace turns one into a plain folder: what it had
# (the agent's rules, skills and MCP less the ones taken out, and what you added) becomes its own; the agent's prompt and
# tool limits go. (unix/kit does the same.) shortcut: the helpers down to Dir-Mark are only for that, drop them once no
# machine has such a folder.
function Dir-Lines([string]$d) {
    $f = Join-Path $d $DirFile
    if (-not (Test-Path -LiteralPath $f -PathType Leaf)) { return @() }
    Uniq @(foreach ($l in (Read-Text $f) -split "`n") { $l = $l.TrimEnd("`r"); if ($l -cmatch '^(not:)?(rule|skill|mcp|plugin):[^ ]+$') { $l } })
}
function Dir-Own([string]$d) { @(Dir-Lines $d | Where-Object { -not $_.StartsWith('not:') }) }                     # what you added
function Dir-Nots([string]$d) { @(foreach ($l in @(Dir-Lines $d)) { if ($l.StartsWith('not:')) { $l.Substring(4) } }) }   # the agent's you took out
function Placed-Copy([string]$d) { Join-Path (Join-Path $KitConf 'placed') ((Text-Hash $d) + '.md') }
function Placed-File([string]$d) { # @(FILE, 0): the agent file of a placed folder; @(FILE, 2): kit's copy (the agent cannot be read now); $null: none
    $a = Dir-Mark $d 'agent'; if (-not $a) { return $null }
    $f = Find-Item 'agent' $a
    if ($f) { $ok = $true; try { [void](Yaml-Lines $f -Frontmatter) } catch { $ok = $false }; if ($ok) { return , @($f, 0) } }
    $c = Placed-Copy $d; if (Test-Path -LiteralPath $c -PathType Leaf) { return , @($c, 2) }
    $null
}
function Agent-Items([string]$f) { # the agent's rules, skills, MCP and plugins that a source has, kind:name
    $fm = @(); try { $fm = @(Yaml-Lines $f -Frontmatter) } catch { }
    @(foreach ($kk in @(@('rule', 'rules'), @('skill', 'skills'), @('mcp', 'mcp'), @('plugin', 'plugins'))) { foreach ($n in @(YGet-From $fm $kk[1])) { if ($n -and (Find-Item $kk[0] $n)) { "$($kk[0]):$n" } } })
}
function Dir-AgentItems([string]$d) { $p = Placed-File $d; if ($null -eq $p) { @() } else { @(Agent-Items $p[0]) } }
function Dir-Items([string]$d) { # what the folder has: the placed agent's (less the ones you took out), then what you added
    $nots = @(Dir-Nots $d)
    Uniq (@(Dir-AgentItems $d | Where-Object { $nots -cnotcontains $_ }) + @(Dir-Own $d))
}
function Dir-Marks([string]$d) { # kit place's lines (agent:NAME, tool:TOOL)
    $f = Join-Path $d $DirFile
    if (-not (Test-Path -LiteralPath $f -PathType Leaf)) { return @() }
    @(foreach ($l in (Read-Text $f) -split "`n") { $l = $l.TrimEnd("`r"); if ($l -match '^(agent|tool):[^ ]+$') { $l } })
}
function Dir-Mark([string]$d, [string]$k) { foreach ($l in @(Dir-Marks $d)) { if ($l.StartsWith("${k}:")) { return $l.Substring($k.Length + 1) } }; '' }   # the agent kit place put there, its tool
function Dir-Unplace([string]$d) { # a folder kit place made becomes a plain one (kit sync, kit add|rm --dir)
    $a = Dir-Mark $d 'agent'; if (-not $a) { return }
    Dir-Write $d @(Dir-Items $d); $c = Placed-Copy $d; if (Test-Path -LiteralPath $c) { Remove-Item -LiteralPath $c -Force }; State-Del 'told' "placed:$d"
    Say "kit：$d 不再是 agent ${a}（kit place 拿掉了）：它的規則、技能、MCP 留著，是這個資料夾自己的；要開 ${a}：kit open <工具> --agent $a"
}
function Dir-Kind([string]$d, [string]$k) { "dir:${d}:$k" }   # state.tsv kind for a folder's own (kit keeps it with the rest)
function Dirs-Registered { if (Test-Path -LiteralPath $DirsList) { Uniq @((Read-Text $DirsList) -split "`n" | ForEach-Object { $_.TrimEnd("`r") } | Where-Object { $_ }) } else { @() } }
function Dirs-With([string]$i) { @(Dirs-Registered | Where-Object { (Test-Path -LiteralPath $_ -PathType Container) -and (@(Dir-Items $_) -contains $i) }) }   # the folders whose list has KIND:NAME
function Dirs-Set([string]$d, [string]$how) { # the list of folders kit has to keep up to date
    $rows = @(Dirs-Registered | Where-Object { $_ -ne $d }); if ($how -eq 'add') { $rows += $d }
    if ($rows.Count -eq 0) { if (Test-Path -LiteralPath $DirsList) { Remove-Item -LiteralPath $DirsList -Force }; return }
    Ensure-Dir $KitConf; $t = Temp-Next $DirsList
    Write-Text $t (($rows | ForEach-Object { "$_`n" }) -join ''); Swap-In $t $DirsList $false
}
function Dir-Write([string]$d, $items) { # the folder's .agentkit (gone when nothing is left)
    $f = Join-Path $d $DirFile; $items = @($items | Where-Object { $_ })
    if ($items.Count -eq 0) { if (Test-Path -LiteralPath $f) { Remove-Item -LiteralPath $f -Force }; return }
    $t = "# kit：這個資料夾自己的規則、skill、MCP、外掛。只有在這裡（含子資料夾）開的 agent 會讀到，整個帳號和別的資料夾不受影響。`n"
    $t += "# 用  kit add --dir <資料夾> 種類 名字  /  kit rm --dir …  改。`n"
    Write-Text $f ($t + (($items | ForEach-Object { "$_`n" }) -join ''))
}
function Drop-Made([string]$f) { # a JSON file kit made that is empty again goes away
    if ($null -eq (State-Get 'made' $f)) { return }
    if ((Test-Path -LiteralPath $f) -and ((Read-Text $f) -replace '\s', '') -eq '{}') {
        Remove-Item -LiteralPath $f -Force
        if (Test-Path -LiteralPath "$f.kit-backup") { Remove-Item -LiteralPath "$f.kit-backup" -Force }
    }
    if (-not (Test-Path -LiteralPath $f)) { State-Del 'made' $f }
}
function Dir-ClaudeAllow([string]$dir, $names) { # MCP names -> .claude/settings.local.json enabledMcpjsonServers
    # (one turned off in Claude's /mcp is in disabledMcpjsonServers, which wins: kit takes it out of there, says so)
    $f = Join-Path (Join-Path $dir '.claude') 'settings.local.json'
    $km = Dir-Kind $dir 'mcp'; $ka = Dir-Kind $dir 'allow'; $off = @(Json-Strs $f 'disabledMcpjsonServers')
    $names = @($names | Where-Object { $_ }); $ops = New-Object System.Collections.Generic.List[object]; $add = @(); $del = @(); $on = @()
    foreach ($n in $names) {
        if ($null -eq (State-Get $km $n)) { continue }       # only the servers kit put in .mcp.json
        if ($off -ccontains (Json-Str $n)) { $ops.Add(@('rmstr', 'disabledMcpjsonServers', $n)); $on += $n }
        if ($null -ne (State-Get $ka $n)) { continue }
        $ops.Add(@('addstr', 'enabledMcpjsonServers', $n)); $add += $n
    }
    foreach ($n in State-List $ka) {
        if ($names -contains $n -and $null -ne (State-Get $km $n)) { continue }
        $ops.Add(@('rmstr', 'enabledMcpjsonServers', $n)); $del += $n
    }
    if ($ops.Count -gt 0) {
        if (-not (Test-Path -LiteralPath $f)) { State-Set 'made' $f 1 }
        Json-Edit $f $ops.ToArray(); Prune-Empty $f @('enabledMcpjsonServers', 'disabledMcpjsonServers')
        foreach ($n in $add) { State-Set $ka $n 1 }
        foreach ($n in $del) { State-Del $ka $n }
        foreach ($n in $on) { Say "  $dir 的 Claude 設定把 MCP $n 關掉了，kit 已經重新打開（這個資料夾要用它）" }
    }
    Drop-Made $f
}
function Dir-ClaudeDeny([string]$dir, $names) { # deny rules -> .claude/settings.local.json permissions.deny
    # (one the file already has is yours: kit does not count it as its own, so never takes it out)
    $f = Join-Path (Join-Path $dir '.claude') 'settings.local.json'
    $kd = Dir-Kind $dir 'deny'; $have = @(Json-Strs $f 'permissions.deny')
    $names = @($names | Where-Object { $_ }); $ops = New-Object System.Collections.Generic.List[object]; $add = @(); $del = @()
    foreach ($n in $names) {
        if ($null -ne (State-Get $kd $n)) { continue }
        if ($have -ccontains (Json-Str $n)) { continue }
        $ops.Add(@('addstr', 'permissions.deny', $n)); $add += $n
    }
    foreach ($n in State-List $kd) {
        if ($names -ccontains $n) { continue }
        $ops.Add(@('rmstr', 'permissions.deny', $n)); $del += $n
    }
    if ($ops.Count -gt 0) {
        if (-not (Test-Path -LiteralPath $f)) { State-Set 'made' $f 1 }
        Json-Edit $f $ops.ToArray(); Prune-Empty $f @('permissions.deny', 'permissions')
        if ($null -ne (State-Get 'made' $f) -and (Test-Path -LiteralPath "$f.kit-backup")) { Remove-Item -LiteralPath "$f.kit-backup" -Force }   # kit made the file: nothing of yours to keep
        foreach ($n in $add) { State-Set $kd $n 1 }
        foreach ($n in $del) { State-Del $kd $n }
    }
    Drop-Made $f
}
function Dir-ClaudeTrust([string]$dir) { # the folder trusted in ~/.claude.json while kit has MCP allowed in it
    # (Claude counts the enabledMcpjsonServers in a folder's .claude/settings.local.json only when ~/.claude.json trusts
    # that very folder, projects[DIR].hasTrustDialogAccepted; trusting a folder above it is not enough outside git, and
    # then Claude asks about the MCP at every start. Codex: Codex-Trust.) kit keeps what was there before (false, or
    # none) and puts it back when the folder has no MCP of kit's any more. No ~/.claude.json yet: the next kit sync.
    # Claude names a folder with / (C:/Users/...).
    $k = [string][char]0x1C; $kt = Dir-Kind $dir 'trust'; $was = State-Get $kt 'claude'; $p = "projects$k$($dir.Replace('\', '/'))"
    if (-not (Test-Path -LiteralPath $ClaudeJson -PathType Leaf)) { return }
    if (@(State-List (Dir-Kind $dir 'allow')).Count -gt 0) {
        $v = Json-Get $ClaudeJson "$p${k}hasTrustDialogAccepted" $k
        if ($v -cne 'true') {
            Json-Edit $ClaudeJson @(, @('set', "$p${k}hasTrustDialogAccepted", 'true')) $k
            if ($null -eq $was) { State-Set $kt 'claude' $(if ($null -eq $v) { 'none' } else { $v }) }
            Say "  $($dir)：Claude 信任這個資料夾了（kit 放的 MCP 開 Claude 就用，不會再問）"
        }
    } elseif ($null -ne $was) {
        $op = if ($was -ceq 'none') { @('del', "$p${k}hasTrustDialogAccepted") } else { @('set', "$p${k}hasTrustDialogAccepted", $was) }
        Json-Edit $ClaudeJson @(, $op) $k
        if ((Json-Get $ClaudeJson $p $k) -ceq '{}') {   # an entry only kit made
            Json-Edit $ClaudeJson @(, @('del', $p)) $k; Prune-Empty $ClaudeJson @('projects')
        }
        State-Del $kt 'claude'
    }
}
# A folder's plugins (kit add --dir D plugin N): each tool's own folder scope, run in D. Codex has none (only the account).
# As unix/kit's dir_plugins: Claude --scope local (.claude/settings.local.json of Claude's project: the git repo's top, else
# D), omp --scope project with a D/.omp (D/.omp/plugins/). That file tracked by git: kit leaves the tool out there.
function Dir-PluginFile([string]$t, [string]$d) {
    if ($t -eq 'claude') {
        $top = "$(Git-Q -C $d rev-parse --show-toplevel)".Trim(); if ($LASTEXITCODE -ne 0 -or -not $top) { $top = $d }
        return Join-Path (Join-Path $top '.claude') 'settings.local.json'
    }
    Join-Path (Join-Path (Join-Path $d '.omp') 'plugins') 'installed_plugins.json'
}
function Dir-Plugins([string]$dir) { # the folder's plugins installed (again when kit's copy changed) or taken out, Claude and omp
    $names = @(Of-Kind @(Dir-Items $dir) 'plugin')
    foreach ($n in $names) { if (-not ($null -ne (State-Get 'plugin' $n) -and -not (Takes 'plugin' $n))) { [void](Plugin-Copy $n) } }
    if ($names.Count -gt 0 -and -not (Plugin-Market @(State-List 'plugin'))) { Warn "沒辦法寫 kit 的外掛清單（$(Plugin-Root)）"; return }
    foreach ($t in 'claude', 'omp') {
        $k = Dir-Kind $dir "plugin.$t"
        if (($names.Count -eq 0 -and @(State-List $k).Count -eq 0) -or -not (Has-Command $t)) { continue }
        $f = Dir-PluginFile $t $dir; $top = Split-Path -Parent (Split-Path -Parent $f)
        $tracked = $(if ($t -eq 'omp') { Split-Path -Parent $f } else { $f })
        foreach ($n in $names) {
            $h = State-Get 'plugin' $n; if (-not $h -or (State-Get $k $n) -eq $h) { continue }
            if ("$(Git-Q -C $dir ls-files -- $tracked)".Trim()) {
                if ($null -eq (State-Get 'told' "plugin:${t}:$dir")) { Warn "${dir}：$t 的外掛設定（${f}）git 有記錄，kit 不改它：在這裡開的 $t 沒有外掛 $n"; State-Set 'told' "plugin:${t}:$dir" 1 }
                continue
            }
            if (-not (Test-Path -LiteralPath $f) -and @(State-List $k).Count -eq 0) { State-Set 'made' $f 1 }
            if (-not (Plugin-Install $t $n $dir)) { continue }
            State-Set $k $n $h
            if ($t -eq 'claude' -and $top -ne $dir) { Say "  plugin $n → claude（整個 git repo ${top}：Claude 的資料夾範圍就是整個 repo）" }
            else { Say "  plugin $n → ${t}（只有 ${dir}）" }
        }
        foreach ($n in @(State-List $k)) {
            if ($names -ccontains $n) { continue }
            if (Plugin-Uninstall $t $n $dir) { State-Del $k $n; Say "  removed plugin $n ← ${t}（${dir}）" }
        }
        if (@(State-List $k).Count -gt 0 -or $null -eq (State-Get 'made' $f)) { continue }
        if ($t -eq 'claude') { Prune-Empty $f @('enabledPlugins'); if (Test-Path -LiteralPath "$f.kit-backup") { Remove-Item -LiteralPath "$f.kit-backup" -Force }; Drop-Made $f
                              $cd = Split-Path -Parent $f; if ((Test-Path -LiteralPath $cd -PathType Container) -and -not (Get-ChildItem -LiteralPath $cd -Force | Select-Object -First 1)) { Remove-Item -LiteralPath $cd -Force } }
        elseif (@(Json-Keys $f @('plugins')).Count -eq 0) { Remove-Tree (Split-Path -Parent $f); State-Del 'made' $f }
    }
}
function Apply-Dir([string]$dir) { # the folder's .agentkit -> the tools' files in it
    Dir-Unplace $dir
    $want = @(Dir-Items $dir)
    $rules = Of-Kind $want 'rule'; $skills = Of-Kind $want 'skill'; $mcps = Of-Kind $want 'mcp'
    $mj = Join-Path $dir '.mcp.json'
    Set-Rules (Join-Path $dir 'CLAUDE.md') $rules 'import' ''
    Sync-Skills (Join-Path (Join-Path $dir '.claude') 'skills') (Dir-Kind $dir 'skill') $skills
    if (-not (Test-Path -LiteralPath $mj) -and @($mcps).Count -gt 0) { State-Set 'made' $mj 1 }
    Sync-McpJson $mj (Dir-Kind $dir 'mcp') $mcps; Mcp-VarsWarn $mcps
    Drop-Made $mj
    Dir-ClaudeAllow $dir $mcps
    Dir-ClaudeTrust $dir
    Dir-ClaudeDeny $dir @()                                    # the tool limits kit place put there go
    Dir-Plugins $dir
    # kit's backups of the user's own files go when kit has nothing left in them
    if (@(State-List (Dir-Kind $dir 'mcp')).Count -eq 0 -and (Test-Path -LiteralPath "$mj.kit-backup")) { Remove-Item -LiteralPath "$mj.kit-backup" -Force }
    $sl = Join-Path (Join-Path $dir '.claude') 'settings.local.json.kit-backup'
    if (@(State-List (Dir-Kind $dir 'allow')).Count -eq 0 -and @(State-List (Dir-Kind $dir 'deny')).Count -eq 0 -and (Test-Path -LiteralPath $sl)) { Remove-Item -LiteralPath $sl -Force }
    $am = Join-Path $dir 'AGENTS.md'
    if ((Has-Codex) -or (Has-Omp) -or @(State-List (Dir-Kind $dir 'skill.agents')).Count -gt 0) {
        Set-Rules $am $rules 'inline' ''
        Sync-Skills (Join-Path (Join-Path $dir '.agents') 'skills') (Dir-Kind $dir 'skill.agents') $skills
    } elseif ((Test-Path -LiteralPath $am -PathType Leaf) -and @((Read-Text $am) -split "`n" | Where-Object { $_.TrimEnd("`r") -eq $BeginMark }).Count -gt 0) {
        Set-Rules $am $rules 'inline' ''                       # kit wrote it before (kit place --tool codex did): keep it up to date
    }
    $ct = Join-Path (Join-Path $dir '.codex') 'config.toml'
    if ((Has-Codex) -or (Test-Path -LiteralPath $ct)) { [void](Replace-Block $ct $TomlBegin $TomlEnd (Codex-Mcp-Toml $mcps $ct).TrimEnd("`n")) }
    [void](Omp-HookPut (Join-Path $dir '.omp/hooks/pre/kit.js'))   # the tool limits kit place put there go
    foreach ($x in @('.claude/skills', '.agents/skills', '.claude', '.agents', '.codex', '.omp/hooks/pre', '.omp/hooks', '.omp')) {
        $p = Join-Path $dir $x
        if ((Test-Path -LiteralPath $p -PathType Container) -and -not (Get-ChildItem -LiteralPath $p -Force | Select-Object -First 1)) { Remove-Item -LiteralPath $p -Force }
    }
}
function Apply-Dirs { # kit sync: every folder with its own; a folder that is gone (or has no .agentkit any more) leaves the list
    foreach ($d in @(Dirs-Registered)) {
        if (Test-Path -LiteralPath $d -PathType Container) { Apply-Dir $d }
        if (@(Dir-Items $d).Count -eq 0) { Dirs-Set $d 'rm' }
    }
}
function Codex-Trust { # [projects."DIR"] trust for each folder with its own MCP (Codex reads a folder's config.toml only then)
    $user = @(Toml-User (Join-Path $CodexDir 'config.toml')); $out = ''
    foreach ($d in @(Dirs-Registered)) {
        if (-not (@(Dir-Items $d) | Where-Object { $_.StartsWith('mcp:') })) { continue }
        $head = "[projects.$(Json-Str $d)]"
        if (@($user | Where-Object { $_.Contains($head) }).Count -gt 0) { continue }
        $out += "$head`ntrust_level = `"trusted`"`n`n"
    }
    $out
}
function Codex-Keep([string]$new) { # tables Codex itself put in kit's block (it adds new ones at the end of the file, which
    # is inside the block, e.g. [projects."DIR"] when you trust a folder) moved out of it, so kit's rewrite keeps them.
    # Kit's own: what kit last wrote there ($CodexLast); before kit kept that, only [projects."…"] counted as Codex's.
    # A table kit is about to write itself stays kit's (never two of one table).
    $f = Join-Path $CodexDir 'config.toml'
    if (-not (Test-Path -LiteralPath $f)) { return }
    $orig = Read-Text $f
    $parts = $orig -split "`n"; if ($orig.EndsWith("`n")) { $parts = $parts[0..($parts.Count - 2)] }
    if (-not (@($parts | ForEach-Object { $_.TrimEnd("`r") }) -contains $TomlBegin)) { return }
    $has = Test-Path -LiteralPath $CodexLast
    $old = @{}; if ($has) { foreach ($l in (Read-Text $CodexLast) -split "`n") { $l = $l.TrimEnd("`r"); if ($l.StartsWith('[')) { $old[$l] = 1 } } }
    $nw = @{}; foreach ($l in $new -split "`n") { if ($l.StartsWith('[')) { $nw[$l] = 1 } }
    $pre = New-Object System.Collections.Generic.List[string]; $blk = New-Object System.Collections.Generic.List[string]
    $aft = New-Object System.Collections.Generic.List[string]; $mv = New-Object System.Collections.Generic.List[string]
    $inb = $false; $keep = $false; $seen = $false
    foreach ($raw in $parts) {
        $l = $raw.TrimEnd("`r")
        if ($l -eq $TomlBegin) { $inb = $true; $keep = $false; $seen = $true; $blk.Add($raw); continue }
        if ($l -eq $TomlEnd) { $inb = $false; $blk.Add($raw); continue }
        if ($inb) {
            if ($l.StartsWith('[')) { $keep = -not ($nw.ContainsKey($l) -or $(if ($has) { $old.ContainsKey($l) } else { -not $l.StartsWith('[projects.') })) }
            if ($keep) { $mv.Add($raw) } else { $blk.Add($raw) }
            continue
        }
        if ($seen) { $aft.Add($raw) } else { $pre.Add($raw) }
    }
    if ($mv.Count -eq 0) { return }
    while ($pre.Count -gt 0 -and $pre[$pre.Count - 1].TrimEnd("`r") -eq '') { $pre.RemoveAt($pre.Count - 1) }
    while ($mv.Count -gt 0 -and $mv[$mv.Count - 1].TrimEnd("`r") -eq '') { $mv.RemoveAt($mv.Count - 1) }
    $sb = New-Object System.Text.StringBuilder
    foreach ($l in $pre) { [void]$sb.Append($l).Append("`n") }
    if ($pre.Count -gt 0) { [void]$sb.Append("`n") }
    foreach ($l in $mv) { [void]$sb.Append($l).Append("`n") }
    [void]$sb.Append("`n")
    foreach ($l in $blk) { [void]$sb.Append($l).Append("`n") }
    foreach ($l in $aft) { [void]$sb.Append($l).Append("`n") }
    $tmp = Temp-Next $f
    Write-Text $tmp $sb.ToString()
    Swap-In $tmp $f $false
    Say "kit：Codex 自己加在 kit 那段裡的設定（例如信任資料夾）搬到那段外面了，kit 更新時不會再洗掉"
}
function Codex-Block([string]$new) { # kit's block in Codex's config.toml, keeping what Codex added there; remembers what kit wrote
    Codex-Keep $new
    if (-not (Replace-Block (Join-Path $CodexDir 'config.toml') $TomlBegin $TomlEnd $new)) { return $false }
    if ($new) { Ensure-Dir $KitConf; Write-Text $CodexLast ($new.TrimEnd("`n") + "`n") }
    elseif (Test-Path -LiteralPath $CodexLast) { Remove-Item -LiteralPath $CodexLast -Force }
    $true
}
function Codex-Sandbox { # [sandbox_workspace_write] writable_roots = kit's notes folder: kit note also works in Codex's sandbox
    if (@(Toml-User (Join-Path $CodexDir 'config.toml') | Where-Object { $_ -match '^\s*(\[sandbox_workspace_write\]|sandbox_workspace_write\.)' }).Count -gt 0) {
        if ($null -eq (State-Get 'told' 'codex-sandbox')) { Warn "Codex 的 config.toml 已經有自己的 sandbox_workspace_write：要讓 Codex 在沙箱裡也能 kit note，請在 writable_roots 加上 `"$NoteDir`""; State-Set 'told' 'codex-sandbox' 1 }
        return ''
    }
    Ensure-Dir $NoteDir
    "[sandbox_workspace_write]`nwritable_roots = [$(Json-Str $NoteDir)]`n`n"
}
function Codex-Top([string]$compact) { # Codex's top-level keys kit writes
    $t = Codex-Markers
    # the team's compact: Codex compacts when a turn ends with the context past COMPACT% of the window (Codex has no
    # percent for mid-turn: model_auto_compact_token_limit is tokens, one model's)
    if (-not $compact) { return $t }
    if (@(Toml-User (Join-Path $CodexDir 'config.toml') | Where-Object { $_ -match '^\s*model_post_turn_compact_threshold_percent\s*=' }).Count -gt 0) {
        if ($null -eq (State-Get 'told' 'compact-codex')) { Warn "Codex 的 config.toml 已經有自己的 model_post_turn_compact_threshold_percent：kit 不動它（團隊設的是 $compact）"; State-Set 'told' 'compact-codex' 1 }
        return $t
    }
    $t + "model_post_turn_compact_threshold_percent = $compact`n"
}
function Codex-Markers { # project_root_markers with .agentkit, so Codex started in a sub-folder still finds the folder's own
    if (@(Dirs-Registered).Count -eq 0) { return '' }
    if (@(Toml-User (Join-Path $CodexDir 'config.toml') | Where-Object { $_ -match '^\s*project_root_markers\s*=' }).Count -gt 0) {
        if ($null -eq (State-Get 'told' 'codex-markers')) { Warn 'Codex 的 config.toml 已經有自己的 project_root_markers：請自己加上 ".agentkit"，不然在子資料夾開 Codex 讀不到資料夾自己的'; State-Set 'told' 'codex-markers' 1 }
        return ''
    }
    "project_root_markers = [`".git`", `"$DirFile`"]`n"
}
function Dir-AddRm([string]$verb, [string]$dir, [string]$k, [string]$n) { # only that folder (and below it) gets it, or no longer
    $i = "${k}:$n"
    if (-not (Test-Path -LiteralPath $dir -PathType Container)) { Die "找不到資料夾 $dir" }
    $root = Dir-Root $dir
    $why = Dir-WhyNot $root; if ($why) { Die "${root}：$why" }
    Dir-Unplace $root; $items = @(Dir-Items $root)
    if ($verb -eq 'add') {
        if (-not (Find-Item $k $n)) { Die "找不到 ${i}（打 kit list 看有哪些）" }
        if ($items -ccontains $i) { Say "kit：$root 已經有 $i"; return }
        $items += $i
    } else {
        if ($items -cnotcontains $i) { Die "$root 沒有加 ${i}（這個資料夾自己加的才拿得掉）" }
        $items = @($items | Where-Object { $_ -cne $i })
    }
    Dir-Write $root $items
    if ($items.Count -gt 0) { Dirs-Set $root 'add' } else { Dirs-Set $root 'rm' }
    Apply-Dir $root
    # Codex: the folder's trust and the root marker; a plugin: kit's copy and what is blocked (a folder's plugin is kit's)
    if ((Has-Codex) -or $k -eq 'plugin') { Apply-All } else { Ver-Record }
    if ($verb -eq 'add') { Say "kit：$i 加到 ${root}（只有在這裡和子資料夾開的 agent 讀得到，開新的才會讀到）"
        if ($k -eq 'plugin') { Say "     Codex 只能整個帳號裝：在這裡開的 Codex 沒有外掛 ${n}（Codex 也要的話：kit add plugin ${n}，整個帳號都有）" } }
    else { Say "kit：$i 從 $root 拿掉了" }
}

# ---------- the programs a skill needs (node, python, ...) and how to install them ----------
# A recipe is kit's own tools/<name>.yaml (node, python, git: a source cannot replace these) or tools/<name>.yaml in a
# source, for other programs. It names the program (bin) and, per system, "manager package" pairs; kit tries them in
# order, the ones this machine can use. The command itself is always kit's own: a recipe can only pick a manager kit
# knows (brew, apt as root, winget, scoop, pip) and a plain package name (no path, file, tap, URL or option).
# Only programs with a recipe are looked at (their --version run, at most 4 KB of it, for a few seconds).
function Tool-Os { if ($OnWindows) { 'windows' } elseif ((Test-Path variable:IsMacOS) -and $IsMacOS) { 'mac' } else { 'linux' } }
function Tool-OkName([string]$n) { $n -cmatch '^[a-z0-9][a-z0-9-]*$' }
function Bin-Ok([string]$b) { $b -cmatch '^[A-Za-z0-9][A-Za-z0-9._+-]*$' }   # a program name, never a path
function Pkg-Ok([string]$m, [string]$p) { # a plain package name for that manager
    # (brew: no tap/formula path, so node@20 but not user/tap/node; scoop: name or main|extras|versions/name)
    if ($m -eq 'scoop' -and $p -cmatch '^(main|extras|versions)/') { $p = $p.Substring($p.IndexOf('/') + 1) }
    if ($m -eq 'brew') { return $p -cmatch '^[A-Za-z0-9][A-Za-z0-9@._+-]*$' }
    $p -cmatch '^[A-Za-z0-9][A-Za-z0-9._+-]*$'
}
$script:Clt = $null
function Clt-Stub([string]$p) { # a Mac without the Command Line Tools, where /usr/bin/git and python3 only open an install window
    if ((Tool-Os) -ne 'mac' -or ($p -cne '/usr/bin/git' -and $p -cne '/usr/bin/python3')) { return $false }
    if ($null -eq $script:Clt) { $script:Clt = $false; try { [void](& xcode-select -p 2>$null); $script:Clt = ($LASTEXITCODE -eq 0) } catch { } }
    -not $script:Clt
}
function Prog-Path([string]$name) { # the program NAME on PATH (not the Windows Store stub, not the Mac's install stub)
    $c = @(Get-Command $name -CommandType Application -ErrorAction SilentlyContinue | Where-Object { $_.Source -notmatch 'WindowsApps' })
    if ($c.Count -eq 0 -or (Clt-Stub $c[0].Source)) { return $null }
    $c[0].Source
}
function Tool-File([string]$n) { # its recipe: kit's own first, else a source's tools/NAME.yaml
    if (-not (Tool-OkName $n)) { return $null }
    foreach ($d in @((Join-Path $KitLib 'tools'), (Join-Path (Split-Path -Parent $KitLib) 'tools'))) { $f = Join-Path $d "$n.yaml"; if (Test-Path -LiteralPath $f -PathType Leaf) { return $f } }
    if (Test-Path -LiteralPath $Machine) { foreach ($d in Src-Dirs) { $f = Join-Path (Join-Path $d 'tools') "$n.yaml"; if (Test-Path -LiteralPath $f -PathType Leaf) { return $f } } }
    $null
}
function Tool-Names { # every program kit has a recipe for
    $dirs = @(); if (Test-Path -LiteralPath $Machine) { $dirs += @(foreach ($d in Src-Dirs) { Join-Path $d 'tools' }) }
    $dirs += @((Join-Path $KitLib 'tools'), (Join-Path (Split-Path -Parent $KitLib) 'tools'))
    $all = @(foreach ($d in $dirs) {
        if (-not (Test-Path -LiteralPath $d -PathType Container)) { continue }
        $names = [string[]]@(Get-ChildItem -LiteralPath $d -File -Filter '*.yaml' | ForEach-Object { [IO.Path]::GetFileNameWithoutExtension($_.Name) })
        [Array]::Sort($names, [StringComparer]::Ordinal); $names
    })
    @(Uniq $all | Where-Object { Tool-OkName $_ })
}
function Tool-Title([string]$n) { $f = Tool-File $n; if ($f) { $t = @(YGet $f 'title'); if ($t.Count -gt 0 -and $t[0]) { return [string]$t[0] } }; $n }
function Tool-Version([string]$exe, [string]$argline = '--version', [int]$ms = 0, [string]$cwd = '', [int]$max = 4096) { # what EXE --version says: at most 4 KB, given up after KIT_PROBE_WAIT seconds
    # (ARGLINE, MS, CWD and MAX: another command line, how long to wait, the folder it runs in, how much to read)
    if ($ms -le 0) { $ms = 5000; if ("$env:KIT_PROBE_WAIT" -match '^[0-9]+$') { $ms = 1000 * [int]$env:KIT_PROBE_WAIT } }
    $psi = New-Object Diagnostics.ProcessStartInfo
    $psi.FileName = $exe; $psi.Arguments = $argline; $psi.UseShellExecute = $false; $psi.CreateNoWindow = $true
    if ($cwd) { $psi.WorkingDirectory = $cwd }
    $psi.RedirectStandardOutput = $true; $psi.RedirectStandardError = $true; $psi.RedirectStandardInput = $true
    try { $p = [Diagnostics.Process]::Start($psi) } catch { return '' }
    try {
        $p.StandardInput.Close()
        $bo = New-Object char[] $max; $be = New-Object char[] 4096
        $to = $p.StandardOutput.ReadBlockAsync($bo, 0, $max); $te = $p.StandardError.ReadBlockAsync($be, 0, 4096)
        [void]$to.Wait($ms)
        if (-not $p.HasExited) { try { $p.Kill($true) } catch { try { $p.Kill() } catch { } } }   # it waits, or never stops talking (like yes); with what it started (PowerShell 7)
        [void]$to.Wait(1000); [void]$te.Wait(1000)
        $out = ''
        if ($to.IsCompleted -and -not $to.IsFaulted) { $out += [string]::new($bo, 0, $to.Result) }
        if ($te.IsCompleted -and -not $te.IsFaulted) { $out += [string]::new($be, 0, $te.Result) }
        $out
    } catch { '' } finally { $p.Dispose() }
}
function Tool-Have([string]$n) { # the version this machine has ('' when not there, or kit has no recipe for N)
    $f = Tool-File $n; if (-not $f) { return '' }
    $bins = @(YGet $f 'bin'); if ($bins.Count -eq 0) { $bins = @($n) }
    foreach ($b in $bins) {
        if (-not (Bin-Ok $b)) { continue }
        $p = Prog-Path $b; if (-not $p) { continue }
        $m = [regex]::Match((Tool-Version $p), '[0-9]+(\.[0-9]+)+'); if ($m.Success) { return $m.Value }
    }
    ''
}
function Ver-Ge([string]$a, [string]$b) { # A is B or newer (numbers compared part by part)
    $x = $a.Split('.'); $y = $b.Split('.'); $n = [Math]::Max($x.Count, $y.Count)
    for ($i = 0; $i -lt $n; $i++) {
        $p = if ($i -lt $x.Count) { [long]("0" + ($x[$i] -replace '[^0-9]', '')) } else { 0 }; $q = if ($i -lt $y.Count) { [long]("0" + ($y[$i] -replace '[^0-9]', '')) } else { 0 }
        if ($p -gt $q) { return $true }; if ($p -lt $q) { return $false }
    }
    $true
}
function Tool-Picks([string]$n) { # @(manager, package) pairs: the ones in the recipe this machine can use, in order
    $f = Tool-File $n; if (-not $f) { return @() }
    @(foreach ($l in @(YGet $f "install.$(Tool-Os)")) {
        $w = @("$l".Trim() -split '\s+'); if ($w.Count -ne 2 -or -not (Pkg-Ok $w[0] $w[1])) { continue }
        $ok = switch ($w[0]) {
            { $_ -in 'brew', 'scoop', 'winget' } { Has-Command $w[0]; break }
            'apt' { (-not $OnWindows) -and (Has-Command 'apt-get') -and "$(& id -u 2>$null)".Trim() -eq '0'; break }
            'pip' { [bool](Py-Path); break }
            default { $false }
        }
        if ($ok) { , $w }
    })
}
function Tool-Argv([string]$mode, [string]$m, [string]$pkg) { # install|upgrade|machine: the command (kit's own, never the recipe's)
    # (machine: winget again without --scope user, for a package that only has an installer for the whole machine)
    $up = ($mode -eq 'upgrade')
    switch ($m) {
        'brew' { , @('brew', $(if ($up) { 'upgrade' } else { 'install' }), $pkg) }
        'apt' { , @('apt-get', 'install', '-y', $pkg) }                       # installs or upgrades
        'pip' { $py = if ($OnWindows) { 'python' } else { 'python3' }; , @(@($py, '-m', 'pip', 'install', '--user', '--only-binary=:all:') + @(if ($up) { '--upgrade' }) + @($pkg)) }   # wheels only: no setup.py runs
        'winget' {
            if ($up) { , @('winget', 'upgrade', '--id', $pkg, '-e', '--accept-source-agreements', '--accept-package-agreements') }
            elseif ($mode -eq 'machine') { , @('winget', 'install', '--id', $pkg, '-e', '--accept-source-agreements', '--accept-package-agreements') }
            else { , @('winget', 'install', '--id', $pkg, '-e', '--scope', 'user', '--accept-source-agreements', '--accept-package-agreements') }
        }
        'scoop' { , @('scoop', $(if ($up) { 'update' } else { 'install' }), $pkg) }
    }
}
function Tool-Cmd([string]$n, [string]$mode = 'install') { $mp = @(Tool-Picks $n); if ($mp.Count -eq 0) { return '' }; (Tool-Argv $mode $mp[0][0] $mp[0][1]) -join ' ' }
function Skill-Needs([string]$d, [string]$src = '') { # @(name, min) per program the skill needs (min may be '')
    # written: SKILL.md "requires: [node>=18, python]", or the source's kit.yaml "requires: {<skill>: [...]}"
    # seen: what SKILL.md tells the agent to run (node x.mjs, npx, python3 x.py, pip install ...), requirements.txt /
    # pyproject.toml; package.json's engines.node gives the lowest Node (files alone say nothing: often only for the author)
    # (the same order and the same line-by-line, case-sensitive look as unix/kit)
    $sk = Join-Path $d 'SKILL.md'; $raw = New-Object System.Collections.Generic.List[string]; $low = @{}
    $has = Test-Path -LiteralPath $sk -PathType Leaf
    if ($has) { try { foreach ($v in @(YGet-From (Yaml-Lines $sk -Frontmatter) 'requires')) { $raw.Add([string]$v) } } catch { } }
    if ($src) { foreach ($v in @(YGet (Join-Path $src 'kit.yaml') "requires.$(Split-Path -Leaf $d)")) { $raw.Add([string]$v) } }
    if ($has) {
        $node = $false; $py = $false
        foreach ($l in (Read-Text $sk) -split "`n") {
            if (-not $node -and $l -cmatch '(^|[^A-Za-z0-9_-])(node[ \t]+(-[A-Za-z-]+[ \t]+)*[./A-Za-z0-9_-]+\.(mjs|cjs|js)([^A-Za-z0-9]|$)|npx[ \t]+[A-Za-z@]|npm[ \t]+(run|install|ci|exec)([^A-Za-z]|$))') { $node = $true }
            if (-not $py -and $l -cmatch '(^|[^A-Za-z0-9_-])(python3?[ \t]+(-m[ \t]+[A-Za-z]|[./A-Za-z0-9_-]+\.py([^A-Za-z0-9]|$))|pip3?[ \t]+install|uv[ \t]+run)') { $py = $true }
        }
        if ($node) { $raw.Add('node') }; if ($py) { $raw.Add('python') }
    }
    $pj = Join-Path $d 'package.json'
    if (Test-Path -LiteralPath $pj -PathType Leaf) { $e = Json-Get $pj 'engines.node'; if ($e) { $m = [regex]::Match($e, '[0-9]+(\.[0-9]+)*'); if ($m.Success) { $low['node'] = $m.Value } } }
    if ((Test-Path -LiteralPath (Join-Path $d 'requirements.txt')) -or (Test-Path -LiteralPath (Join-Path $d 'pyproject.toml'))) { $raw.Add('python') }
    $hd = Join-Path $d 'hooks'                               # a plugin's hooks: the program each one runs
    if (Test-Path -LiteralPath $hd -PathType Container) {
        $hf = [string[]]@(Get-ChildItem -LiteralPath $hd -File -Force -Filter '*.json' | ForEach-Object { $_.Name }); [Array]::Sort($hf, [StringComparer]::Ordinal)
        foreach ($f in $hf) {
            $ls = @((Read-Text (Join-Path $hd $f)) -split "`n")
            if (@($ls | Where-Object { $_ -cmatch '"(command|bash)"[ \t\f\v\r]*:[ \t\f\v\r]*"node[ \\]' }).Count -gt 0) { $raw.Add('node') }
            if (@($ls | Where-Object { $_ -cmatch '"(command|bash)"[ \t\f\v\r]*:[ \t\f\v\r]*"python3?[ \\]' }).Count -gt 0) { $raw.Add('python') }
        }
    }
    $ord = New-Object System.Collections.Generic.List[string]; $min = @{}
    foreach ($r in $raw) {
        $parts = $r -split '>=', 2; $n = ($parts[0] -replace '\s', ''); $m = if ($parts.Count -gt 1) { $parts[1] -replace '\s', '' } else { '' }
        if (-not (Tool-OkName $n)) { continue }
        if (-not $min.ContainsKey($n)) { $ord.Add($n); $min[$n] = '' }
        if ($m -match '^[0-9]+(\.[0-9]+)*$' -and (-not $min[$n] -or -not (Ver-Ge $min[$n] $m) -or $min[$n] -eq '')) { if (-not $min[$n] -or (Ver-Ge $m $min[$n])) { $min[$n] = $m } }
    }
    @(foreach ($n in $ord) { $m = $min[$n]; if ($low.ContainsKey($n) -and (-not $m -or ((Ver-Ge $low[$n] $m) -and $low[$n] -ne $m))) { $m = $low[$n] }; , @($n, $m) })
}
$script:ToolCache = $null
function Tool-Cache { # every program kit has a recipe for: its title, what this machine has, kit's install / upgrade commands (once a run)
    if ($null -ne $script:ToolCache) { return }
    $script:ToolCache = @{}
    foreach ($n in Tool-Names) {
        $mp = @(Tool-Picks $n); $c = @{ have = (Tool-Have $n); title = (Tool-Title $n); install = ''; upgrade = '' }
        if ($mp.Count -gt 0) { $c.install = (Tool-Argv 'install' $mp[0][0] $mp[0][1]) -join ' '; $c.upgrade = (Tool-Argv 'upgrade' $mp[0][0] $mp[0][1]) -join ' ' }
        $script:ToolCache[$n] = $c
    }
}
function Parts-Json([string]$d) { # {"skills", "commands", "agents", "mcp": [names], "hooks": bool}: what a plugin brings
    $names = { param($glob, [bool]$dirs) # sorted as bash's LC_ALL=C sort
        [string[]]$a = @(Get-ChildItem -Path (Join-Path $d $glob) -ErrorAction SilentlyContinue | ForEach-Object { if ($dirs) { $_.Directory.Name } else { $_.BaseName } })
        [Array]::Sort($a, [StringComparer]::Ordinal); $a }
    $hooks = Plugin-Hooks $d
    $mcp = if (Test-Path -LiteralPath (Join-Path $d '.mcp.json')) { Json-Keys (Join-Path $d '.mcp.json') @('mcpServers') } else { @() }
    '{"skills": ' + (Json-Arr (& $names 'skills/*/SKILL.md' $true)) + ', "commands": ' + (Json-Arr (& $names 'commands/*.md' $false)) +
        ', "agents": ' + (Json-Arr (& $names 'agents/*.md' $false)) + ', "mcp": ' + (Json-Arr $mcp) + ', "hooks": ' + $(if ($hooks) { 'true' } else { 'false' }) + '}'
}
function Needs-Json([string]$d, [string]$src) { # [{"tool", "title", "min", "have", "ok", "install"}]
    Tool-Cache
    $parts = @(foreach ($x in @(Skill-Needs $d $src)) {
        $n = $x[0]; $m = $x[1]; $c = $script:ToolCache[$n]                  # no recipe: not looked at
        $h = if ($c) { $c.have } else { '' }; $t = if ($c) { $c.title } else { $n }
        $ok = [bool]$h -and (-not $m -or (Ver-Ge $h $m))
        $i = if ($ok -or -not $c) { '' } elseif ($h) { $c.upgrade } else { $c.install }
        "{`"tool`": $(Json-S $n), `"title`": $(Json-S $t), `"min`": $(Json-S $m), `"have`": $(Json-S $h), `"ok`": $(if ($ok) { 'true' } else { 'false' }), `"install`": $(Json-S $i)}"
    })
    '[' + ($parts -join ', ') + ']'
}
function Cmd-Tools($rest) { # kit tools : the programs kit knows how to install, what this machine has
    foreach ($n in Tool-Names) {
        $h = Tool-Have $n; $c = Tool-Cmd $n
        Say ('{0,-8} {1,-12} {2}' -f $n, $(if ($h) { $h } else { '（沒有）' }), $(if ($c) { $c } else { '（這台沒有可以用的安裝方式）' }))
    }
}
function Cmd-InstallTool($rest) { # kit install-tool <name> : install a program with kit's recipe (what the panel's 安裝 runs)
    $rest = @($rest); $n = ''; $min = ''; $mode = 'install'
    for ($i = 0; $i -lt $rest.Count; $i++) {
        $a = [string]$rest[$i]
        if ($a -eq '--min') { if ($i + 1 -ge $rest.Count) { Die '--min 後面要接版本' }; $i++; $min = [string]$rest[$i]; if ($min -notmatch '^[0-9.]+$') { Die '--min 後面要接版本（像 18 或 3.10）' } }
        elseif ($a.StartsWith('-') -or $n) { Die '用法：kit install-tool <程式名> [--min 版本]' }
        else { $n = $a }
    }
    if (-not $n) { Die '用法：kit install-tool <程式名> [--min 版本]（打 kit tools 看有哪些）' }
    $f = Tool-File $n; if (-not $f) { Die "kit 不知道怎麼裝 ${n}（打 kit tools 看有哪些；要加就在來源倉放 tools/${n}.yaml）" }
    $h = Tool-Have $n
    if ($h) { if (-not $min -or (Ver-Ge $h $min)) { Say "kit：這台已經有 $(Tool-Title $n) $h"; return }; $mode = 'upgrade' }
    $picks = @(Tool-Picks $n); if ($picks.Count -eq 0) { Die "這台沒有可以用的安裝方式：請自己裝 $(Tool-Title $n)$(if ($min) { " $min 以上" })（$(Tool-Os) 的裝法寫在 $f）" }
    # each way in the recipe in turn, until one works
    $ok = $false; $last = ''
    foreach ($mp in $picks) {
        $tries = @(, [string[]](Tool-Argv $mode $mp[0] $mp[1]))
        if ($mp[0] -eq 'winget' -and $mode -eq 'install') { $tries += , [string[]](Tool-Argv 'machine' $mp[0] $mp[1]) }
        for ($t = 0; $t -lt $tries.Count; $t++) {
            $argv = $tries[$t]
            if ($t -eq 0) { Say "kit：執行 $($argv -join ' ')" } else { Say "kit：winget 沒有只裝給這個帳號的版本，改成一般安裝：$($argv -join ' ')" }
            if ($env:KIT_DRY_RUN) { return }
            $rest2 = @(if ($argv.Count -gt 1) { $argv[1..($argv.Count - 1)] })
            $rc = 1; try { & $argv[0] @rest2; $rc = $LASTEXITCODE } catch { Warn $_.Exception.Message }
            if ($rc -eq 0) { $ok = $true; break }
        }
        if ($ok) { break }
        $last = $mp[0]; Warn "用 $($mp[0]) 裝失敗（上面是它說的原因）"
    }
    if (-not $ok) { Die "安裝失敗：$(Tool-Title $n) 的每一種裝法都沒有成功（最後是 ${last}）" }
    # a new program may be on a PATH this process has not seen yet: read the user's and the machine's again
    if ($OnWindows) { $env:PATH = [Environment]::GetEnvironmentVariable('Path', 'Machine') + ';' + [Environment]::GetEnvironmentVariable('Path', 'User') }
    $h = Tool-Have $n
    if (-not $h) { Die "裝完了，但還是找不到 $(Tool-Title $n)：開一個新的終端機再試，或檢查 PATH" }
    if ($min -and -not (Ver-Ge $h $min)) { Die "裝完了，但 $(Tool-Title $n) 還是 ${h}，不到 ${min}：可能有別的舊版排在 PATH 前面" }
    Say "kit：$(Tool-Title $n) $h 裝好了"
}

# ---------- a skill's own packages (npm, pip) ----------
# The same as unix/kit: installed only when asked (kit install-deps, the panel's 安裝), in kit's own folders, never in
# the source. npm: $KitConf/deps/<skill>/node_modules, --ignore-scripts --omit=dev, without the skill's .npmrc;
# package.json may only ask for versions from the registry (no git, URL, file, link, workspace), and a lock must point
# every package at a registry tarball with its integrity. pip: $KitConf/pydeps/<skill>/venv, --only-binary=:all:
# (nothing is built, no setup.py runs), requirements.txt with only package names and versions. Each copy of the skill
# gets node_modules / .venv as a link (on Windows a junction: no admin needed); the account's instructions block tells
# agents to run the skill's .py with that .venv's python.
function Deps-Store([string]$n) { Join-Path (Join-Path $KitConf 'deps') $n }
function PyDeps-Store([string]$n) { Join-Path (Join-Path $KitConf 'pydeps') $n }
$script:PipArgs = @('-m', 'pip', 'install', '--only-binary=:all:', '--no-input', '--disable-pip-version-check', '-r', 'requirements.txt')
function Pkgs-Need([string]$d) { # it has npm packages to install (and does not bring them itself)
    $pj = Join-Path $d 'package.json'
    if (-not (Test-Path -LiteralPath $pj -PathType Leaf) -or (Test-Path -LiteralPath (Join-Path $d 'node_modules') -PathType Container)) { return $false }
    $v = $null; try { $v = Json-Get $pj 'dependencies' } catch { }
    if ($null -eq $v) { return $false }
    $v = $v -replace '\s', ''
    [bool]$v -and $v -ne '{}'
}
function PyPkgs-Need([string]$d) { # a requirements.txt naming something (and no .venv of its own)
    $rq = Join-Path $d 'requirements.txt'
    if (-not (Test-Path -LiteralPath $rq -PathType Leaf)) { return $false }
    $i = Get-Item -LiteralPath (Join-Path $d '.venv') -Force -ErrorAction SilentlyContinue
    if ($i -and -not $i.LinkType) { return $false }
    @((Read-Text $rq) -split "`n" | Where-Object { $_ -notmatch '^\s*(#.*)?$' }).Count -gt 0
}
function Py-ReqsBad([string]$f) { # the first line that is not a plain requirement (name[extras] versions ; markers)
    # markers only with marker characters, and no option anywhere (pip takes "--no-binary" and such on a line too)
    $v = '(===|==|>=|<=|~=|!=|<|>)[ \t]*[A-Za-z0-9.*+!_-]+'
    $re = '^[A-Za-z0-9]([A-Za-z0-9._-]*[A-Za-z0-9])?[ \t]*(\[[A-Za-z0-9._, -]*\])?[ \t]*(' + $v + '([ \t]*,[ \t]*' + $v + ')*)?[ \t]*(;[A-Za-z0-9_.<>=!~"() \t'']*)?\z'
    $ls = (Read-Text $f) -split "`n"; if ($ls.Count -gt 0 -and $ls[-1] -eq '') { $ls = @($ls[0..($ls.Count - 2)]) }
    for ($i = 0; $i -lt $ls.Count; $i++) {
        $l = $ls[$i].TrimEnd("`r") -replace '(^|[ \t])#.*$', ''; $l = $l.Trim(" `t")
        if ($l -eq '') { continue }
        if ($l -cmatch '(^|[ \t])-' -or $l -cnotmatch $re) { return "$($i + 1): $($ls[$i].TrimEnd("`r"))" }
    }
    ''
}
function Json-Leaves($n, [string[]]$path, $out) { # like json.awk -v leaves=1: @(keys..., raw text) per value, and per empty {} / []
    if ($n.t -eq 'v' -or $n.v.Count -eq 0) {
        $raw = if ($n.t -eq 'v') { $n.raw } elseif ($n.t -eq 'o') { '{}' } else { '[]' }
        if ($path.Count -eq 0) { $path = @('') }
        $out.Add([string[]]@($path + $raw)); return
    }
    for ($i = 0; $i -lt $n.v.Count; $i++) {
        $k = if ($n.t -eq 'o') { $n.k[$i].Substring(1, $n.k[$i].Length - 2) } else { [string]($i + 1) }
        Json-Leaves $n.v[$i] ([string[]]@($path + $k)) $out
    }
}
function Json-LeavesOf([string]$f) { # $null when the file is not JSON
    $out = New-Object System.Collections.Generic.List[object]
    try { Json-Leaves (Json-Parse (Read-Text $f)) @() $out } catch { return $null }
    , $out
}
function Npm-Registry { # the registry in your own ~/.npmrc (an https URL, ending in /), if you set one
    $f = Join-Path $UserHome '.npmrc'; $r = ''
    if (-not (Test-Path -LiteralPath $f -PathType Leaf)) { return '' }
    foreach ($l in (Read-Text $f) -split "`n") {
        $l = $l.TrimEnd("`r")
        if ($l -cmatch '^[ \t]*registry[ \t]*=') { $r = ($l -replace '^[^=]*=[ \t]*', '') -replace '[ \t]+$', '' }
    }
    if ($r -cnotmatch '^https://[A-Za-z0-9.-]+(:[0-9]+)?(/[A-Za-z0-9._~%/-]*)?\z') { return '' }
    if (-not $r.EndsWith('/')) { $r += '/' }
    $r
}
function Npm-Unq([string]$v) { if ($v -cmatch '^".*"\z') { $v.Substring(1, $v.Length - 2) } else { $v } }
function Npm-SpecOk([string]$v) { # a version, range or dist-tag from the registry (an alias npm:name@version too)
    if ($v -cnotmatch '^".*"\z') { return $false }
    $s = Npm-Unq $v
    if ($s.StartsWith('npm:', [StringComparison]::Ordinal)) {
        $s = $s.Substring(4); $j = if ($s.Length -gt 1) { $s.IndexOf('@', 1) } else { -1 }
        if ($j -lt 0) { $nm = $s; $s = '' } else { $nm = $s.Substring(0, $j); $s = $s.Substring($j + 1) }
        if ($nm -cnotmatch '^(@[A-Za-z0-9._~-]+/)?[A-Za-z0-9._~-]+\z' -or $nm -cmatch '^[._]') { return $false }
    }
    ($s -cmatch '^[A-Za-z0-9 .*^~<>=|+-]*\z') -and -not $s.StartsWith('.')
}
function Npm-TarballOk([string]$v, [string]$reg) {
    if ($v -cnotmatch '^".*"\z') { return $false }
    $s = Npm-Unq $v
    if ($s.StartsWith('https://registry.npmjs.org/', [StringComparison]::Ordinal)) { $s = $s.Substring(27) }
    elseif ($reg -and $s.StartsWith($reg, [StringComparison]::Ordinal)) { $s = $s.Substring($reg.Length) }
    else { return $false }
    ($s -cmatch '^[A-Za-z0-9@._~%+/-]+\.tgz\z') -and $s.Contains('/-/')
}
function Npm-Bad([string]$d) { # why kit does not install its npm packages (the first reason; '': fine), the same as unix/kit
    # dependencies, optionalDependencies, peerDependencies (npm 7+ installs them) and overrides: versions or dist-tags
    # from the registry only (an alias npm:name@version too); never git, github:, user/repo, a URL, file:, link:,
    # workspace: or a path
    $rows = Json-LeavesOf (Join-Path $d 'package.json')
    if ($null -eq $rows) { return 'package.json: 讀不懂' }
    foreach ($r in $rows) {
        $val = $r[-1]
        if (@('dependencies', 'optionalDependencies', 'peerDependencies') -ccontains $r[0] -and -not ($r.Count -eq 2 -and $val -cmatch '^(\{\}|\[\])\z')) {
            if ($r.Count -ne 3 -or -not (Npm-SpecOk $val)) { return "package.json: $($r[0]).$($r[1]) = $(Npm-Unq $val)" }
        }
        if ($r[0] -ceq 'overrides' -and $r.Count -ge 3 -and -not (Npm-SpecOk $val) -and (Npm-Unq $val) -cnotmatch '^\$[A-Za-z0-9@._/~-]+\z') {
            return "package.json: $($r[0..($r.Count - 2)] -join '.') = $(Npm-Unq $val)"
        }
    }
    $lock = Join-Path $d 'package-lock.json'
    if (-not (Test-Path -LiteralPath $lock -PathType Leaf)) { return '' }
    $rows = Json-LeavesOf $lock
    if ($null -eq $rows) { return 'package-lock.json: 讀不懂' }
    # every package (lockfile v2/v3 "packages", or v1 "dependencies"): a tarball on registry.npmjs.org (or your
    # ~/.npmrc registry), with integrity; never a link; bundled ones come inside their parent's tarball
    $reg = Npm-Registry; $lab = @{}; $ord = New-Object System.Collections.Generic.List[string]; $f = @{}; $has = $false
    foreach ($r in $rows) {
        if ($r[0] -ceq 'packages' -and $r.Count -ge 3) {
            if ($r[1] -eq '') { continue }
            $p = "p`t$($r[1])"
            if (-not $lab.ContainsKey($p)) { $lab[$p] = $r[1]; $ord.Add($p) }
            if ($r.Count -eq 4) { $f["$p`t$($r[2])"] = $r[3] }
            $has = $true; continue
        }
        if ($r[0] -ceq 'dependencies' -and $r.Count -ge 4) {
            $l = "node_modules/$($r[1])"; $i = 2
            while ($i + 2 -lt $r.Count - 1 -and $r[$i] -ceq 'dependencies') { $l += "/node_modules/$($r[$i + 1])"; $i += 2 }
            $p = "v`t$l"
            if (-not $lab.ContainsKey($p)) { $lab[$p] = $l; $ord.Add($p) }
            if ($i -eq $r.Count - 2) { $f["$p`t$($r[$i])"] = $r[-1] }
        }
    }
    foreach ($p in $ord) {
        $v1 = $p.StartsWith('v')
        if ($has -eq $v1) { continue }                         # a lock with "packages": only those count
        $g = { param($k) $x = "$p`t$k"; if ($f.ContainsKey($x)) { [string]$f[$x] } else { '' } }
        if ((& $g 'link') -ceq 'true') { return "package-lock.json: $($lab[$p]): link" }
        if ((& $g $(if ($v1) { 'bundled' } else { 'inBundle' })) -ceq 'true') { continue }
        $rs = & $g 'resolved'
        if (-not (Npm-TarballOk $rs $reg)) { return "package-lock.json: $($lab[$p]): resolved $(if ($rs -eq '') { '（沒有）' } else { Npm-Unq $rs })" }
        if ((& $g 'integrity') -cnotmatch '^"sha[0-9]+-') { return "package-lock.json: $($lab[$p]): 沒有 integrity" }
    }
    ''
}
function Same-Bytes([string]$a, [string]$b) {
    if (-not (Test-Path -LiteralPath $a -PathType Leaf) -or -not (Test-Path -LiteralPath $b -PathType Leaf)) { return $false }
    $x = [IO.File]::ReadAllBytes($a); $y = [IO.File]::ReadAllBytes($b)
    if ($x.Length -ne $y.Length) { return $false }
    for ($i = 0; $i -lt $x.Length; $i++) { if ($x[$i] -ne $y[$i]) { return $false } }
    $true
}
function Deps-Fresh([string]$d, [string]$s) { # the store has this skill's npm packages, for this package.json (and lock)
    $src = Join-Path $s '.kit-src'
    if (-not (Test-Path -LiteralPath (Join-Path $s 'node_modules') -PathType Container)) { return $false }
    if (-not (Same-Bytes (Join-Path $d 'package.json') (Join-Path $src 'package.json'))) { return $false }
    $lock = Join-Path $d 'package-lock.json'
    if (Test-Path -LiteralPath $lock -PathType Leaf) { Same-Bytes $lock (Join-Path $src 'package-lock.json') }
    else { -not (Test-Path -LiteralPath (Join-Path $src 'package-lock.json')) }
}
function Venv-Python([string]$venv) { if ($OnWindows) { Join-Path (Join-Path $venv 'Scripts') 'python.exe' } else { Join-Path (Join-Path $venv 'bin') 'python' } }
function PyDeps-Fresh([string]$d, [string]$s) {
    (Test-Path -LiteralPath (Venv-Python (Join-Path $s 'venv')) -PathType Leaf) -and (Same-Bytes (Join-Path $d 'requirements.txt') (Join-Path (Join-Path $s '.kit-src') 'requirements.txt'))
}
function Pkgs-Cmd([string]$d) { # npm ci with a lock (the exact versions), else npm install
    $sub = if (Test-Path -LiteralPath (Join-Path $d 'package-lock.json') -PathType Leaf) { 'ci' } else { 'install' }
    [string[]]@('npm', $sub, '--ignore-scripts', '--omit=dev', '--no-audit', '--no-fund')
}
function Npm-Path { # on Windows npm.cmd (npm.ps1 may be blocked by the execution policy)
    $c = if ($OnWindows) { Get-Command 'npm.cmd' -CommandType Application -ErrorAction SilentlyContinue } else { Get-Command 'npm' -CommandType Application -ErrorAction SilentlyContinue }
    if ($c) { @($c)[0].Source } else { $null }
}
function Py-Path { # python3 (on Windows python.exe, not the Microsoft Store stub; on a Mac not the install stub)
    if (-not $OnWindows) { return (Prog-Path 'python3') }
    foreach ($c in @(Get-Command 'python.exe' -CommandType Application -All -ErrorAction SilentlyContinue)) { if ($c.Source -notmatch 'WindowsApps') { return $c.Source } }
    $null
}
function Drop-DepsLink([string]$dst) { # take the links out of a skill copy first: removing the copy never goes into kit's store
    foreach ($x in 'node_modules', '.venv') {
        $l = Join-Path $dst $x
        $i = Get-Item -LiteralPath $l -Force -ErrorAction SilentlyContinue
        if ($i -and $i.LinkType) { [IO.Directory]::Delete($l) }
    }
}
function Link-One([string]$l, [string]$target) { # L shows kit's packages TARGET: a link, on Windows a copy (see Deps-Mark)
    $i = Get-Item -LiteralPath $l -Force -ErrorAction SilentlyContinue
    $m = Join-Path $l $DepsMark; $want = "$target`n" + (Dir-Hash (Join-Path (Split-Path -Parent $target) '.kit-src'))
    if ($i -and -not $i.LinkType) {
        if (-not (Test-Path -LiteralPath $m -PathType Leaf)) { return }                # the skill brings its own
        if ((Read-Text $m) -ceq $want) { return }                                       # kit's copy of these packages
        Remove-Tree $l
    } elseif ($i) { [IO.Directory]::Delete($l) }
    if (-not $OnWindows) {
        try { New-Item -ItemType SymbolicLink -Path $l -Target $target -ErrorAction Stop | Out-Null } catch { Warn "沒辦法連上套件 ${l}：$($_.Exception.Message)" }
        return
    }
    $t = "$l.kit-tmp"; if (Test-Path -LiteralPath $t) { Remove-Tree $t }
    try { Copy-Item -LiteralPath $target -Destination $t -Recurse -Force -ErrorAction Stop; Write-Text (Join-Path $t $DepsMark) $want; Rename-Item -LiteralPath $t -NewName (Split-Path -Leaf $l) -ErrorAction Stop }
    catch { if (Test-Path -LiteralPath $t) { Remove-Tree $t }; Warn "沒辦法複製套件到 ${l}：$($_.Exception.Message)" }
}
function Link-Deps([string]$n, [string]$dst) { # the packages kit installed for skill N show in its copy DST
    $s = Deps-Store $n
    if ((Test-Path -LiteralPath (Join-Path $dst 'package.json') -PathType Leaf) -and (Deps-Fresh $dst $s)) { Link-One (Join-Path $dst 'node_modules') (Join-Path $s 'node_modules') }
    $s = PyDeps-Store $n
    if ((Test-Path -LiteralPath (Join-Path $dst 'requirements.txt') -PathType Leaf) -and (PyDeps-Fresh $dst $s)) { Link-One (Join-Path $dst '.venv') (Join-Path $s 'venv') }
}
function Py-Hint($skills) { # the line for the instructions block, when kit has a venv for one of these skills
    foreach ($n in @($skills)) {
        if (-not $n -or -not (Test-Path -LiteralPath (Join-Path (PyDeps-Store $n) 'venv') -PathType Container)) { continue }
        $p = Find-Item 'skill' $n; if (-not $p) { continue }
        $d = Split-Path -Parent $p
        if (-not (Test-Path -LiteralPath (Join-Path $d 'requirements.txt') -PathType Leaf) -or -not (PyDeps-Fresh $d (PyDeps-Store $n))) { continue }
        return '- skill 資料夾裡有 `.venv`（kit 裝的 Python 套件）時，執行那個 skill 的 Python 程式要用它自己的 python：`<skill 資料夾>/.venv/bin/python`（Windows：`<skill 資料夾>\.venv\Scripts\python.exe`），不要另外 pip install。' + "`n"
    }
    ''
}
function Packages-Json([string]$d, [string]$n) { # ', "packages": [...]' when the skill has packages to install
    $items = @()
    if (Pkgs-Need $d) {
        $s = Deps-Store $n
        $fresh = Deps-Fresh $d $s; $ok = if ($fresh) { 'true' } else { 'false' }
        $had = if (Test-Path -LiteralPath (Join-Path $s 'node_modules') -PathType Container) { 'true' } else { 'false' }
        $c = if (Npm-Path) { (Pkgs-Cmd $d) -join ' ' } else { '' }
        $bad = if ($fresh) { '' } else { Npm-Bad $d }               # (installed: it was looked at then)
        $items += '{"kind": "npm", "ok": ' + $ok + ', "had": ' + $had + ', "install": ' + (Json-S $c) + ', "bad": ' + (Json-S $bad) + '}'
    }
    if (PyPkgs-Need $d) {
        $s = PyDeps-Store $n
        $ok = if (PyDeps-Fresh $d $s) { 'true' } else { 'false' }
        $had = if (Test-Path -LiteralPath (Join-Path $s 'venv') -PathType Container) { 'true' } else { 'false' }
        $vp = if ($OnWindows) { 'venv\Scripts\python.exe' } else { 'venv/bin/python' }
        $pn = if ($OnWindows) { 'python' } else { 'python3' }
        $c = if (Py-Path) { "$pn -m venv venv; $vp $($PipArgs -join ' ')" } else { '' }
        $items += '{"kind": "pip", "ok": ' + $ok + ', "had": ' + $had + ', "install": ' + (Json-S $c) + ', "bad": ' + (Json-S (Py-ReqsBad (Join-Path $d 'requirements.txt'))) + '}'
    }
    if ($items.Count -eq 0) { return '' }
    ', "packages": [' + ($items -join ', ') + ']'
}
function Remove-Tree([string]$p) { # a folder and what is in it; links (junctions) in it are taken out first, never followed
    # (PowerShell 5.1's Remove-Item -Recurse goes into a junction and empties what it points at)
    if (-not (Test-Path -LiteralPath $p)) { return }
    $i = Get-Item -LiteralPath $p -Force
    if ($i.Attributes -band [IO.FileAttributes]::ReparsePoint) { if ($i.PSIsContainer) { [IO.Directory]::Delete($p) } else { [IO.File]::Delete($p) }; return }
    $stack = New-Object System.Collections.Stack; $stack.Push($i.FullName)
    while ($stack.Count -gt 0) {
        foreach ($e in @(Get-ChildItem -LiteralPath $stack.Pop() -Force -Directory -ErrorAction SilentlyContinue)) {
            if ($e.Attributes -band [IO.FileAttributes]::ReparsePoint) { [IO.Directory]::Delete($e.FullName) } else { $stack.Push($e.FullName) }
        }
    }
    Remove-Retry $p
}
function Remove-Store([string]$p) { if (Test-Path -LiteralPath $p) { Remove-Retry $p } }   # kit's own: no links in it
# Windows deletes a file only once nobody has it open (Defender, an indexer): a folder can be "not empty" for a moment
function Remove-Retry([string]$p) {
    for ($i = 1; ; $i++) {
        try { Remove-Item -LiteralPath $p -Recurse -Force; return }
        catch { if (-not (Test-Path -LiteralPath $p)) { return }; if ($i -ge 5) { throw }; Start-Sleep -Milliseconds 200 }
    }
}
function Install-Npm([string]$d, [string]$s) {
    $bad = Npm-Bad $d
    if ($bad) { Die "kit 不裝這些 npm 套件（只能裝 npm registry 上的版本，不能是 git、網址、檔案或連結）：$bad" }
    $npm = Npm-Path; if (-not $npm) { Die '要先有 Node.js（npm）：Kit 清單上按 Node.js 的「安裝」，或打 kit install-tool node' }
    $argv = Pkgs-Cmd $d
    Say "kit：在 $s 執行 $($argv -join ' ')（不跑套件自己的安裝程式）"
    if ($env:KIT_DRY_RUN) { return }
    # built in a folder of its own next to the store (gone again when npm fails or kit is stopped), then swapped in
    $new = "$s.new." + [IO.Path]::GetRandomFileName().Replace('.', '')
    $done = $false
    try {
        Ensure-Dir (Join-Path $new '.kit-src')
        $files = @('package.json', 'package-lock.json') | Where-Object { Test-Path -LiteralPath (Join-Path $d $_) -PathType Leaf }
        foreach ($f in $files) { Copy-Item -LiteralPath (Join-Path $d $f) -Destination (Join-Path $new $f) }
        $a = @($argv[1..($argv.Count - 1)])
        Push-Location -LiteralPath $new
        try { & $npm @a; $rc = $LASTEXITCODE } finally { Pop-Location }
        if ($rc -ne 0) { Die '裝套件失敗（上面是 npm 說的原因）' }
        foreach ($f in $files) { Copy-Item -LiteralPath (Join-Path $d $f) -Destination (Join-Path (Join-Path $new '.kit-src') $f) }
        Remove-Store $s
        Move-Item -LiteralPath $new -Destination $s
        $done = $true
    } finally {
        # .NET calls only (no command, function or loop): a Ctrl-C that comes while this runs stops PowerShell at the next one
        # (a terminal's Ctrl-C goes to npm too, and npm ending can bring kit here first). It never follows a link.
        if (-not $done) { try { if ([IO.Directory]::Exists($new)) { [IO.Directory]::Delete($new, $true) } } catch { } }
    }
}
function Pip-Back([string]$s) { # a pip install that did not finish: the venv kit had before goes back in its place
    Remove-Store $s
    if (Test-Path -LiteralPath "$s.old") { Move-Item -LiteralPath "$s.old" -Destination $s }
}
function Install-Pip([string]$d, [string]$s) {
    $bad = Py-ReqsBad (Join-Path $d 'requirements.txt')
    if ($bad) { Die "requirements.txt 有 kit 不接受的寫法（只能寫套件名和版本）：第 $bad" }
    $py = Py-Path; if (-not $py) { Die '要先有 Python：Kit 清單上按 Python 的「安裝」，或打 kit install-tool python' }
    Say "kit：在 $s 執行 python -m venv venv，再用它的 python $($PipArgs -join ' ')（只裝現成的 wheel，不跑套件的安裝程式）"
    if ($env:KIT_DRY_RUN) { return }
    # a venv remembers its own path (its launchers start with it): built where it stays, the old one kept until it works;
    # failing or stopped (Ctrl-C), the old one goes back. An .old left over: that install never finished.
    $old = "$s.old"
    if (Test-Path -LiteralPath $old) { Pip-Back $s }
    if (Test-Path -LiteralPath $s) { try { Move-Item -LiteralPath $s -Destination $old } catch { Die "$s 正在使用中：先關掉用這個 MCP 的 Claude／Codex 再試" } }
    $done = $false
    try {
        Ensure-Dir (Join-Path $s '.kit-src')
        Copy-Item -LiteralPath (Join-Path $d 'requirements.txt') -Destination (Join-Path $s 'requirements.txt')
        Push-Location -LiteralPath $s
        try {
            & $py -m venv venv; $rc = $LASTEXITCODE
            if ($rc -eq 0) { $vpy = Venv-Python (Join-Path $s 'venv'); & $vpy @PipArgs; $rc2 = $LASTEXITCODE } else { $rc2 = 1 }
        } finally { Pop-Location }
        if ($rc -ne 0) { Die '沒辦法建立 Python 的 venv（上面是原因）' }
        if ($rc2 -ne 0) { Die '裝套件失敗（上面是 pip 說的原因；只能裝有現成 wheel 的套件）' }
        Copy-Item -LiteralPath (Join-Path $d 'requirements.txt') -Destination (Join-Path (Join-Path $s '.kit-src') 'requirements.txt')
        $done = $true
    } finally {
        if ($done) { Remove-Store $old }
        else { # .NET calls only, as in Install-Npm: a Ctrl-C that comes while this runs must not leave the old venv aside
            try { if ([IO.Directory]::Exists($s)) { [IO.Directory]::Delete($s, $true) } } catch { }
            try { if ([IO.Directory]::Exists($old)) { [IO.Directory]::Move($old, $s) } } catch { }
        }
    }
}
function Link-Copies([string]$n) { # every copy of skill N kit put (the account, Codex and omp, each folder's own) gets the links
    if ($null -ne (State-Get 'skill' $n)) { Link-Deps $n (Join-Path (Join-Path $ClaudeDir 'skills') $n) }
    if ($null -ne (State-Get 'skill.agents' $n)) { Link-Deps $n (Join-Path $AgentsSkills $n) }
    foreach ($d in @(Dirs-Registered)) {
        if ($null -ne (State-Get (Dir-Kind $d 'skill') $n)) { Link-Deps $n (Join-Path (Join-Path (Join-Path $d '.claude') 'skills') $n) }
        if ($null -ne (State-Get (Dir-Kind $d 'skill.agents') $n)) { Link-Deps $n (Join-Path (Join-Path (Join-Path $d '.agents') 'skills') $n) }
    }
}
function Cmd-InstallDeps($rest) { # kit install-deps <skill> [npm|pip] : the skill's own packages, in kit's folders, no package scripts
    # (it holds kit's lock the whole time: one install at a time, and no sync in between)
    $use = '用法：kit install-deps <skill 名字> [npm|pip]'
    $rest = @($rest | Where-Object { $null -ne $_ })
    if ($rest.Count -eq 2 -and $rest[0] -eq 'mcp' -and $rest[1] -ne 'npm' -and $rest[1] -ne 'pip') { Mcp-Install ([string]$rest[1]); return }
    if ($rest.Count -ge 2 -and $rest[0] -eq 'skill') { $rest = @($rest[1..($rest.Count - 1)]) }
    $n = ''; $only = ''
    foreach ($a in @($rest)) {
        $a = [string]$a
        if ($a -eq 'npm' -or $a -eq 'pip') { if ($only -or -not $n) { Die $use }; $only = $a }
        elseif (-not $a -or $a.StartsWith('-') -or $n) { Die $use }
        else { $n = $a }
    }
    if (-not $n) { Die $use }
    $p = Find-Item 'skill' $n; if (-not $p) { Die "找不到 skill ${n}（打 kit list 看有哪些）" }
    $d = Split-Path -Parent $p; $did = $false
    if ($only -ne 'pip' -and (Pkgs-Need $d)) {
        $did = $true
        if (Deps-Fresh $d (Deps-Store $n)) { Say "kit：$n 的 npm 套件已經裝好了" }
        else { Install-Npm $d (Deps-Store $n); if (-not $env:KIT_DRY_RUN) { Say "kit：$n 的 npm 套件裝好了" } }
    }
    if ($only -ne 'npm' -and (PyPkgs-Need $d)) {
        $did = $true
        if (PyDeps-Fresh $d (PyDeps-Store $n)) { Say "kit：$n 的 Python 套件已經裝好了" }
        else { Install-Pip $d (PyDeps-Store $n); if (-not $env:KIT_DRY_RUN) { Say "kit：$n 的 Python 套件裝好了" } }
    }
    if (-not $did) { Say "kit：$n 不用另外裝套件"; return }
    if ($env:KIT_DRY_RUN) { return }
    # every copy kit put gets the links, and the account's instructions the python line
    if (-not (Test-Path -LiteralPath $Machine)) { return }
    Link-Copies $n
    Apply-Rules (Wanted)
}

# ---------- how full an agent's context is (kit context; kit statusline keeps Claude's) ----------
# The same as unix/kit. On Windows a process's folder and terminal can't be read: the panel passes --dir.
$script:CtxDir = Join-Path $KitConf 'ctx'
function Num-Of([string]$k, [string]$t) { $m = [regex]::Match($t, '"' + [regex]::Escape($k) + '"\s*:\s*([0-9]+)(\.[0-9]+)?'); if ($m.Success) { $m.Groups[1].Value } else { '' } }
function Str-Of([string]$k, [string]$t) { $m = [regex]::Match($t, '"' + [regex]::Escape($k) + '"\s*:\s*"([^"]*)"'); if ($m.Success) { $m.Groups[1].Value } else { '' } }
function After-Key([string]$k, [string]$t) { # the text after the last "KEY":
    $m = [regex]::Match($t, '"' + [regex]::Escape($k) + '"\s*:\s*', [Text.RegularExpressions.RegexOptions]::RightToLeft)
    if ($m.Success) { $t.Substring($m.Index + $m.Length) } else { $t }
}
function Sum-Of($t, [string[]]$keys) { $n = [long]0; foreach ($k in $keys) { $v = Num-Of $k $t; if ($v) { $n += [long]$v } }; $n }
function Setting-Window([string]$m) { # the window Claude Code is told to use for a model (autoCompactWindow: modelSettings.<model>,
    # else the top-level one), as its own /context shows it; '' when not set
    $sf = Join-Path $ClaudeDir 'settings.json'
    if (-not (Test-Path -LiteralPath $sf -PathType Leaf)) { return '' }
    $b = $m -creplace '\[1m\]$', ''; $w = ''
    try { $w = "$(Json-Get $sf "modelSettings.$b.autoCompactWindow")".Replace('"', '').Replace(' ', '') } catch { }
    if (-not $w) { try { $w = "$(Json-Get $sf 'autoCompactWindow')".Replace('"', '').Replace(' ', '') } catch { } }
    if ($w -cmatch '^[0-9]+\z') { $w } else { '' }
}
function Model-Window([string]$m) { # the context window Claude Code uses for a model: a setting (autoCompactWindow), else the model's own
    $w = Setting-Window $m
    if ($w) { return $w }
    Model-Size $m
}
function Model-Size([string]$m) { # a model's own context window, kit's guess (no tool's setting)
    if ($m -match '\[1m\]$|opus-5|opus-4-7|opus-4-8|sonnet-5|fable|mythos|haiku-5') { return '1000000' }
    if ($m -match '^(claude-|anthropic/)') { return '200000' }
    ''
}
function Proc-Args([int]$p) { # a process's command line ('' if gone)
    if ($OnWindows) { $c = Get-CimInstance Win32_Process -Filter "ProcessId=$p" -ErrorAction SilentlyContinue; if ($c) { return [string]$c.CommandLine }; return '' }
    "$(& ps -o args= -p $p 2>$null)".Trim()
}
function Proc-Cwd([int]$p) {
    if ($OnWindows) { return '' }
    if (Test-Path -LiteralPath "/proc/$p") { return "$(& readlink "/proc/$p/cwd" 2>$null)" }
    if (Get-Command lsof -ErrorAction SilentlyContinue) { foreach ($l in @(& lsof -a -p $p -d cwd -Fn 2>$null)) { if ($l.StartsWith('n')) { return $l.Substring(1) } } }
    ''
}
function Claude-Pid { # the Claude process above this one (Claude runs the status line through a shell): one look at every process
    $up = @{}; $cl = @{}
    if ($OnWindows) {
        foreach ($c in @(Get-CimInstance Win32_Process -Property ProcessId, ParentProcessId, CommandLine -ErrorAction SilentlyContinue)) { $up[[int]$c.ProcessId] = [int]$c.ParentProcessId; $cl[[int]$c.ProcessId] = [string]$c.CommandLine }
    } else {
        foreach ($l in @(& ps -A -o pid= -o ppid= -o args= 2>$null)) {
            $w = "$l".Trim() -split '\s+', 3
            if ($w.Count -ge 2 -and $w[0] -match '^[0-9]+$' -and $w[1] -match '^[0-9]+$') { $up[[int]$w[0]] = [int]$w[1]; $cl[[int]$w[0]] = $(if ($w.Count -gt 2) { $w[2] } else { '' }) }
        }
    }
    if (-not $up.ContainsKey($PID)) { return $null }
    $p = $up[$PID]
    for ($n = 0; $n -lt 8 -and $p -gt 1 -and $up.ContainsKey($p); $n++) {
        $w = @(@($cl[$p].Trim() -split '\s+')[0..1] | Where-Object { $null -ne $_ } | ForEach-Object { ($_.Trim('"') -split '[\\/]')[-1] })
        if ($w.Count -gt 0 -and $w[0] -match '^claude(\.exe)?$' -or ($w.Count -gt 1 -and $w[1] -match '^(claude|claude\.js|cli\.js)$')) { return $p }
        $p = $up[$p]
    }
    $null
}
function Ctx-Json([string]$tool, [string]$u, [string]$w, [string]$src, [string]$m, [string]$own = '') { # OWN: the tool's own way of counting
    $pct = 'null'
    if ($u -and $w -and [long]$w -gt 0) { $pct = Ctx-Pct $u $w }
    if ($own) { $pct = $own }
    if ($pct -ne 'null' -and [long]$pct -gt 100) { $pct = '100' }      # an estimate past the window: full
    # CtxLimit ("UNTIL_SECONDS KIND", from Claude-Limit, Codex-Limit): the agent stopped at its plan's usage limit -> a "limit" field
    $lim = ''; if ($script:CtxLimit) { $p2 = $script:CtxLimit -split ' ', 2; $lim = ', "limit": {"until": ' + $p2[0] + '000, "kind": ' + (Json-S $p2[1]) + '}' }
    '{"tool": ' + (Json-S $tool) + ', "used": ' + $(if ($u) { $u } else { 'null' }) + ', "window": ' + $(if ($w) { $w } else { 'null' }) + ', "pct": ' + $pct + ', "source": ' + (Json-S $src) + ', "model": ' + (Json-S $m) + $lim + '}'
}
$script:CtxLimit = ''
# A Claude that stopped at its plan's usage limit ("You've hit your 5-hour limit · resets 12:10am"): its transcript's last
# word is a reply Claude Code made itself with "apiError":"usage_limit_reached" and the reset time (resetsAt, seconds).
# Anything said after it (a reply, the user typing, a tool's answer) means it went on. Only the last 1 MB is read.
function Claude-Limit([string]$f) { # "UNTIL_SECONDS KIND" when that Claude stopped at its usage limit, else ''
    if (-not $f -or -not (Test-Path -LiteralPath $f -PathType Leaf)) { return '' }
    $o = Ctx-Open $f 1048576; $l = ''; $ln = 0; $an = 0; $i = 0
    if (-not $o) { return '' }
    try {
        while ($null -ne ($x = $o[0].ReadLine())) {
            $i++
            if ($x.Contains('"apiError":"usage_limit_reached"')) { $l = $x; $ln = $i; continue }
            if ($x.Contains('"isMeta":true')) { continue }
            if ($x.Contains('"type":"assistant"') -or $x.Contains('"type":"user"')) { $an = $i }
        }
    } finally { $o[0].Dispose() }
    if (-not $ln -or $ln -lt $an) { return '' }
    $r = [regex]::Match($l, '"resetsAt":([0-9]+)'); if (-not $r.Success) { return '' }
    $k = [regex]::Match($l, '"rateLimitType":"([A-Za-z0-9_]+)"')
    $r.Groups[1].Value + ' ' + $(if ($k.Success) { $k.Groups[1].Value } else { 'limit' })
}
function Ctx-Pct([string]$u, [string]$w) { [string][long][Math]::Floor(([double][long]$u * 100 + [Math]::Floor([long]$w / 2)) / [long]$w) }   # (u * 100 + w / 2) / w in whole numbers
function Cmd-Statusline { # what Claude's statusLine runs: keep the numbers for kit context, print a short status line
    # (the window set in settings.json, autoCompactWindow, only when settings.json has one)
    $j = Read-Stdin
    $w = Num-Of 'context_window_size' $j
    $pm = [regex]::Match($j, '"used_percentage"\s*:\s*([0-9]+(\.[0-9]+)?)'); $pct = if ($pm.Success) { [string][long][Math]::Floor([double]::Parse($pm.Groups[1].Value, [Globalization.CultureInfo]::InvariantCulture) + 0.5) } else { '' }
    $u = ''
    if ($j -match '"current_usage"\s*:\s*\{') { $u = [string](Sum-Of (After-Key 'current_usage' $j) @('input_tokens', 'cache_creation_input_tokens', 'cache_read_input_tokens')) }
    $sid = Str-Of 'session_id' $j; $model = Str-Of 'id' (After-Key 'model' $j); $name = Str-Of 'display_name' $j
    $tp = Str-Of 'transcript_path' $j; $cwd = Str-Of 'project_dir' $j; if (-not $cwd) { $cwd = Str-Of 'cwd' $j }
    # the plan's usage limits (rate_limits: five_hour, seven_day, each used_percentage and resets_at in seconds)
    $lim = ''
    $ri = $j.LastIndexOf('"rate_limits"')
    if ($ri -ge 0) {
        $r = $j.Substring($ri + 13); $parts = @()
        foreach ($wd in @(@('five_hour', 300), @('seven_day', 10080))) {
            $k = [regex]::Match($r, '"' + $wd[0] + '"\s*:\s*'); if (-not $k.Success) { continue }
            $o = $r.Substring($k.Index + $k.Length); $e = $o.IndexOf('}'); if ($e -ge 0) { $o = $o.Substring(0, $e) }
            $pm2 = [regex]::Match($o, '"used_percentage"\s*:\s*([0-9]+(\.[0-9]+)?)'); if (-not $pm2.Success) { continue }
            $pp = [string][long][Math]::Floor([double]::Parse($pm2.Groups[1].Value, [Globalization.CultureInfo]::InvariantCulture) + 0.5)
            $t = Num-Of 'resets_at' $o
            $parts += '{"id": "' + $wd[0] + '", "pct": ' + $pp + ', "minutes": ' + $wd[1] + ', "resets_at": ' + $(if ($t) { $t + '000' } else { 'null' }) + '}'
        }
        if ($parts.Count -gt 0) { $lim = '{"at": ' + [DateTimeOffset]::UtcNow.ToUnixTimeSeconds() + '000, "windows": [' + ($parts -join ', ') + ']}' }
    }
    $cp = Claude-Pid
    if ($cp) {
        try {
            Ensure-Dir $CtxDir
            # the paths as Claude wrote them (already JSON text)
            $line = '{"pid": ' + $cp + ', "session": ' + (Json-S $sid) + ', "used": ' + $(if ($u) { $u } else { 'null' }) + ', "window": ' + $(if ($w) { $w } else { 'null' }) + ', "pct": ' + $(if ($pct) { $pct } else { 'null' }) + ', "model": ' + (Json-S $model) + ', "transcript": "' + $tp + '", "cwd": "' + $cwd + "`"}`n"
            $tmp = Join-Path $CtxDir ".claude-$cp.$PID"; [IO.File]::WriteAllText($tmp, $line, (New-Object Text.UTF8Encoding $false))
            Move-Over $tmp (Join-Path $CtxDir "claude-$cp.json")
        } catch { if ($tmp) { Remove-Item -LiteralPath $tmp -Force -ErrorAction SilentlyContinue } }
    }
    # the account's usage limits, whichever Claude saw them last (kit usage)
    if ($lim) {
        try {
            Ensure-Dir $CtxDir
            $tmp = Join-Path $CtxDir ".claude-usage.$PID"; [IO.File]::WriteAllText($tmp, "$lim`n", (New-Object Text.UTF8Encoding $false))
            Move-Over $tmp (Join-Path $CtxDir 'claude-usage.json')
        } catch { if ($tmp) { Remove-Item -LiteralPath $tmp -Force -ErrorAction SilentlyContinue } }
    }
    $sf = Join-Path $ClaudeDir 'settings.json'; $st = ''
    if (Test-Path -LiteralPath $sf -PathType Leaf) { try { $st = Read-Text $sf } catch { } }
    if ($st.Contains('autoCompactWindow')) { $sw = Setting-Window $model; if ($sw -and $sw -cne $w -and $u) { $w = $sw; $pct = Ctx-Pct $u $w } }
    if (-not $pct -and $u -and $w -and [long]$w -gt 0) { $pct = Ctx-Pct $u $w }
    $nm = if ($name) { $name } else { 'Claude' }
    $uk = if ($u) { [long]$u } else { 0 }
    if ($pct -and $w) { [Console]::Out.Write("$nm · context $pct%（$([long][Math]::Floor($uk / 1000))k / $([long][Math]::Floor([long]$w / 1000))k）`n") } else { [Console]::Out.Write("$nm`n") }
}
$script:HandoffAt = @(80, 90)   # the context's % at which Claude is told (once each) to write HANDOFF.md before going on
function Cmd-SubagentHook { # Claude's SubagentStop hook: kit event on subagent-<its agent_id> done (as unix/kit's cmd_subagent_hook). Says nothing
    $in = Read-Stdin; $k = ((Str-Of 'agent_id' $in).ToLowerInvariant() -replace '[^a-z0-9-]', ''); if (-not $k) { return }
    $k = "subagent-$k"; if ($k.Length -gt 40) { $k = $k.Substring(0, 40) }   # (on:'s key: a-z 0-9 -, 40 at most)
    if (-not (Office-Get 'tasks') -or $env:KIT_TASKS_HERE) {          # the cards here and none waits for it: not even kept (each sub-agent of each tab)
        if (-not @(Task-Cards 'event' @(Task-Ids) $false 0 '' '' 7200 @('', '', '') @('on', $k, '')).Count) { return } }
    $sv = @($script:JsonOut, $script:Quiet, $script:WarnOff, $script:DieThrow); $script:JsonOut = $false; $script:Quiet = $true; $script:WarnOff = $true; $script:DieThrow = $true
    $co = [Console]::Out; [Console]::SetOut([IO.TextWriter]::Null)
    try { $null = Cmd-Event @('on', $k, 'done', '--note', (Str-Of 'agent_type' $in)) } catch { } finally { [Console]::SetOut($co); $script:JsonOut = $sv[0]; $script:Quiet = $sv[1]; $script:WarnOff = $sv[2]; $script:DieThrow = $sv[3] }
}
function Cmd-HandoffHook { # Claude's (and Codex's) UserPromptSubmit hook (as unix/kit's): what Handoff-Ctx and Card-Nudge have to say, as one context
    Herdr-State 'working'
    $in = Read-Stdin; $t = [string](Handoff-Ctx $in); $n = [string](Card-Nudge $in); Card-Hc $in
    if ($t -and $n) { $t = "$t $n" } elseif ($n) { $t = $n }
    if ($t) { [Console]::Out.Write('{"hookSpecificOutput":{"hookEventName":"UserPromptSubmit","additionalContext":' + (Json-S $t) + "}}`n") }
}
function Card-Hc([string]$in) { # each hc message in the prompt naming a card (<hc from="A">[#ch #N] ...) kept on card N, from A to this tab
    # (an hc line, sent to no one): the card's thread is the order things were said in (as unix/kit's card_hc; here in turn, not in the background)
    if (-not $in.Contains('<hc from=\"')) { return }
    $p = ''; try { $p = [string]($in | ConvertFrom-Json).prompt } catch { return }
    $ht = Here-Tab; if (-not $ht[0]) { return }
    $me = if (-not $env:KIT_TASKS_HERE -and (Office-Get 'tasks')) { Office-Get 'machine' } else { '' }
    foreach ($m in [regex]::Matches($p, '<hc from="([A-Za-z0-9._/-]+)">([\s\S]*?)(?:</hc>|(?=<hc from=")|\z)')) {
        $f = $m.Groups[1].Value; $b = ($m.Groups[2].Value -replace '[\t\r\n]+', ' ').TrimEnd(' ')
        $c = [regex]::Match($b, '^\[#[^\] ]+ #([0-9]+)\]'); if (-not $c.Success) { continue }
        if ($b.Length -gt 1400) { $b = $b.Substring(0, 1400) }
        if ($me -and -not $f.Contains('/')) { $f = "$me/$f" }
        $sv = $script:DieThrow; $q = $script:Quiet; $script:DieThrow = $true; $script:Quiet = $true
        try { $null = Cmd-Task @('say', $c.Groups[1].Value, '--kind', 'hc', '--to', $f, '--', $b) } catch { } finally { $script:DieThrow = $sv; $script:Quiet = $q }
    }
}
function Card-Nudge([string]$in) { # the user's own words (not an hc message or a notice) in a kit tab, at most once an hour: a new thing gets its own card (#90)
    $id = [string]$env:HC_TERMINAL_ID; if ($id -cnotmatch '^[A-Za-z0-9_][A-Za-z0-9._-]{0,63}\z') { return '' }
    $p = Str-Of 'prompt' $in; if (-not $p -or $p -match '^[<（\[/]') { return '' }
    $d = Tab-Dir $id; if (-not (Test-Path -LiteralPath (Join-Path $d 'tab.tsv'))) { return '' }
    $now = [DateTimeOffset]::UtcNow.ToUnixTimeSeconds(); $m = 0L; if ([long]::TryParse((Tab-Get $d 'cardnudge'), [ref]$m) -and $now - $m -lt 3600) { return '' }
    try { Tab-Set $d 'cardnudge' "$now" } catch { return '' }
    'kit: the user just typed this. If it is a new problem or a new thing to do, open a card for it first (kit task new "…" --channel <channel>) instead of adding it to a card about something else: one card for one thing. If it belongs to a card you are on, go on.'
}
function Handoff-Ctx([string]$in) { # the context nearly full -> tell the agent, once at each of HandoffAt, to write HANDOFF.md and its kit note
    # before going on; below the first: forgotten (as unix/kit's handoff_ctx)
    # Codex (its hooks.json, the same hook): what it hands over has its rollout (transcript_path): its last token_count
    $sid = (Str-Of 'session_id' $in) -replace '[^A-Za-z0-9-]', ''
    $tp = Ctx-Unjs (Str-Of 'transcript_path' $in)
    if ($tp -and ((Ctx-Under $tp (Join-Path $OmpDir 'sessions')) -or $tp -match '[\\/]\.omp[\\/]agent[\\/]sessions[\\/].*\.jsonl$')) {   # omp (kit's hook module)
        if (-not (Test-Path -LiteralPath $tp -PathType Leaf)) { return }
        $cp = $sid; $j = Omp-Ctx '' '' $tp; $u = Num-Of 'used' $j; $w = Num-Of 'window' $j; $p1 = Num-Of 'pct' $j
        if (-not $u -or -not $w -or -not $p1 -or [long]$w -le 0) { return }
        $pct = [long]$p1
    } elseif ($tp -match '[\\/]\.codex[\\/]sessions[\\/]' -or $tp -match '[\\/]sessions[\\/].*[\\/]rollout-[^\\/]*\.jsonl$') {
        if (-not (Test-Path -LiteralPath $tp -PathType Leaf)) { return }
        $cp = $sid; $line = ''
        $o = Ctx-Open $tp $CtxTail
        if ($o) { try { while ($null -ne ($x = $o[0].ReadLine())) { if ($x.Contains('"token_count"') -and $x.Contains('"last_token_usage"')) { $line = $x } } } finally { $o[0].Dispose() } }
        $u = Num-Of 'total_tokens' (After-Key 'last_token_usage' $line); $w = Num-Of 'model_context_window' $line
        if (-not $u -or -not $w -or [long]$w -le 0) { return }
        $pct = [long](Codex-Pct ([long]$u) ([long]$w))
    } else {
        # by its session in the status line's records: Claude-Pid asks WMI, which some accounts wait 5 s on and are
        # refused (Claude's 5 s hook timeout); the newest record of that session, or the pid's when Claude gives none
        $f = $null; $cp = ''
        if ($sid) {
            $f = @(Get-ChildItem -LiteralPath $CtxDir -Filter 'claude-*.json' -File -ErrorAction SilentlyContinue | Sort-Object LastWriteTime -Descending |
                Where-Object { (Read-Text $_.FullName).Contains('"session": "' + $sid + '"') } | Select-Object -First 1 | ForEach-Object { $_.FullName })[0]
            if (-not $f) { return }
        } else { $cp = Claude-Pid; if (-not $cp) { return }; $f = Join-Path $CtxDir "claude-$cp.json" }
        if (-not (Test-Path -LiteralPath $f -PathType Leaf)) { return }
        $j = Read-Text $f; $u = Num-Of 'used' $j; $m = Str-Of 'model' $j; $w = Setting-Window $m
        if (-not $w) { $w = Num-Of 'window' $j }
        if (-not $u -or -not $w -or [long]$w -le 0) { return }
        $pct = [long](Ctx-Pct $u $w)
    }
    $lvl = 0
    foreach ($a in $HandoffAt) { if ($pct -ge $a) { $lvl = $a } }
    $mark = Join-Path $CtxDir ("handoff-" + $(if ($sid) { $sid } else { $cp }))
    if ($lvl -eq 0) { if (Test-Path -LiteralPath $mark) { Remove-Item -LiteralPath $mark -Force -ErrorAction SilentlyContinue }; return }
    $told = 0; if (Test-Path -LiteralPath $mark) { [void][int]::TryParse((Read-Text $mark).Trim(), [ref]$told) }
    if ($told -ge $lvl) { return }
    try { [void](New-Item -ItemType Directory -Path $CtxDir -Force -ErrorAction Stop); [IO.File]::WriteAllText($mark, "$lvl`n") } catch { return }
    Get-ChildItem -LiteralPath $CtxDir -Filter 'handoff-*' -File -ErrorAction SilentlyContinue | Where-Object { $_.LastWriteTime -lt (Get-Date).AddDays(-7) } | Remove-Item -Force -ErrorAction SilentlyContinue
    $msg = "kit: this conversation's context is ${pct}% full ($([long][Math]::Floor([long]$u / 1000))k of $([long][Math]::Floor([long]$w / 1000))k tokens). Before the next step: write or update HANDOFF.md in the project folder (what is done, what is next, open questions, how to check it), run kit note with where you are and what is next, and tell the user, in their language, that the context is nearly full: a new session can carry on from HANDOFF.md and kit note --history, or they can /compact. Then go on with what the user asked."
    $msg
}
# A log can be hundreds of MB: kit reads its last 8 MB (all of it only when those have nothing to go by), line by line
# from a seek, never the whole file into memory.
$script:CtxTail = [long]8388608; if ("$env:KIT_CTX_TAIL" -match '^[0-9]+$') { $script:CtxTail = [long]$env:KIT_CTX_TAIL }
function Ctx-Open([string]$f, [long]$n) { # @(reader, cut): at the first whole line of the last N bytes of F (0: all of it); $null if unreadable
    try {
        $fs = New-Object IO.FileStream($f, [IO.FileMode]::Open, [IO.FileAccess]::Read, ([IO.FileShare]::ReadWrite -bor [IO.FileShare]::Delete))
        $cut = ($n -gt 0 -and $fs.Length -gt $n)
        if ($cut) { [void]$fs.Seek(-$n, [IO.SeekOrigin]::End) }
        $r = New-Object IO.StreamReader($fs, $Utf8)
        if ($cut) { [void]$r.ReadLine() }                         # (cut off in the middle)
        , @($r, $cut)
    } catch { $null }
}
function Newest-Files([string]$dir, [string]$filter) { # files called FILTER under DIR changed in the last 7 days, newest first (40 at most)
    if (-not (Test-Path -LiteralPath $dir)) { return @() }
    $since = (Get-Date).AddDays(-7)
    @(Get-ChildItem -LiteralPath $dir -Recurse -File -Filter $filter -ErrorAction SilentlyContinue | Where-Object { $_.LastWriteTime -gt $since } | Sort-Object LastWriteTime -Descending | Select-Object -First 40 | ForEach-Object { $_.FullName })
}
function Claude-Scan([string]$f, [long]$n) { # the last reply with its usage (not one Claude Code made itself: "<synthetic>", usage 0) and the last compaction
    $o = Ctx-Open $f $n; $a = ''; $an = 0; $c = ''; $cn = 0; $i = 0
    if ($o) {
        try {
            while ($null -ne ($l = $o[0].ReadLine())) {
                $i++
                if ($l.Contains('"type":"assistant"') -and $l.Contains('"usage"') -and -not $l.Contains('"model":"<synthetic>"')) { $a = $l; $an = $i }
                if ($l.Contains('"compact_boundary"')) { $c = $l; $cn = $i }
            }
        } finally { $o[0].Dispose() }
    }
    $which = if ($cn -gt $an) { 'cut' } elseif ($an) { 'reply' } elseif ($o -and $o[1]) { 'more' } else { '' }
    @{ which = $which; a = $a; c = $c }
}
function Claude-Ctx([string]$cpid, [string]$cwd) {
    $f = Claude-Record $cpid
    if ($f) {
        # the window: what settings.json tells Claude Code (autoCompactWindow, as its own /context shows), else Claude's
        $j = Read-Text $f; $m = Str-Of 'model' $j; $w = Setting-Window $m; if (-not $w) { $w = Num-Of 'window' $j }
        $tf = Ctx-Unjs (Str-Of 'transcript' $j); $script:CtxLimit = Claude-Limit $tf
        # compacted since the status line's last numbers (they change only with Claude's next reply): what is left after it
        $s = if ($tf -and (Test-Path -LiteralPath $tf)) { Claude-Scan $tf 1048576 } else { $null }
        try {
            if ($s -and $s.which -eq 'cut') { return Ctx-Json 'claude' (Num-Of 'postTokens' $s.c) $w 'compacted' $m }
            return Ctx-Json 'claude' (Num-Of 'used' $j) $w 'statusline' $m
        } finally { $script:CtxLimit = '' }
    }
    # its own transcript (Claude-Where: the pid's session), not just the newest of its folder: two Claudes in one
    # folder would read each other's
    $tf = ''
    if ($cpid) { $wh = Claude-Where $cpid $cwd; if ($wh -and $wh[2]) { $tf = $wh[2] } }
    if (-not $tf) {
        if (-not $cwd) { return Ctx-Json 'claude' '' '' '' '' }
        $d = Join-Path (Join-Path $ClaudeDir 'projects') ($cwd -replace '[^A-Za-z0-9]', '-')
        $t = @(if (Test-Path -LiteralPath $d) { Get-ChildItem -LiteralPath $d -Filter '*.jsonl' -File | Sort-Object LastWriteTime -Descending | Select-Object -First 1 })
        if ($t.Count -eq 0) { return Ctx-Json 'claude' '' '' '' '' }
        $tf = $t[0].FullName
    }
    $s = Claude-Scan $tf $CtxTail; if ($s.which -eq 'more') { $s = Claude-Scan $tf 0 }
    $m = Str-Of 'model' $s.a; $w = Model-Window $m
    $script:CtxLimit = Claude-Limit $tf
    try {
        if ($s.which -eq 'cut') { return Ctx-Json 'claude' (Num-Of 'postTokens' $s.c) $w 'transcript' $m }
        if (-not $s.a) { return Ctx-Json 'claude' '' '' 'transcript' '' }
        Ctx-Json 'claude' ([string](Sum-Of (After-Key 'usage' $s.a) @('input_tokens', 'cache_creation_input_tokens', 'cache_read_input_tokens'))) $w 'transcript' $m
    } finally { $script:CtxLimit = '' }
}
function Codex-Pct([long]$u, [long]$w) { # Codex's own "% context left" turned into % used (12000 tokens are its baseline)
    $b = 12000; if ($w -le $b) { return '100' }
    $e = $w - $b; $used = [Math]::Max([long]0, $u - $b); $rem = [Math]::Max([long]0, $e - $used)
    [string](100 - [long][Math]::Floor(($rem * 100 + [Math]::Floor($e / 2)) / $e))
}
function Codex-Last([string]$f, [long]$n) { # its last token_count and turn_context
    $o = Ctx-Open $f $n; $t = ''; $c = ''
    if ($o) {
        try {
            while ($null -ne ($l = $o[0].ReadLine())) {
                if ($l.Contains('"token_count"') -and $l.Contains('"last_token_usage"')) { $t = $l }
                if ($l.Contains('"turn_context"')) { $c = $l }
            }
        } finally { $o[0].Dispose() }
    }
    @{ which = $(if ((-not $t -or -not $c) -and $o -and $o[1]) { 'more' } else { 'ok' }); t = $t; c = $c }
}
# A Codex that stopped at its plan's usage limit: its last rate_limits (in a token_count) says rate_limit_reached
# (or the workspace's usage_limit_reached); until when: the reset of its fullest window (primary, secondary). Going on
# (a new turn, your next message, a rate_limits not reached) clears it. Credits run out has no reset: not counted.
function Codex-Limit([string]$f) { # "UNTIL_SECONDS KIND", else ''
    $o = Ctx-Open $f 1048576; $l = ''; $ln = 0; $an = 0; $i = 0
    if (-not $o) { return '' }
    try {
        while ($null -ne ($x = $o[0].ReadLine())) {
            $i++
            if ($x.Contains('"rate_limits":{')) {
                if ($x.Contains('"rate_limit_reached_type":"rate_limit_reached"') -or $x -cmatch '"rate_limit_reached_type":"[a-z_]*usage_limit_reached"') { $l = $x; $ln = $i } else { $an = $i }
                continue
            }
            if ($x.Contains('"type":"task_started"') -or $x.Contains('"type":"user_message"')) { $an = $i }
        }
    } finally { $o[0].Dispose() }
    if (-not $ln -or $ln -lt $an) { return '' }
    $r = $l.Substring($l.IndexOf('"rate_limits":{')); $bp = [double]-1; $bt = ''; $bm = [long]0
    foreach ($wn in 'primary', 'secondary') {
        $k = '"' + $wn + '":{'; $p = $r.IndexOf($k); if ($p -lt 0) { continue }
        $o2 = $r.Substring($p + $k.Length); $e = $o2.IndexOf('}'); if ($e -ge 0) { $o2 = $o2.Substring(0, $e) }
        $t = [regex]::Match($o2, '"resets_at":([0-9]+)'); if (-not $t.Success) { continue }
        $pc = [regex]::Match($o2, '"used_percent":([0-9.]+)'); $pc = if ($pc.Success) { [double]::Parse($pc.Groups[1].Value, [Globalization.CultureInfo]::InvariantCulture) } else { [double]0 }
        $mi = [regex]::Match($o2, '"window_minutes":([0-9]+)'); $mi = if ($mi.Success) { [long]$mi.Groups[1].Value } else { [long]0 }
        if ($pc -gt $bp -or ($pc -eq $bp -and [long]$t.Groups[1].Value -gt [long]$bt)) { $bp = $pc; $bt = $t.Groups[1].Value; $bm = $mi }
    }
    if ($bp -lt 0) { return '' }
    $kind = if ($bm -eq 300) { 'five_hour' } elseif ($bm -eq 10080) { 'seven_day' } elseif ($bm -ge 40000 -and $bm -le 45000) { 'monthly' } else { 'limit' }
    $bt + ' ' + $kind
}
function Codex-Ctx([string]$cwd, [string]$cpid = '') { # that Codex's rollout (Codex-Rollout)
    $f = Codex-Rollout $cwd $cpid
    if (-not $f) { return Ctx-Json 'codex' '' '' '' '' }
    $s = Codex-Last $f $CtxTail; if ($s.which -eq 'more') { $s = Codex-Last $f 0 }
    $m = Str-Of 'model' $s.c
    $script:CtxLimit = Codex-Limit $f
    try {
        if (-not $s.t) { return Ctx-Json 'codex' '' '' 'rollout' $m }
        $u = Num-Of 'total_tokens' (After-Key 'last_token_usage' $s.t); $w = Num-Of 'model_context_window' $s.t
        Ctx-Json 'codex' $u $w 'rollout' $m $(if ($u -and $w) { Codex-Pct ([long]$u) ([long]$w) } else { '' })
    } finally { $script:CtxLimit = '' }
}
function Omp-Window([string]$m) {
    $db = Join-Path $OmpDir 'models.db'; $w = ''
    $prov = ($m -split '/', 2)[0]; $id = if ($m.Contains('/')) { ($m -split '/', 2)[1] } else { $m }
    if ((Test-Path -LiteralPath $db) -and (Get-Command sqlite3 -ErrorAction SilentlyContinue) -and ($m -notmatch "'")) {
        $q = "select json_extract(m.value,'`$.contextWindow') from model_cache, json_each(models) m where (provider_id = '$prov' or provider_id like '${prov}:%') and json_extract(m.value,'`$.id') = '$id' limit 1"
        $w = "$(& sqlite3 -readonly "file:$($db.Replace('\', '/'))?mode=ro" $q 2>$null)".Trim()
    }
    if ($w -match '^[0-9]+$') { $w } else { Model-Size $id }   # (not Claude Code's settings.json: omp does not read it)
}
$script:TextRx = [regex]'"text":"(?:[^"\\]|\\.)*"'
function Omp-Scan([string]$f, [long]$n) {
    # the last finished reply, the last compaction, the last model change; and like omp's own footer, what came after
    # that reply (tool results, your next message): their text at about 4 bytes a token, each image about 1600 tokens
    # (only the message itself: what omp keeps for its screen, "details", is not sent to the model)
    $o = Ctx-Open $f $n; $a = ''; $an = 0; $c = ''; $cn = 0; $m = ''; $tb = [long]0; $im = [long]0; $i = 0
    if ($o) {
        try {
            while ($null -ne ($l = $o[0].ReadLine())) {
                $i++
                if ($l.Contains('"role":"assistant"') -and -not $l.Contains('"stopReason":"aborted"') -and -not $l.Contains('"stopReason":"error"')) { $a = $l; $an = $i; $tb = [long]0; $im = [long]0; continue }
                if ($l.Contains('"type":"compaction"') -or $l.Contains('"type":"reset_boundary"')) { $c = $l; $cn = $i }
                if ($l.Contains('"type":"model_change"')) { $m = $l }
                if ($an -and $l.Contains('"type":"message"')) {
                    $s = $l; $k = $s.IndexOf(',"details":', [StringComparison]::Ordinal); if ($k -ge 0) { $s = $s.Substring(0, $k) }
                    $x = 0; while (($x = $s.IndexOf('"type":"image"', $x, [StringComparison]::Ordinal)) -ge 0) { $im++; $x += 14 }
                    foreach ($t in $TextRx.Matches($s)) { $tb += $Utf8.GetByteCount($t.Value) - 9 }
                }
            }
        } finally { $o[0].Dispose() }
    }
    $which = if ($cn -gt $an) { 'cut' } elseif ($an) { 'reply' } elseif ($o -and $o[1]) { 'more' } else { '' }
    @{ which = $which; a = $a; c = $c; m = $m; tb = $tb; im = $im }
}
function Omp-Ctx([string]$opid, [string]$cwd, [string]$sf = '') { # that omp's session (Omp-Session), or SF
    $f = if ($sf) { $sf } else { Omp-Session $opid $cwd }
    if (-not $f -or -not (Test-Path -LiteralPath $f -PathType Leaf)) { return Ctx-Json 'omp' '' '' '' '' }
    $s = Omp-Scan $f $CtxTail; if ($s.which -eq 'more') { $s = Omp-Scan $f 0 }
    $m = Str-Of 'model' $s.m
    if ($s.a -and -not $m) { $m = (Str-Of 'provider' $s.a) + '/' + (Str-Of 'model' $s.a) }
    $w = if ($m) { Omp-Window $m } else { '' }
    if ($s.which -eq 'cut') { return Ctx-Json 'omp' (Num-Of 'tokensAfter' $s.c) $w 'session' $m }
    if (-not $s.a) { return Ctx-Json 'omp' '' $w 'session' $m }
    $u = Num-Of 'promptTokens' (After-Key 'contextSnapshot' $s.a)
    if (-not $u) { $u = [string](Sum-Of (After-Key 'usage' $s.a) @('input', 'cacheRead', 'cacheWrite')) }
    $rm = Num-Of 'historyRewriteTokensRemoved' $s.a
    if ($rm) { $u = [string][Math]::Max([long]0, [long]$u - [long]$rm) }
    $u = [string]([long]$u + [long][Math]::Floor($s.tb / 4) + $s.im * 1600)
    Ctx-Json 'omp' $u $w 'session' $m
}
function Omp-Started([string]$opid, [string]$want) { # with no terminal to go by (as on Windows), the session of that folder
    # (WANT: its "cwd") the process started: written since it started, named from a minute before its start to 5 minutes
    # after ('' if none; as unix/kit's omp_started)
    try { $st = (Get-Process -Id ([int]$opid) -ErrorAction Stop).StartTime } catch { return '' }
    $d = Join-Path $OmpDir 'sessions'; if (-not $st -or -not (Test-Path -LiteralPath $d -PathType Container)) { return '' }
    $su = $st.ToUniversalTime(); $t0 = $su.AddSeconds(-60).ToString('yyyy-MM-ddTHH-mm-ss'); $t1 = $su.AddSeconds(300).ToString('yyyy-MM-ddTHH-mm-ss')
    $since = $st.AddMinutes(-2); $best = ''; $bn = ''
    foreach ($x in @(Get-ChildItem -LiteralPath $d -Recurse -File -Filter '*.jsonl' -ErrorAction SilentlyContinue | Where-Object { $_.LastWriteTime -ge $since })) {
        $n = $x.Name; if ($n.Length -lt 19) { continue }; $n = $n.Substring(0, 19)
        if ([string]::CompareOrdinal($n, $t0) -lt 0 -or [string]::CompareOrdinal($n, $t1) -gt 0) { continue }
        if ($bn -and [string]::CompareOrdinal($n, $bn) -ge 0) { continue }
        if (@(Get-Content -LiteralPath $x.FullName -TotalCount 3 -Encoding UTF8 | Where-Object { $_.Contains('"type":"session"') -and $_.Contains($want) }).Count -gt 0) { $best = $x.FullName; $bn = $n }
    }
    $best
}
function Omp-Session([string]$opid, [string]$cwd) { # the session its terminal points at, else the one it started (Omp-Started),
    # else the newest of that folder ('' if none)
    $f = ''
    if (-not $OnWindows -and $opid) {
        $tty = "$(& ps -o tty= -p $opid 2>$null)".Trim() -replace '^/dev/', '' -replace '/', '-'
        if ($tty -and $tty -notmatch '^\?+$') { $bc = Join-Path (Join-Path $OmpDir 'terminal-sessions') $tty; if (Test-Path -LiteralPath $bc) { $f = "$(@(Get-Content -LiteralPath $bc -TotalCount 2 -Encoding UTF8)[1])" } }
    }
    if (-not $f -or -not (Test-Path -LiteralPath $f)) {
        $f = ''
        if ($cwd) {
            $want = '"cwd":' + (Json-S $cwd)
            if ($opid) { $f = Omp-Started $opid $want }
            if (-not $f) { foreach ($x in Newest-Files (Join-Path $OmpDir 'sessions') '*.jsonl') {
                if (@(Get-Content -LiteralPath $x -TotalCount 3 -Encoding UTF8 | Where-Object { $_.Contains('"type":"session"') -and $_.Contains($want) }).Count -gt 0) { $f = $x; break }
            } }
        }
    }
    $f
}
function Agent-Guess([string]$cpid, [string]$tool, [string]$dir) { # @(tool, folder): TOOL, else guessed from the process
    # (claude|codex|omp); DIR, else the process's folder (for kit context and kit files)
    if (-not $tool) {
        $pa = Proc-Args ([int]$cpid)
        if ($pa) { $w = @($pa.Trim() -split '\s+'); $s2 = ($w[0] + ':' + $(if ($w.Count -gt 1) { $w[1] } else { '' }))
            $b = ($w[0].Trim('"') -split '[\\/]')[-1]
            if ($b -like 'claude*' -or $s2 -match ':.*claude') { $tool = 'claude' } elseif ($b -like 'codex*' -or $s2 -match ':.*codex') { $tool = 'codex' } elseif ($b -like 'omp*' -or $s2 -match ':.*omp') { $tool = 'omp' } }
    }
    if ($tool -ceq 'claude-code') { $tool = 'claude' } elseif ($tool -ceq 'pi') { $tool = 'omp' }
    if (-not $dir) { $dir = Proc-Cwd ([int]$cpid) }
    , @($tool, $dir)
}
# kit usage: the account's plan usage (the same JSON as unix/kit's): {"claude": U | null, "codex": U | null},
# U = {"at": ms | null, "windows": [{"id", "pct", "minutes", "resets_at": ms | null}]}. Claude: what kit's statusLine last
# saw; Codex: the last rate_limits in the newest rollout (primary, secondary). Only numbers are read.
function Codex-Usage([string]$f) {
    $o = Ctx-Open $f 1048576; $l = ''
    if (-not $o) { return '' }
    try { while ($null -ne ($x = $o[0].ReadLine())) { if ($x.Contains('"rate_limits"') -and $x.Contains('"used_percent"')) { $l = $x } } } finally { $o[0].Dispose() }
    if (-not $l) { return '' }
    $r = $l.Substring($l.IndexOf('"rate_limits"')); $parts = @()
    foreach ($wd in @('primary', 'secondary')) {
        $k = '"' + $wd + '":{'; $p = $r.IndexOf($k); if ($p -lt 0) { continue }
        $o2 = $r.Substring($p + $k.Length); $e = $o2.IndexOf('}'); if ($e -ge 0) { $o2 = $o2.Substring(0, $e) }
        $pm = [regex]::Match($o2, '"used_percent":([0-9.]+)'); if (-not $pm.Success) { continue }
        $pc = [string][long][Math]::Floor([double]::Parse($pm.Groups[1].Value, [Globalization.CultureInfo]::InvariantCulture) + 0.5)
        $mi = [regex]::Match($o2, '"window_minutes":([0-9]+)'); $t = [regex]::Match($o2, '"resets_at":([0-9]+)')
        $parts += '{"id": "' + $wd + '", "pct": ' + $pc + ', "minutes": ' + $(if ($mi.Success) { $mi.Groups[1].Value } else { 'null' }) + ', "resets_at": ' + $(if ($t.Success) { $t.Groups[1].Value + '000' } else { 'null' }) + '}'
    }
    if ($parts.Count -eq 0) { return '' }
    '{"at": null, "windows": [' + ($parts -join ', ') + ']}'
}
function Omp-UsageParse([string]$f) { # `omp usage --json` -> {"<provider>": U, ...} ('' if it has none; as unix/kit's omp_usage_parse)
    $lv = Json-LeavesOf $f; if ($null -eq $lv) { return '' }
    $pv = @{}; $at = @{}; $ro = New-List; $lo = @{}; $val = @{}; $inv = [Globalization.CultureInfo]::InvariantCulture
    foreach ($l in $lv) {
        if ($l.Count -lt 4 -or $l[0] -cne 'reports' -or $l[1] -notmatch '^[0-9]+\z') { continue }
        $r = $l[1]
        if ($l[2] -ceq 'provider') { $v = $l[3].Replace('"', ''); if ($v -cmatch '^[a-z0-9][a-z0-9._-]*\z') { $pv[$r] = $v }; if (-not $ro.Contains($r)) { $ro.Add($r) }; continue }
        if ($l[2] -ceq 'fetchedAt' -and $l[3] -match '^[0-9]+\z') { $at[$r] = $l[3]; continue }
        if ($l[2] -cne 'limits' -or $l.Count -lt 6 -or $l[3] -notmatch '^[0-9]+\z') { continue }
        $k = "$r`t$($l[3])"; if (-not $lo.ContainsKey($r)) { $lo[$r] = New-List }; if (-not $lo[$r].Contains($l[3])) { $lo[$r].Add($l[3]) }
        $val["$k`t$(($l[4..($l.Count - 2)]) -join '.')"] = $l[$l.Count - 1]
    }
    $out = New-List
    foreach ($r in $ro) {
        if (-not $pv.ContainsKey($r) -or -not $lo.ContainsKey($r)) { continue }
        $w = New-List
        foreach ($i in $lo[$r]) {
            $k = "$r`t$i"; $id = "$($val["$k`tid"])".Replace('"', ''); $pre = $pv[$r] + ':'; if ($id.StartsWith($pre, $Ord)) { $id = $id.Substring($pre.Length) }
            if ($id -cnotmatch '^[A-Za-z0-9:_.-]+\z') { continue }
            $fr = "$($val["$k`tamount.usedFraction"])"; if ($fr -notmatch '^[0-9.]+\z') { continue }
            $ms = "$($val["$k`twindow.durationMs"])"; $mi = if ($ms -match '^[0-9]+\z') { [string][Math]::Floor([double]::Parse($ms, $inv) / 60000) } else { 'null' }
            $t = "$($val["$k`twindow.resetsAt"])"; if ($t -notmatch '^[0-9]+\z') { $t = 'null' }
            $w.Add('{"id": "' + $id + '", "pct": ' + [string][Math]::Floor([double]::Parse($fr, $inv) * 100 + 0.5) + ', "minutes": ' + $mi + ', "resets_at": ' + $t + '}')
        }
        if ($w.Count -gt 0) { $out.Add('"' + $pv[$r] + '": {"at": ' + $(if ($at.ContainsKey($r)) { $at[$r] } else { 'null' }) + ', "windows": [' + ($w -join ', ') + ']}') }
    }
    if ($out.Count -eq 0) { return '' }
    '{' + ($out -join ', ') + '}'
}
function Omp-UsageRefresh { # in the background (kit usage --omp-refresh): ask omp, keep the numbers (one at a time)
    $f = Join-Path $CtxDir 'omp-usage.json'; $lock = Join-Path $CtxDir 'omp-usage.lock'
    if ((Test-Path -LiteralPath $lock) -and (Get-Item -LiteralPath $lock).LastWriteTime -lt (Get-Date).AddMinutes(-2)) { Remove-Item -LiteralPath $lock -Force -Recurse -ErrorAction SilentlyContinue }
    try { [void](New-Item -ItemType Directory -Path $CtxDir -Force -ErrorAction Stop); [void](New-Item -ItemType Directory -Path $lock -ErrorAction Stop) } catch { return }
    try {
        $raw = Join-Path $lock 'raw.json'
        $o = @(& omp usage --json 2>$null)
        if ($LASTEXITCODE -eq 0 -and $o.Count -gt 0) { Write-Text $raw (($o -join "`n") + "`n"); $j = Omp-UsageParse $raw; if ($j) { Write-Text $f ($j + "`n") } }
        if (Test-Path -LiteralPath $f) { (Get-Item -LiteralPath $f).LastWriteTime = Get-Date } else { Write-Text $f '' }
    } catch { } finally { Remove-Item -LiteralPath $lock -Force -Recurse -ErrorAction SilentlyContinue }
}
function Cmd-Usage($rest) { # kit usage : the account's plan usage, Claude, Codex and omp (JSON)
    $rest = @($rest | Where-Object { $null -ne $_ })
    if ($rest.Count -eq 1 -and $rest[0] -ceq '--omp-refresh') { Omp-UsageRefresh; return }
    if ($rest.Count -gt 0 -and -not ($rest.Count -eq 1 -and $rest[0] -ceq '--json')) { Die '用法：kit usage' }
    $c = 'null'; $cf = Join-Path $CtxDir 'claude-usage.json'
    if (Test-Path -LiteralPath $cf -PathType Leaf) { try { $c1 = @((Read-Text $cf) -split "`n")[0].TrimEnd("`r"); if ($c1.StartsWith('{') -and $c1.EndsWith('}')) { $c = $c1 } } catch { } }
    $x = ''; $nf = @(Newest-Files (Join-Path $CodexDir 'sessions') 'rollout-*.jsonl'); if ($nf.Count -gt 0) { $x = Codex-Usage $nf[0] }
    $o = 'null'
    if (Has-Omp) {
        $of = Join-Path $CtxDir 'omp-usage.json'
        if (Test-Path -LiteralPath $of -PathType Leaf) { try { $o1 = @((Read-Text $of) -split "`n")[0].TrimEnd("`r"); if ($o1.StartsWith('{') -and $o1.EndsWith('}')) { $o = $o1 } } catch { } }
        if (-not (Test-Path -LiteralPath $of -PathType Leaf) -or (Get-Item -LiteralPath $of).LastWriteTime -lt (Get-Date).AddMinutes(-5)) {
            $exe = (Get-Process -Id $PID).Path; $argline = "-NoProfile -ExecutionPolicy Bypass -File `"$PSCommandPath`" usage --omp-refresh"
            try { if ($OnWindows) { Start-Process -FilePath $exe -ArgumentList $argline -WindowStyle Hidden } else { Start-Process -FilePath $exe -ArgumentList $argline } } catch { }
        }
    }
    [Console]::Out.Write('{"claude": ' + $c + ', "codex": ' + $(if ($x) { $x } else { 'null' }) + ', "omp": ' + $o + "}`n")
}
function Claude-Parked([string]$cpid) { # the Claude process whose conversation CPID shows: a front end attached to a
    # background job (claude --bg; its sessions\<pid>.json has parkedJobId) shows that job's worker (the sessions file
    # with the same jobId, still running); else CPID
    $d = Join-Path $ClaudeDir 'sessions'; $f = Join-Path $d "$cpid.json"
    if (-not (Test-Path -LiteralPath $f -PathType Leaf)) { return $cpid }
    $j = Str-Of 'parkedJobId' (Read-Text $f)
    if ($j -cnotmatch '^[A-Za-z0-9_-]+\z') { return $cpid }
    foreach ($w in @(Get-ChildItem -LiteralPath $d -File -Filter '*.json' -ErrorAction SilentlyContinue)) {
        $p = $w.Name.Substring(0, $w.Name.Length - 5)
        if ($p -cnotmatch '^[0-9]{1,9}\z' -or (Read-Text $w.FullName) -cnotmatch ('"jobId"\s*:\s*"' + $j + '"')) { continue }
        if (Get-Process -Id ([int]$p) -ErrorAction SilentlyContinue) { return $p }
    }
    $cpid
}
function Cmd-Context($rest) { # kit context --pid PID [--tool claude|codex|omp] [--dir DIR] [--detail [--fresh]] : how full that agent's context is (JSON)
    $use = '用法：kit context --pid <pid> [--tool claude|codex|omp] [--dir 資料夾] [--detail [--fresh]]'
    $rest = @($rest); $cpid = ''; $tool = ''; $dir = ''; $detail = $false; $fresh = $false
    for ($i = 0; $i -lt $rest.Count; $i++) {
        $a = [string]$rest[$i]
        if ($a -ceq '--detail') { $detail = $true; continue }
        if ($a -ceq '--fresh') { $fresh = $true; continue }
        if ($a -cne '--pid' -and $a -cne '--tool' -and $a -cne '--dir') { Die $use }
        if ($i + 1 -ge $rest.Count) { Die $use }
        $v = [string]$rest[++$i]
        if ($a -ceq '--pid') { $cpid = $v } elseif ($a -ceq '--tool') { $tool = $v } else { $dir = $v }
    }
    if ($cpid -cnotmatch '^[0-9]+\z') { Die $use }
    $g = Agent-Guess $cpid $tool $dir; $tool = $g[0]; $dir = $g[1]
    # an agent run as another user (sudo -i): its conversation isn't readable here; the folder's newest would be another agent's
    # That user may keep its agents' kit context --detail where this one can read it (KIT_ROOT_VIEW/context-<its agent's
    # pid>.json, from its cron): that, with user and age (s); else user, why: for the screens to say so (--detail too)
    $ou = if ($cpid -ne '1') { Other-User $cpid } else { '' }
    $ap = if ($ou) { Other-Agent $cpid $ou } else { '' }
    if ($ap) {
        $vf = Join-Path $(if ($env:KIT_ROOT_VIEW) { $env:KIT_ROOT_VIEW } else { '/var/lib/kit-root-view' }) "context-$ap.json"
        try {
            $vi = Get-Item -LiteralPath $vf -ErrorAction Stop; $age = [long]([DateTimeOffset]::UtcNow - [DateTimeOffset]$vi.LastWriteTimeUtc).TotalSeconds
            $vj = ([IO.File]::ReadAllText($vf)).Trim()
            if ($age -le 300 -and $vj.StartsWith('{') -and $vj.EndsWith('}')) { [Console]::Out.Write($vj.Substring(0, $vj.Length - 1) + ", `"user`": $(Json-S $ou), `"age`": $age}`n"); return }
        } catch {}
    }
    if ($ou) { [Console]::Out.Write("{`"tool`": $(Json-S $tool), `"used`": null, `"window`": null, `"pct`": null, `"source`": `"`", `"model`": `"`", `"user`": $(Json-S $ou), `"why`": $(Json-S "這個 agent 用 $ou 帳號跑，這個帳號讀不到它的對話（在它自己那格用 $ou 跑 kit context 才看得到）")}`n"); return }
    # the kept numbers (and details) of processes that are gone
    if (Test-Path -LiteralPath $CtxDir) {
        foreach ($f in @(Get-ChildItem -LiteralPath $CtxDir -File -ErrorAction SilentlyContinue | Where-Object { $_.Name -clike 'claude-*.json' -or $_.Name -clike 'detail-*.json' })) {
            $p = $f.Name.Substring($f.Name.IndexOf('-') + 1); $p = $p.Substring(0, $p.Length - 5)
            if ($p -cne $cpid -and $p -cmatch '^[0-9]{1,9}\z' -and -not (Get-Process -Id ([int]$p) -ErrorAction SilentlyContinue)) { Remove-Item -LiteralPath $f.FullName -Force -ErrorAction SilentlyContinue }
        }
    }
    if ($tool -ceq 'claude') { $cpid = Claude-Parked $cpid }
    if ($detail) { Ctx-Detail $cpid $tool $dir $fresh; return }
    $out = switch ($tool) { 'claude' { Claude-Ctx $cpid $dir } 'codex' { Codex-Ctx $dir $cpid } 'omp' { Omp-Ctx $cpid $dir } default { Ctx-Json '' '' '' '' '' } }
    [Console]::Out.Write($out + "`n")
}

# ---------- kit context --detail: where the tokens go ----------
# The same JSON line as unix/kit (its comments there say what is in it and where each part comes from). Sizes are
# counted the way awk counts them there (LC_ALL=C): UTF-8 bytes of the text as it is in the file, still JSON-escaped;
# the numbers are worked out in the same order, so the answer is the same to the token.
# On Windows Claude Code gets its hooks-off setting as a file ($KIT_CONF/ctx/probe-settings.json): cmd.exe would
# mangle the quotes of a JSON argument.
$script:CtxDetailTail = [long]33554432; if ("$env:KIT_CTX_DETAIL_TAIL" -match '^[0-9]+$') { $script:CtxDetailTail = [long]$env:KIT_CTX_DETAIL_TAIL }
$script:CtxProbeInit = '{"type":"control_request","request_id":"i1","request":{"subtype":"initialize"}}'
$script:CtxProbeAsk = '{"type":"control_request","request_id":"c1","request":{"subtype":"get_context_usage"}}'
$script:Ord = [StringComparison]::Ordinal
$script:Inv = [Globalization.CultureInfo]::InvariantCulture
$script:Sep = [string][IO.Path]::DirectorySeparatorChar
$script:StrvRx = New-Object 'System.Collections.Generic.Dictionary[string,regex]'
$script:CtlRx = [regex]'[\x01-\x1f]'
$script:EscRx = [regex]'\\[nrtbf]'
$script:DataRx = [regex]'"(data|image_url)":"[^"]*"'
$script:TxtRx = [regex]'"text":"[^"\\]*(?:\\.[^"\\]*)*"'
$script:NumRx = [regex]'^[ \t\n]*[-+]?([0-9]+\.?[0-9]*|\.[0-9]+)([eE][-+]?[0-9]+)?'
$script:StrNumRx = [regex]'^[ \t\n]*[-+]?([0-9]+\.?[0-9]*|\.[0-9]+)([eE][-+]?[0-9]+)?[ \t\n]*\z'
$script:TypeRx = [regex]'"type":"[a-z_]+"'
$script:NsRx = [regex]'\{"type":"[a-z_]+","name":"'
$script:RootRx = [regex]'- `r[0-9]+` = `[^`]*`'
$script:ItemRx = [regex]'\\n- '
$script:FileRx = [regex]'\(file: [^)]*\)'
$script:OmpPartRx = [regex]'\{"type":"(text|thinking|toolCall|redactedThinking)"'
$script:McpTomlRx = [regex]'^[ \t\r\n\f\v]*\[mcp_servers\.([^\].]*)\][ \t\r\n\f\v]*\z'
$script:ClaudeSkipAt = New-Object 'System.Collections.Generic.HashSet[string]'
foreach ($x in 'skill_listing instructions deferred_tools_delta deferred_tools_record mcp_instructions_delta agent_listing_delta prompt_snapshot thinking_drop credential_org'.Split(' ')) { [void]$ClaudeSkipAt.Add($x) }
$script:CtxNm = New-Object 'System.Collections.Generic.Dictionary[string,string]'
foreach ($x in @(@('system_prompt', '系統提示'), @('system_tools', '系統工具'), @('system_tools_deferred', '系統工具（延後載入）'),
        @('mcp_tools', 'MCP 工具'), @('mcp_tools_deferred', 'MCP 工具（延後載入）'), @('mcp_instructions', 'MCP 伺服器說明'),
        @('custom_agents', '自訂 agents'), @('memory_files', '記憶檔'), @('skills', 'Skills'), @('messages', '對話訊息'),
        @('slash_commands', '斜線指令'), @('other', '其他／自上次更新以來'), @('autocompact_buffer', '自動壓縮保留區'),
        @('free_space', '可用空間'), @('instructions', '指示檔'), @('compaction', '壓縮後的摘要'),
        @('memory', '記憶檔'), @('mcp', 'MCP（依伺服器）'), @('tools', '工具（依類別）'), @('agents', '自訂 agents'),
        @('commands', '斜線指令'), @('tool_results', '工具（呼叫＋結果，依工具）'), @('attachments', '附加內容（依種類）'),
        @('msgs', '對話內容（依種類）'))) { $CtxNm[$x[0]] = $x[1] }
function New-Dict([string]$t = 'double') { New-Object "System.Collections.Generic.Dictionary[string,$t]" }
function New-List([string]$t = 'string') { , (New-Object "System.Collections.Generic.List[$t]") }
function Dict-Get($d, [string]$k, $def = 0.0) { $v = $null; if ($d.TryGetValue($k, [ref]$v)) { $v } else { $def } }
function Dict-Add($d, [string]$k, [double]$x) { $v = 0.0; [void]$d.TryGetValue($k, [ref]$v); $d[$k] = $v + $x }
function Dict-Keys($a, $b) { # the keys of A, then those of B that A does not have
    $o = New-List; foreach ($k in $a.Keys) { $o.Add($k) }; foreach ($k in $b.Keys) { if (-not $a.ContainsKey($k)) { $o.Add($k) } }; , $o
}
function Unix-Now { [long][Math]::Floor(([DateTime]::UtcNow - (New-Object DateTime 1970, 1, 1, 0, 0, 0, ([DateTimeKind]::Utc))).TotalSeconds) }
function Ctx-Strv([string]$s, [string]$k) { # the text of "K":"..." in S (still JSON-escaped)
    $rx = $null
    if (-not $StrvRx.TryGetValue($k, [ref]$rx)) { $rx = New-Object regex ('"' + [regex]::Escape($k) + '":"([^"\\]*(?:\\.[^"\\]*)*)"'); $StrvRx[$k] = $rx }
    $m = $rx.Match($s); if ($m.Success) { $m.Groups[1].Value } else { '' }
}
function Ctx-Unesc([string]$s) { # JSON escapes undone (a control character: a space)
    $s = $s.Replace('\\', [string][char]1).Replace('\"', '"').Replace('\/', '/')
    $CtlRx.Replace($EscRx.Replace($s, ' ').Replace([string][char]1, '\'), ' ')
}
function Ctx-Unjs([string]$s) { $s.Replace('\\', '\').Replace('\"', '"').Replace('\/', '/') }   # a JSON string's text as it is
function Ctx-Rnd([double]$x) { [Math]::Truncate($x + 0.5) }
function Ctx-Num([double]$x) { # a number the way awk prints it
    if ($x -eq [Math]::Truncate($x) -and [Math]::Abs($x) -lt 1e15) { return ([long]$x).ToString($Inv) }
    $x.ToString('G6', $Inv).Replace('E', 'e')
}
function Ctx-Val([string]$s) { # a text as awk takes it for a number
    $m = $NumRx.Match($s); if (-not $m.Success) { return [double]0 }
    [double]::Parse($m.Value.Trim(), [Globalization.NumberStyles]::Float, $Inv)
}
function Ctx-Imgs([string]$s) { # how many images (like unix/kit: "image" ones first, then "input_image" ones after the last)
    $n = 0; $p = 0
    while ($true) {
        $i = $s.IndexOf('"type":"image"', $p, $Ord)
        if ($i -lt 0) { $i = $s.IndexOf('"type":"input_image"', $p, $Ord) }
        if ($i -lt 0) { return $n }
        $n++; $p = $i + 12
    }
}
function Ctx-Wt([string]$s) { # a piece's tokens: its bytes / 4 (not an image's data), and 1600 an image
    $d = 0
    if ($s.Contains('"data":"') -or $s.Contains('"image_url":"')) { foreach ($m in $DataRx.Matches($s)) { $d += $Utf8.GetByteCount($m.Value) } }
    ($Utf8.GetByteCount($s) - $d) / 4 + (Ctx-Imgs $s) * 1600
}
function Ctx-Short([string]$p) { # a path with ~ for the home folder
    $h = $UserHome
    if ($h -and $p.StartsWith($h, $Ord) -and ($p.Length -eq $h.Length -or $p[$h.Length] -eq [char]'/' -or $p[$h.Length] -eq [char]'\')) { return '~' + $p.Substring($h.Length) }
    $p
}
function Ctx-Head([string]$s, [int]$n) { # the whole characters in the first N bytes of S
    if ($s.Length -gt $n) { $s = $s.Substring(0, $n) }
    while (($b = $Utf8.GetByteCount($s)) -gt $n) { $s = $s.Substring(0, $s.Length - [Math]::Max(1, [Math]::Floor(($b - $n) / 3))) }
    $s
}
function Ctx-Head80([string]$s) { $b = $Utf8.GetBytes($s); [Convert]::ToBase64String($b, 0, [Math]::Min(80, $b.Length)) }   # its first 80 bytes, to compare
function Ctx-Parts([string]$s, $rx) { # S cut right before each match of RX (what comes before the first one dropped)
    $ms = $rx.Matches($s); $o = New-List
    for ($i = 0; $i -lt $ms.Count; $i++) { $e = if ($i + 1 -lt $ms.Count) { $ms[$i + 1].Index } else { $s.Length }; $o.Add($s.Substring($ms[$i].Index, $e - $ms[$i].Index)) }
    , $o
}
$script:JsStop = [char[]]'"{}[]'
$script:JsStr = [char[]]'"\'
function Ctx-Blocks([string]$s, [int]$at) { # the objects right inside the JSON array at AT in S, whatever order their keys
    # come in -> a list of @{ t = the object's text; f = its own string fields (still escaped) }
    $o = New-Object 'System.Collections.Generic.List[object]'; $d = 0; $i = $at; $n = $s.Length; $key = ''; $cur = $null; $b0 = 0
    while ($i -lt $n) {
        $i = $s.IndexOfAny($JsStop, $i); if ($i -lt 0) { break }
        $c = $s[$i]
        if ($c -eq [char]'"') {
            $j = $i + 1
            while ($true) { $j = $s.IndexOfAny($JsStr, $j); if ($j -lt 0) { return , $o }; if ($s[$j] -eq [char]'\') { $j += 2 } else { break } }
            if ($d -eq 2 -and $null -ne $cur) {
                $v = $s.Substring($i + 1, $j - $i - 1); $k = $j + 1
                while ($k -lt $n -and [char]::IsWhiteSpace($s[$k])) { $k++ }
                if ($k -lt $n -and $s[$k] -eq [char]':') { $key = $v } elseif ($key -cne '') { $cur.f[$key] = $v; $key = '' }
            }
            $i = $j + 1; continue
        }
        if ($c -eq [char]'{' -or $c -eq [char]'[') { $d++; $key = ''; if ($d -eq 2 -and $c -eq [char]'{') { $cur = @{ t = ''; f = (New-Dict 'string') }; $b0 = $i } }
        else {
            if ($d -eq 2 -and $c -eq [char]'}' -and $null -ne $cur) { $cur.t = $s.Substring($b0, $i - $b0 + 1); $o.Add($cur); $cur = $null }
            $d--; if ($d -le 0) { break }
        }
        $i++
    }
    , $o
}
function Ctx-Size([string]$f) { # the size of a file (through a link), -1 when it is not one that can be read
    try { $fs = [IO.File]::Open($f, [IO.FileMode]::Open, [IO.FileAccess]::Read, ([IO.FileShare]::ReadWrite -bor [IO.FileShare]::Delete)); try { return [long]$fs.Length } finally { $fs.Dispose() } } catch { return [long]-1 }
}
function Ctx-Join([string]$a, [string]$n) { if ($OnWindows -and ($a.EndsWith('\', $Ord) -or $a.EndsWith('/', $Ord))) { return $a + $n }; $a + $Sep + $n }
function Ctx-SamePath([string]$a, [string]$b) {
    if ($OnWindows) { return [string]::Equals($a.Replace('/', '\').TrimEnd('\'), $b.Replace('/', '\').TrimEnd('\'), [StringComparison]::OrdinalIgnoreCase) }
    $a -ceq $b
}
function Ctx-Under([string]$p, [string]$dir) { # P is somewhere under DIR
    if (-not $p) { return $false }
    if ($OnWindows) { return $p.Replace('/', '\').StartsWith($dir.Replace('/', '\').TrimEnd('\') + '\', [StringComparison]::OrdinalIgnoreCase) }
    $p.StartsWith($dir + '/', $Ord)
}
function Ctx-Parent([string]$a) { # like dirname
    if ($OnWindows) { try { return [string][IO.Path]::GetDirectoryName($a) } catch { return '' } }
    $s = $a.TrimEnd('/'); if (-not $s) { return '/' }
    $i = $s.LastIndexOf('/'); if ($i -lt 0) { return '.' }
    $s = $s.Substring(0, $i).TrimEnd('/'); if ($s) { $s } else { '/' }
}
function Ctx-Up([string]$d) { # DIR and the folders above it up to its git root (or only DIR when it is in none), root first
    $list = New-List; $a = $d
    while ($true) {
        $list.Insert(0, $a)
        if (Test-Path -LiteralPath (Ctx-Join $a '.git')) { return , $list.ToArray() }
        if ($a -ceq '/' -or (Ctx-SamePath $a $UserHome)) { break }
        $up = Ctx-Parent $a
        if (-not $up -or $up -ceq $a) { break }
        $a = $up
    }
    , @($d)
}
function Ctx-Files([string]$note, $files, $out) { # "path TAB bytes TAB note" for each file that is there and not empty
    foreach ($f in $files) { $n = Ctx-Size $f; if ($n -gt 0) { $out.Add("$f`t$n`t$note") } }
}
function Ctx-Stream([string]$f) { # @(reader, first line or $null): a log for a detail look: all of it, or its first line and the
    # whole lines in its last KIT_CTX_DETAIL_TAIL bytes; a Claude log from its last compaction (the line Claude Code writes,
    # "subtype":"compact_boundary" as it is: what was said quotes it escaped) when that is in those bytes: before it
    # nothing counts, and a long one is mostly that
    try { $fs = New-Object IO.FileStream($f, [IO.FileMode]::Open, [IO.FileAccess]::Read, ([IO.FileShare]::ReadWrite -bor [IO.FileShare]::Delete)) } catch { return $null }
    try {
        $start = [long]0; if ($fs.Length -gt $CtxDetailTail) { $start = $fs.Length - $CtxDetailTail }
        $at = Ctx-LastCompact $fs $start
        if ($at -ge 0) { [void]$fs.Seek($at, [IO.SeekOrigin]::Begin); return , @((New-Object IO.StreamReader($fs, $Utf8)), $null) }
        [void]$fs.Seek(0, [IO.SeekOrigin]::Begin)
        if ($fs.Length -le $CtxDetailTail) { return , @((New-Object IO.StreamReader($fs, $Utf8)), $null) }
        $r = New-Object IO.StreamReader($fs, $Utf8, $true, 65536, $true); $first = $r.ReadLine(); $r.Dispose()
        [void]$fs.Seek(-$CtxDetailTail, [IO.SeekOrigin]::End)
        $r = New-Object IO.StreamReader($fs, $Utf8); [void]$r.ReadLine()                # (cut off in the middle)
        , @($r, $first)
    } catch { $fs.Dispose(); $null }
}
function Ctx-LastCompact($fs, [long]$start) { # where the line with the last "subtype":"compact_boundary" from START on begins, else -1
    $pat = [byte[]][char[]]'"subtype":"compact_boundary"'; $n = $fs.Length - $start; if ($n -le 0) { return -1 }
    $buf = New-Object byte[] $n; [void]$fs.Seek($start, [IO.SeekOrigin]::Begin); $got = 0
    while ($got -lt $n) { $k = $fs.Read($buf, $got, $n - $got); if ($k -le 0) { break }; $got += $k }
    # bytes as Latin-1 characters, one each: an ordinal search finds the same place
    $txt = [Text.Encoding]::GetEncoding(28591).GetString($buf, 0, $got)
    $i = $txt.LastIndexOf([Text.Encoding]::GetEncoding(28591).GetString($pat), [StringComparison]::Ordinal)
    if ($i -lt 0) { return -1 }
    $j = $txt.LastIndexOf([char]10, $i)
    $start + $j + 1
}

# the rows (a TAB between fields): H key value | C id name tokens kind est | G id name est | I group name tokens note path parent
function Ctx-Q([string]$s) { '"' + $CtlRx.Replace($s.Replace('\', '\\').Replace('"', '\"'), '') + '"' }
function Ctx-B([string]$v) { if ($v -ceq '1') { 'true' } else { 'false' } }
function Ctx-Nul([string]$v) { if ($v -ceq '') { 'null' } else { $v } }
function Ctx-Name([string]$id, [string]$x) {
    if ($x.StartsWith('=', $Ord)) { return $x.Substring(1) }
    $v = $null; if ($CtxNm.TryGetValue($id, [ref]$v)) { return $v }
    if ($x -cne '') { $x } else { $id }
}
function Ctx-Less([string]$a, [string]$b) { # a < b the way awk compares two fields: as numbers when both are, else by bytes
    if ($StrNumRx.IsMatch($a) -and $StrNumRx.IsMatch($b)) { return (Ctx-Val $a) -lt (Ctx-Val $b) }
    $x = $Utf8.GetBytes($a); $y = $Utf8.GetBytes($b); $n = [Math]::Min($x.Length, $y.Length)
    for ($i = 0; $i -lt $n; $i++) { if ($x[$i] -ne $y[$i]) { return $x[$i] -lt $y[$i] } }
    $x.Length -lt $y.Length
}
function Ctx-Before($A, [int]$x, [int]$y) { # item X before item Y: more tokens first (none last), then by name, then as listed
    $ta = $A.itk[$x]; $tc = $A.itk[$y]
    if ($ta -ceq '' -and $tc -cne '') { return $false }
    if ($tc -ceq '' -and $ta -cne '') { return $true }
    if ($ta -cne '') { $na = Ctx-Val $ta; $nc = Ctx-Val $tc; if ($na -ne $nc) { return $na -gt $nc } }
    Ctx-Less $A.inm[$x] $A.inm[$y]
}
function Ctx-Items($A, [string]$g, [string]$par) { # the items of group G under PAR, as JSON
    $list = New-List 'int'
    for ($i = 0; $i -lt $A.inm.Count; $i++) {
        if ($A.ig[$i] -cne $g -or $A.ipar[$i] -cne $par) { continue }
        $k = $list.Count; $list.Add($i)
        while ($k -gt 0 -and (Ctx-Before $A $i $list[$k - 1])) { $list[$k] = $list[$k - 1]; $k-- }
        $list[$k] = $i
    }
    $o = New-List
    foreach ($i in $list) {
        $t = '{"name": ' + (Ctx-Q $A.inm[$i]) + ', "tokens": ' + (Ctx-Nul $A.itk[$i]) + ', "note": ' + (Ctx-Q $A.inote[$i]) + ', "path": ' + (Ctx-Q $A.ipath[$i])
        if ($par -ceq '' -and $A.inm[$i] -cne '') { $kids = Ctx-Items $A $g $A.inm[$i]; if ($kids -cne '') { $t += ', "items": [' + $kids + ']' } }
        $o.Add($t + '}')
        if ($par -ceq '' -and $A.itk[$i] -cne '') { Dict-Add $A.gsum $g (Ctx-Val $A.itk[$i]); [void]$A.gknown.Add($g) }
    }
    $o -join ', '
}
function Ctx-Assemble($rows, [string]$now) { # the rows -> the JSON line
    $h = New-Dict 'string'; $cats = New-List; $gid = New-List; $gnm = New-List; $ges = New-List
    $A = @{ ig = (New-List); inm = (New-List); itk = (New-List); inote = (New-List); ipath = (New-List); ipar = (New-List)
        gsum = (New-Dict); gknown = (New-Object 'System.Collections.Generic.HashSet[string]') }
    foreach ($r in $rows) {
        $f = [string[]]($r.Split("`t") + @('', '', '', '', '', '', ''))
        if ($f[0] -ceq 'H') { $h[$f[1]] = $f[2] }
        elseif ($f[0] -ceq 'C') {
            if (($f[3] -ceq '' -or (Ctx-Val $f[3]) -eq 0) -and $f[4] -cne 'free') { continue }
            $cats.Add('{"id": ' + (Ctx-Q $f[1]) + ', "name": ' + (Ctx-Q (Ctx-Name $f[1] $f[2])) + ', "tokens": ' + (Ctx-Num (Ctx-Val $f[3])) + ', "kind": ' + (Ctx-Q $f[4]) + ', "est": ' + (Ctx-B $f[5]) + '}')
        }
        elseif ($f[0] -ceq 'G') { $gid.Add($f[1]); $gnm.Add((Ctx-Name $f[1] $f[2])); $ges.Add($f[3]) }
        elseif ($f[0] -ceq 'I') { $A.ig.Add($f[1]); $A.inm.Add($f[2]); $A.itk.Add($f[3]); $A.inote.Add($f[4]); $A.ipath.Add($f[5]); $A.ipar.Add($f[6]) }
    }
    $u = Dict-Get $h 'used' ''; $w = Dict-Get $h 'window' ''; $p = Dict-Get $h 'pct' ''
    if ($p -ceq '' -and $u -cne '' -and (Ctx-Val $w) -gt 0) { $wv = Ctx-Val $w; $p = Ctx-Num ([Math]::Truncate(((Ctx-Val $u) * 100 + [Math]::Truncate($wv / 2)) / $wv)) }
    if ($p -cne '' -and (Ctx-Val $p) -gt 100) { $p = '100' }
    $e = Dict-Get $h 'error' ''
    $o = '{"tool": ' + (Ctx-Q (Dict-Get $h 'tool' '')) + ', "used": ' + (Ctx-Nul $u) + ', "window": ' + (Ctx-Nul $w) + ', "pct": ' + (Ctx-Nul $p) + ', "source": ' + (Ctx-Q (Dict-Get $h 'source' '')) + ', "model": ' + (Ctx-Q (Dict-Get $h 'model' ''))
    $o += ', "at": ' + $now + ', "exact": ' + (Ctx-B (Dict-Get $h 'exact' '')) + ', "session": ' + (Ctx-Q (Dict-Get $h 'session' '')) + ', "compact_at": ' + (Ctx-Nul (Dict-Get $h 'compact_at' ''))
    $o += ', "commands": {"compact": ' + (Ctx-Q (Dict-Get $h 'compact' '')) + ', "with_text": ' + (Ctx-B (Dict-Get $h 'with_text' '')) + ', "clear": ' + (Ctx-Q (Dict-Get $h 'clear' '')) + '}'
    $o += ', "note": ' + (Ctx-Q (Dict-Get $h 'note' '')) + ', "error": ' + $(if ($e -ceq '') { 'null' } else { Ctx-Q $e }) + ', "categories": [' + ($cats -join ', ') + '], "groups": ['
    $gs = New-List
    for ($i = 0; $i -lt $gid.Count; $i++) {
        $t = Ctx-Items $A $gid[$i] ''; if ($t -ceq '') { continue }
        $gs.Add('{"id": ' + (Ctx-Q $gid[$i]) + ', "name": ' + (Ctx-Q $gnm[$i]) + ', "tokens": ' + $(if ($A.gknown.Contains($gid[$i])) { Ctx-Num $A.gsum[$gid[$i]] } else { 'null' }) + ', "est": ' + (Ctx-B $ges[$i]) + ', "items": [' + $t + ']}')
    }
    $o + ($gs -join ', ') + ']}'
}
function Row-H($rows, [string]$k) { foreach ($r in $rows) { if ($r.StartsWith("H`t$k`t", $Ord)) { return $r.Substring($k.Length + 3) } }; '' }
function Rows-Add($R, $rows) { foreach ($x in $rows) { if (-not $x.StartsWith("H`t", $Ord)) { $R.Add($x) } } }   # all but the H rows

# ---------- Claude ----------
$script:ClaudeRec = $null
function Claude-Record([string]$cpid) { # the file the status line keeps for that Claude ('' if none); on Windows also one of a
    # claude process up to 3 levels under it (the pane's process may be a shell or cmd.exe that started Claude)
    if (-not $cpid) { return '' }
    $f = Join-Path $CtxDir "claude-$cpid.json"
    if (Test-Path -LiteralPath $f -PathType Leaf) { return $f }
    if (-not $OnWindows) { return '' }
    if ($null -ne $script:ClaudeRec) { return $script:ClaudeRec }
    $script:ClaudeRec = ''
    if (@(Get-ChildItem -LiteralPath $CtxDir -Filter 'claude-*.json' -File -ErrorAction SilentlyContinue).Count -eq 0) { return '' }
    $kids = @{}
    foreach ($c in @(Get-CimInstance Win32_Process -Property ProcessId, ParentProcessId -ErrorAction SilentlyContinue)) {
        $pp = [int]$c.ParentProcessId; if (-not $kids.ContainsKey($pp)) { $kids[$pp] = New-List 'int' }; $kids[$pp].Add([int]$c.ProcessId)
    }
    $level = @([int]$cpid)
    for ($d = 0; $d -lt 3; $d++) {
        $next = @()
        foreach ($p in $level) {
            if (-not $kids.ContainsKey($p)) { continue }
            foreach ($k in $kids[$p]) {
                if ($k -eq $p) { continue }
                $f = Join-Path $CtxDir "claude-$k.json"; if (Test-Path -LiteralPath $f -PathType Leaf) { $script:ClaudeRec = $f; return $f }
                $next += $k
            }
        }
        $level = $next
    }
    ''
}
function Claude-Session([string]$cpid, [string]$dir) { # @(id, folder, transcript) of the Claude Code in CPID (the id checked), else $null
    # what the status line kept; else ~/.claude/sessions/<pid>.json (older Claude Code); else the daemon's roster
    # (only pid / replPid / sessionId / cwd are read: it holds tokens too); else the newest transcript of its folder
    # changed since it started
    $sid = ''; $cwd = ''; $tp = ''
    $f = Claude-Record $cpid
    if ($f) { $j = Read-Text $f; $sid = Str-Of 'session' $j; $cwd = Ctx-Unjs (Str-Of 'cwd' $j); $tp = Ctx-Unjs (Str-Of 'transcript' $j) }
    $f = Join-Path (Join-Path $ClaudeDir 'sessions') "$cpid.json"
    if (-not $sid -and (Test-Path -LiteralPath $f -PathType Leaf)) { $j = Read-Text $f; $sid = Str-Of 'sessionId' $j; $cwd = Ctx-Unjs (Str-Of 'cwd' $j) }
    $f = Join-Path (Join-Path $ClaudeDir 'daemon') 'roster.json'
    if (-not $sid -and (Test-Path -LiteralPath $f -PathType Leaf)) {
        $sid = ''; $cwd = ''; $w = @{}; $order = New-List
        foreach ($l in @(Json-LeavesOf $f)) {
            if ($null -eq $l -or $l.Count -ne 4 -or $l[0] -cne 'workers' -or @('pid', 'replPid', 'sessionId', 'cwd') -cnotcontains $l[2]) { continue }
            $v = $l[3]; if ($v.StartsWith('"', $Ord)) { $v = $v.Substring(1) }; if ($v.EndsWith('"', $Ord)) { $v = $v.Substring(0, $v.Length - 1) }
            if (-not $w.ContainsKey($l[1])) { $w[$l[1]] = New-Dict 'string'; $order.Add($l[1]) }
            $w[$l[1]][$l[2]] = $v
        }
        foreach ($x in $order) {
            if ((Dict-Get $w[$x] 'pid' '') -ceq $cpid -or (Dict-Get $w[$x] 'replPid' '') -ceq $cpid) { $sid = Dict-Get $w[$x] 'sessionId' ''; $cwd = Ctx-Unjs (Dict-Get $w[$x] 'cwd' ''); break }
        }
    }
    if (-not $cwd) { $cwd = $dir }
    if (-not $sid -and $cwd) {
        $d = Join-Path (Join-Path $ClaudeDir 'projects') ($cwd -creplace '[^A-Za-z0-9]', '-')
        $start = $null; try { $start = (Get-Process -Id ([int]$cpid) -ErrorAction Stop).StartTime } catch { }
        if ($start -and (Test-Path -LiteralPath $d -PathType Container)) {
            $now = Get-Date; $mins = [Math]::Floor(($now - $start).TotalSeconds / 60) + 2
            $t = @(Get-ChildItem -LiteralPath $d -Filter '*.jsonl' -File -ErrorAction SilentlyContinue | Where-Object { [Math]::Ceiling(($now - $_.LastWriteTime).TotalMinutes) -lt $mins } | Sort-Object LastWriteTime -Descending | Select-Object -First 1)
            if ($t.Count -gt 0) { $sid = $t[0].BaseName; $tp = $t[0].FullName }
        }
    }
    if ($sid -cnotmatch '^[A-Za-z0-9_-]+\z') { return $null }
    , @($sid, $cwd, $tp)
}
function Claude-Where([string]$cpid, [string]$dir) { # @(id, folder, transcript) (transcript: only one under ~/.claude/projects
    # that is there, else ''), else $null when there is no session
    $s = Claude-Session $cpid $dir; if (-not $s) { return $null }
    $sid = $s[0]; $cwd = $s[1]; $tp = $s[2]
    if (-not $cwd) { $cwd = $dir }
    $pd = Join-Path $ClaudeDir 'projects'
    if (-not (Ctx-Under $tp $pd) -or -not $tp.EndsWith('.jsonl', $Ord) -or -not (Test-Path -LiteralPath $tp -PathType Leaf)) { $tp = '' }
    if (-not $tp) { $tp = Join-Path (Join-Path $pd ($cwd -creplace '[^A-Za-z0-9]', '-')) "$sid.jsonl" }
    if (-not (Test-Path -LiteralPath $tp -PathType Leaf)) { $tp = '' }
    , @($sid, $cwd, $tp)
}
function Ctx-Arg([string]$a) { # one argument on a command line (Windows rules; .NET splits it the same way on mac/Linux)
    if ($a -ne '' -and $a -notmatch '[\s"]') { return $a }
    '"' + ([regex]::Replace($a, '(\\*)"', '$1$1\"') -replace '(\\+)$', '$1$1') + '"'
}
function Ctx-Kill($p) { # the process and what it started
    try {
        if ($p.HasExited) { return }
        if ($OnWindows -and [IntPtr]::Size -ne 8) { & taskkill.exe /T /F /PID $p.Id 2>&1 | Out-Null; return }   # (Win-Peb reads 64-bit only)
        if ($OnWindows) {   # not taskkill /T: it asks WMI, which an account without it (a service's, no desktop) is refused, and kills nothing
            $up = @{}   # each process's parent (Win-Peb) and start; one started before its "parent" is not its child (a reused pid)
            foreach ($x in @(Get-Process)) { try { $s = $x.StartTime; $q = Win-Peb $x.Id $false; if ($q) { $up[$x.Id] = @($q, $s) } } catch { } }
            $tree = New-List 'int'; $tree.Add($p.Id)
            for ($i = 0; $i -lt $tree.Count; $i++) {
                $t = $up[$tree[$i]]; if (-not $t) { continue }
                foreach ($k in $up.Keys) { if ($up[$k][0] -eq $tree[$i] -and $up[$k][1] -ge $t[1] -and -not $tree.Contains($k)) { $tree.Add($k) } }
            }
            foreach ($k in $tree) { Stop-Process -Id $k -Force -ErrorAction SilentlyContinue }
            return
        }
        if ($p.GetType().GetMethod('Kill', [Type[]]@([bool]))) { $p.Kill($true) } else { $p.Kill() }
    } catch { }
}
function Claude-Bin { # how to start Claude Code: @(program, its arguments before claude's, claude), else $null
    App-Bin 'claude' (Join-Path (Join-Path (Join-Path $UserHome '.local') 'bin') $(if ($OnWindows) { 'claude.exe' } else { 'claude' }))
}
function App-Bin([string]$name, [string]$also = '') { # how to start NAME (else the file ALSO): @(program, its arguments before NAME's, NAME), else $null
    $c = @(Get-Command $name -CommandType Application -ErrorAction SilentlyContinue)
    if ($c.Count -eq 0) { $c = @(Get-Command $name -CommandType ExternalScript -ErrorAction SilentlyContinue) }
    $p = if ($c.Count -gt 0) { [string]$c[0].Path } else { '' }
    if (-not $p -and $also -and (Test-Path -LiteralPath $also -PathType Leaf)) { $p = $also }
    if (-not $p) { return $null }
    $e = [IO.Path]::GetExtension($p).ToLowerInvariant()
    if ($e -eq '.cmd' -or $e -eq '.bat') { return , @($(if ($env:ComSpec) { $env:ComSpec } else { 'cmd.exe' }), 'cmd', $p) }
    if ($e -eq '.ps1') { return , @((Get-Process -Id $PID).Path, '-NoProfile -ExecutionPolicy Bypass -File', $p) }
    , @($p, '', $p)
}
function Claude-Probe([string]$sid, [string]$cwd) { # Claude Code's own get_context_usage answer for that session (one line), else ''
    Claude-ProbeEnd (Claude-ProbeStart $sid $cwd)
}
function Claude-ProbeStart([string]$sid, [string]$cwd) { # started, its answer read in the background (Claude-ProbeEnd takes it): the
    # transcript is read meanwhile; $null when it can't be asked
    $b = Claude-Bin; if (-not $b) { return $null }
    if (-not $cwd -or -not [IO.Directory]::Exists($cwd)) { return $null }
    $t = 30; if ("$env:KIT_CTX_PROBE_TIMEOUT" -match '^[0-9]+$') { $t = [int]$env:KIT_CTX_PROBE_TIMEOUT }; if ($t -le 0) { $t = 86400 }
    # every hook off (a SessionStart hook must not run), no transcript written; only the c1 line is kept (the
    # initialize answer, which names the account, is never stored)
    $set = '{"disableAllHooks":true}'
    if ($OnWindows) { $sf = Join-Path $CtxDir 'probe-settings.json'; try { Ensure-Dir $CtxDir; [IO.File]::WriteAllText($sf, $set + "`n", $Utf8) } catch { return $null }; $set = $sf }
    $a = '-p --input-format stream-json --output-format stream-json --verbose --resume ' + $sid + ' --no-session-persistence --settings ' + (Ctx-Arg $set)
    $psi = New-Object Diagnostics.ProcessStartInfo
    $psi.FileName = $b[0]
    $psi.Arguments = if ($b[1] -eq '') { $a } elseif ($b[1] -eq 'cmd') { '/d /s /c "' + (Ctx-Arg $b[2]) + ' ' + $a + '"' } else { $b[1] + ' ' + (Ctx-Arg $b[2]) + ' ' + $a }
    $psi.UseShellExecute = $false; $psi.CreateNoWindow = $true; $psi.WorkingDirectory = $cwd
    $psi.RedirectStandardInput = $true; $psi.RedirectStandardOutput = $true; $psi.RedirectStandardError = $true
    $psi.StandardOutputEncoding = $Utf8; $psi.StandardErrorEncoding = $Utf8
    $end = [DateTime]::UtcNow.AddSeconds($t); $p = $null
    try {
        $p = [Diagnostics.Process]::Start($psi)
        [void]$p.StandardError.ReadToEndAsync()                                   # read, never shown
        # straight to the pipe: Windows PowerShell's writer may put a BOM in front
        try { $in = $Utf8.GetBytes($CtxProbeInit + "`n" + $CtxProbeAsk + "`n"); $p.StandardInput.BaseStream.Write($in, 0, $in.Length); $p.StandardInput.BaseStream.Flush() } catch { }
        try { $p.StandardInput.BaseStream.Close() } catch { }
        # it ends by itself once it answered (its input is closed): all it says, read while the transcript is
        @{ p = $p; end = $end; out = $p.StandardOutput.ReadToEndAsync() }
    } catch { if ($p) { Ctx-Kill $p; try { $p.Dispose() } catch { } }; $null }
}
function Claude-ProbeEnd($h) { # Claude-ProbeStart's answer: the c1 line, else '' (stopped at its time)
    if (-not $h) { return '' }
    $line = ''
    try {
        $left = ($h.end - [DateTime]::UtcNow).TotalMilliseconds
        if ($left -gt 0 -and $h.out.Wait([int][Math]::Min($left, 2147483647))) {
            foreach ($l in ($h.out.Result -split "`n")) { if ($l.Contains('"request_id":"c1"')) { $line = $l.TrimEnd("`r"); break } }
        }
    } catch { }
    finally { Ctx-Kill $h.p; try { $h.p.Dispose() } catch { } }
    $line
}
function Claude-ProbeRows([string]$line, $R) { # what Claude Code said (the c1 line) -> rows, and H probe_total / probe_max /
    # probe_model / msgs / buffer / threshold (or H probe_error)
    $lv = New-List 'object'
    try { Json-Leaves (Json-Parse $line) @() $lv } catch { $lv.Clear() }
    $t = New-Dict 'string'; $v = New-Dict 'string'; $n = New-Dict; $err = ''
    foreach ($l in $lv) {
        $nf = $l.Count
        if ($nf -eq 3 -and $l[0] -ceq 'response' -and $l[1] -ceq 'error') { $err = Ctx-V $l[2] }
        if ($nf -lt 2 -or $l[0] -cne 'response' -or $l[1] -cne 'response') { continue }
        $k = if ($nf -ge 3) { $l[2] } else { '' }; $x = Ctx-V $l[$nf - 1]
        if ($nf -eq 4) { $t[$k] = $x; continue }
        if ($nf -eq 6 -and ($k -ceq 'categories' -or $k -ceq 'memoryFiles' -or $k -ceq 'mcpTools' -or $k -ceq 'agents')) { Ctx-Top $n $k $l[3]; $v["$k`t$($l[3])`t$($l[4])"] = $x; continue }
        if ($nf -eq 5 -and $k -ceq 'slashCommands') { $v["sc`t$($l[3])"] = $x; continue }
        if ($nf -eq 7 -and $k -ceq 'skills' -and $l[3] -ceq 'skillFrontmatter') { Ctx-Top $n 'sk' $l[4]; $v["sk`t$($l[4])`t$($l[5])"] = $x; continue }
    }
    $tot = Dict-Get $t 'totalTokens' ''
    if ($err -cne '' -or $tot -ceq '') { $R.Add("H`tprobe_error`t" + $(if ($err -cne '') { $err } else { 'Claude Code 沒有給 context 的細項' })); return }
    $R.Add("H`tprobe_total`t$tot"); $R.Add("H`tprobe_max`t" + (Dict-Get $t 'maxTokens' '')); $R.Add("H`tprobe_model`t" + (Dict-Get $t 'model' ''))
    if ((Dict-Get $t 'isAutoCompactEnabled' '') -ceq 'true') { $R.Add("H`tthreshold`t" + (Dict-Get $t 'autoCompactThreshold' '')) }
    for ($i = 1; $i -le (Dict-Get $n 'categories'); $i++) {
        $id = Dict-Get $v "categories`t$i`tid" ''; $tk = Dict-Get $v "categories`t$i`ttokens" ''
        $kind = Dict-Get $v "categories`t$i`tkind" ''; if ($kind -ceq '') { $kind = if ((Dict-Get $v "categories`t$i`tisDeferred" '') -ceq 'true') { 'deferred' } else { 'used' } }
        if ($kind -ceq 'free') { continue }
        if ($id -ceq 'messages') { $R.Add("H`tmsgs`t$tk") }
        if ($kind -ceq 'buffer') { $R.Add("H`tbuffer`t$tk") } else { $R.Add("C`t$id`t" + (Dict-Get $v "categories`t$i`tname" '') + "`t$tk`t$kind`t0") }
    }
    $R.Add("G`tmemory`t`t0")
    for ($i = 1; $i -le (Dict-Get $n 'memoryFiles'); $i++) {
        $p = Dict-Get $v "memoryFiles`t$i`tpath" ''
        $R.Add("I`tmemory`t" + (Ctx-Short $p) + "`t" + (Dict-Get $v "memoryFiles`t$i`ttokens" '') + "`t" + (Dict-Get $v "memoryFiles`t$i`ttype" '') + "`t$p`t")
    }
    $R.Add("G`tskills`t`t0")
    for ($i = 1; $i -le (Dict-Get $n 'sk'); $i++) { $R.Add("I`tskills`t" + (Dict-Get $v "sk`t$i`tname" '') + "`t" + (Dict-Get $v "sk`t$i`ttokens" '') + "`t" + (Dict-Get $v "sk`t$i`tsource" '') + "`t" + (Dict-Get $v "sk`t$i`tpath" '') + "`t") }
    $R.Add("G`tmcp`t`t0")
    $nt = Dict-Get $n 'mcpTools'; $so = New-List; $st = New-Dict; $sn = New-Dict
    for ($i = 1; $i -le $nt; $i++) {
        $s = Dict-Get $v "mcpTools`t$i`tserverName" ''
        if (-not $st.ContainsKey($s)) { $so.Add($s) }
        Dict-Add $st $s (Ctx-Val (Dict-Get $v "mcpTools`t$i`ttokens" '')); Dict-Add $sn $s 1
    }
    foreach ($s in $so) { $R.Add("I`tmcp`t$s`t" + (Ctx-Num $st[$s]) + "`t" + (Ctx-Num $sn[$s]) + " 個工具`t`t") }
    for ($i = 1; $i -le $nt; $i++) {
        $R.Add("I`tmcp`t" + (Dict-Get $v "mcpTools`t$i`tname" '') + "`t" + (Dict-Get $v "mcpTools`t$i`ttokens" '') + "`t" + $(if ((Dict-Get $v "mcpTools`t$i`tisLoaded" '') -ceq 'true') { '已載入' } else { '延後載入' }) + "`t`t" + (Dict-Get $v "mcpTools`t$i`tserverName" ''))
    }
    $R.Add("G`tagents`t`t0")
    for ($i = 1; $i -le (Dict-Get $n 'agents'); $i++) {
        $an = Dict-Get $v "agents`t$i`tagentType" ''; if ($an -ceq '') { $an = Dict-Get $v "agents`t$i`tname" '' }
        $R.Add("I`tagents`t$an`t" + (Dict-Get $v "agents`t$i`ttokens" '') + "`t" + (Dict-Get $v "agents`t$i`tsource" '') + "`t`t")
    }
    if ((Ctx-Val (Dict-Get $v "sc`ttokens" '')) -gt 0) { $R.Add("G`tcommands`t`t0"); $R.Add("I`tcommands`t" + (Dict-Get $v "sc`tincludedCommands" '') + " 個指令`t" + (Dict-Get $v "sc`ttokens" '') + "`t`t`t") }
}
function Ctx-V([string]$s) { if ($s.StartsWith('"', $Ord)) { return Ctx-Unesc $s.Substring(1, $s.Length - 2) }; if ($s -ceq 'null') { '' } else { $s } }   # a leaf's value
function Ctx-Top($n, [string]$k, [string]$i) { $x = Ctx-Val $i; if ($x -gt (Dict-Get $n $k)) { $n[$k] = $x } }   # the highest item number (json counts from 1)
function Claude-Content([string]$s) { $i = $s.IndexOf('"content":', $Ord); if ($i -ge 0) { $s = $s.Substring($i) }; $j = $s.IndexOf('},"uuid":"', $Ord); if ($j -ge 0) { $s = $s.Substring(0, $j + 1) }; $s }
function Claude-MsgScan([string]$f) { # what was said since the last compaction (the transcript), by kind and by tool
    # (thinking from earlier turns is not counted: the API drops it; attachments Claude Code counts elsewhere neither)
    $a = @{ user = 0.0; meta = 0.0; reply = 0.0; summ = 0.0; tc = (New-Dict); tr = (New-Dict); tn = (New-Dict); at = (New-Dict) }
    $idn = New-Dict 'string'
    $st = Ctx-Stream $f; if (-not $st) { return $a }
    $r = $st[0]; $first = $st[1]
    try {
        while ($true) {
            if ($null -ne $first) { $l = $first; $first = $null } else { $l = $r.ReadLine(); if ($null -eq $l) { break } }
            if ($l.Contains('"isSidechain":true')) { continue }
            if ($l.Contains('"type":"system"') -and $l.Contains('"compact_boundary"')) {
                $a.user = 0.0; $a.meta = 0.0; $a.reply = 0.0; $a.summ = 0.0; $a.tc.Clear(); $a.tr.Clear(); $a.tn.Clear(); $a.at.Clear(); continue
            }
            if ($l.Contains('"type":"attachment"')) {
                $i = $l.IndexOf('"rendered":[', $Ord); if ($i -lt 0) { continue }
                $j = $l.IndexOf('"attachment":{', $Ord); $k = Ctx-Strv $(if ($j -ge 0) { $l.Substring($j) } else { $l }) 'type'
                if ($k -ceq '' -or $ClaudeSkipAt.Contains($k)) { continue }
                $s = $l.Substring($i); $j = $s.IndexOf(',"renderedRole"', $Ord); if ($j -ge 0) { $s = $s.Substring(0, $j + 1) }
                Dict-Add $a.at $k (Ctx-Wt $s); continue
            }
            if ($l.Contains('"type":"assistant"')) {
                $j = $l.IndexOf('"content":[', $Ord); if ($j -lt 0) { continue }
                foreach ($p in (Ctx-Blocks $l ($j + 10))) {   # (some gateways send the keys in a different order: "id" before "type")
                    $ty = Dict-Get $p.f 'type' ''
                    if ($ty -ceq 'text') { $a.reply += $Utf8.GetByteCount((Dict-Get $p.f 'text' '')) / 4 }
                    elseif ($ty -ceq 'tool_use' -or $ty -ceq 'server_tool_use') {
                        $nm = Ctx-Unesc (Dict-Get $p.f 'name' ''); $idn[(Dict-Get $p.f 'id' '')] = $nm; Dict-Add $a.tc $nm (Ctx-Wt $p.t); Dict-Add $a.tn $nm 1
                    }
                }
                continue
            }
            if ($l.Contains('"type":"user"')) {
                $s = Claude-Content $l
                if ($l.Contains('"isCompactSummary":true')) { $a.summ += Ctx-Wt $s; continue }
                if ($s.Contains('"tool_use_id":"') -and ($j = $s.IndexOf('"content":[', $Ord)) -ge 0) {
                    $hit = $false
                    foreach ($p in (Ctx-Blocks $s ($j + 10))) {
                        if ((Dict-Get $p.f 'type' '') -cne 'tool_result') { continue }
                        Dict-Add $a.tr (Dict-Get $idn (Dict-Get $p.f 'tool_use_id' '') '?') (Ctx-Wt $p.t); $hit = $true
                    }
                    if ($hit) { continue }
                }
                if ($l.Contains('"isMeta":true')) { $a.meta += Ctx-Wt $s } else { $a.user += Ctx-Wt $s }
            }
        }
    } finally { $r.Dispose() }
    $a
}
function Claude-MsgRows($a, [string]$target, $R) { # the rows of what was said, scaled to TARGET -> its own total
    $tcs = 0.0; foreach ($x in $a.tc.Values) { $tcs += $x }; $trs = 0.0; foreach ($x in $a.tr.Values) { $trs += $x }; $ats = 0.0; foreach ($x in $a.at.Values) { $ats += $x }
    $all = $a.user + $a.meta + $a.reply + $a.summ + $tcs + $trs + $ats
    $f = if ($target -cne '' -and (Ctx-Val $target) -gt 0 -and $all -gt 0) { (Ctx-Val $target) / $all } else { 1 }
    $R.Add("G`tmsgs`t`t1")
    foreach ($x in @(@('你的訊息', $a.user), @('系統附加的提示', $a.meta), @('回覆', $a.reply), @('工具呼叫', $tcs), @('工具結果', $trs), @('附加內容', $ats))) { $R.Add("I`tmsgs`t$($x[0])`t" + (Ctx-Num (Ctx-Rnd ($x[1] * $f))) + "`t`t`t") }
    if ($a.summ -gt 0) { $R.Add("I`tmsgs`t壓縮後的摘要`t" + (Ctx-Num (Ctx-Rnd ($a.summ * $f))) + "`t`t`t") }
    $R.Add("G`ttool_results`t`t1")
    foreach ($k in (Dict-Keys $a.tc $a.tr)) { $R.Add("I`ttool_results`t$k`t" + (Ctx-Num (Ctx-Rnd (((Dict-Get $a.tc $k) + (Dict-Get $a.tr $k)) * $f))) + "`t" + (Ctx-Num (Dict-Get $a.tn $k)) + " 次`t`t") }
    $R.Add("G`tattachments`t`t1")
    foreach ($k in $a.at.Keys) { $R.Add("I`tattachments`t$k`t" + (Ctx-Num (Ctx-Rnd ($a.at[$k] * $f))) + "`t`t`t") }
    Ctx-Rnd $all
}
function Claude-Detail([string]$cpid, [string]$dir, $R) { # the rows for a Claude Code
    $live = Claude-Ctx $cpid $dir; $lu = Num-Of 'used' $live; $lw = Num-Of 'window' $live; $lm = Str-Of 'model' $live
    foreach ($x in @("H`ttool`tclaude", "H`tcompact`t/compact", "H`twith_text`t1", "H`tclear`t/clear")) { $R.Add($x) }
    $sid = ''; $cwd = ''; $tp = ''
    $s = Claude-Where $cpid $dir; if ($s) { $sid = $s[0]; $cwd = $s[1]; $tp = $s[2] }
    if (-not $cwd) { $cwd = $dir }
    $R.Add("H`tsession`t$sid")
    $why = ''; $pr = New-List; $acc = $null
    if (-not $sid) { $why = '找不到這個 Claude 的 session' }
    elseif ("$env:KIT_CTX_PROBE" -ceq '0') { $why = '沒有問 Claude Code（KIT_CTX_PROBE=0）' }
    else {
        # Claude Code is asked while the transcript is read (each takes a second or two on a long conversation)
        $ph = Claude-ProbeStart $sid $cwd
        if ($tp) { $acc = Claude-MsgScan $tp }
        $probe = Claude-ProbeEnd $ph
        if (-not $probe) { $why = 'Claude Code 沒有回答（太舊、沒裝在 PATH 上，或超過 ' + $(if ($env:KIT_CTX_PROBE_TIMEOUT) { $env:KIT_CTX_PROBE_TIMEOUT } else { '30' }) + ' 秒）' }
        else { Claude-ProbeRows $probe $pr; $why = Row-H $pr 'probe_error' }
    }
    if ($null -eq $acc -and $tp) { $acc = Claude-MsgScan $tp }
    if ($why) {
        # Claude Code's own split is not there: the live total, and what was said estimated from the transcript
        foreach ($x in @("H`terror`t$why", ("H`tsource`t" + (Str-Of 'source' $live)), "H`tmodel`t$lm", "H`texact`t0")) { $R.Add($x) }
        $msgs = [double]0; if ($acc) { $msgs = Claude-MsgRows $acc '' (New-List) }
        if ($lu -and $msgs -gt [double]$lu) { $msgs = [double]$lu }
        if ($acc) { [void](Claude-MsgRows $acc (Ctx-Num $msgs) $R) }
        $R.Add("H`tused`t$lu"); $R.Add("H`twindow`t$lw")
        if ($lu) {
            $R.Add("C`tsystem_prompt`t=系統提示、工具、記憶檔、Skills（估算）`t" + (Ctx-Num ([double]$lu - $msgs)) + "`tused`t1"); $R.Add("C`tmessages`t`t" + (Ctx-Num $msgs) + "`tused`t1")
            if ($lw -and [long]$lw -gt [long]$lu) { $R.Add("C`tfree_space`t`t$([long]$lw - [long]$lu)`tfree`t0") }
        }
        $R.Add("H`tnote`t細項是從對話紀錄估的（大小 ÷ 4），只看得出對話裡各種內容大概佔多少。")
        return
    }
    $tot = Row-H $pr 'probe_total'; $max = Row-H $pr 'probe_max'; $mdl = Row-H $pr 'probe_model'; $msgs = Row-H $pr 'msgs'; $buf = Row-H $pr 'buffer'; $thr = Row-H $pr 'threshold'
    if (-not $mdl) { $mdl = $lm }
    $w = Setting-Window $mdl; if (-not $w) { $w = $max }; if (-not $w) { $w = $lw }
    # the live number (status line / transcript) is what the agent really has; a fresh process may not see all of it
    # (MCP servers it did not start, what came since): the difference is its own row
    $used = $tot; $other = [long]0
    if ($lu -and $tot -cmatch '^[0-9]+\z' -and [long]$lu -gt [long]$tot) { $used = $lu; $other = [long]$lu - [long]$tot }
    foreach ($x in @("H`tsource`tget_context_usage", "H`tmodel`t$mdl", "H`texact`t1", "H`tused`t$used", "H`twindow`t$w")) { $R.Add($x) }
    if ($thr) { $R.Add("H`tcompact_at`t$thr") }
    Rows-Add $R $pr
    if ($other -gt 0) { $R.Add("C`tother`t`t$other`tused`t0") }
    if ($buf) { $R.Add("C`tautocompact_buffer`t`t$buf`tbuffer`t0") }
    $free = (Ctx-Int $w) - (Ctx-Int $used) - (Ctx-Int $buf); if ($free -lt 0) { $free = 0 }
    $R.Add("C`tfree_space`t`t$free`tfree`t0")
    if ($acc) { [void](Claude-MsgRows $acc $(if ($msgs) { $msgs } else { '0' }) $R) }
    $R.Add("H`tnote`t分類是 Claude Code 自己算的；「對話內容」「工具」「附加內容」的細項是從對話紀錄估的（大小 ÷ 4，一張圖約 1600），照比例對到 Claude 算的總數。")
}
function Ctx-Int([string]$s) { if ($s -cmatch '^-?[0-9]+\z') { [long]$s } else { [long]0 } }

# ---------- Codex ----------
function Codex-OpenRollout([string]$p) { # the rollout that Codex process has open ('' if none). A Codex run with --no-daemon
    # (as Herdr starts it) keeps its own rollout open; one that uses Codex's app-server daemon does not. Windows: not looked at.
    if ($OnWindows -or $p -notmatch '^[0-9]+\z') { return '' }
    $ls = if (Test-Path -LiteralPath "/proc/$p/fd") { foreach ($l in @(Get-ChildItem -LiteralPath "/proc/$p/fd" -ErrorAction SilentlyContinue)) { "$(& readlink $l.FullName 2>$null)" } }
        elseif (Get-Command lsof -ErrorAction SilentlyContinue) { foreach ($l in @(& lsof -n -P -b -w -a -p $p -d '^txt,^mem' -Fn 2>$null)) { if ("$l".StartsWith('n')) { "$l".Substring(1) } } }
    foreach ($l in @($ls)) { if ("$l" -match '/sessions/.*/rollout-[^/]*\.jsonl\z') { return "$l" } }
    ''
}
function Codex-Rollout([string]$dir, [string]$cpid = '') { # that Codex's rollout: the one the process has open, else the newest
    # started in DIR ('' if none)
    if (-not (Test-Path -LiteralPath (Join-Path $CodexDir 'sessions') -PathType Container)) { return '' }
    $f = Codex-OpenRollout $cpid; if ($f -and (Test-Path -LiteralPath $f -PathType Leaf)) { return $f }
    if (-not $dir) { return '' }
    $want = '"cwd":' + (Json-S $dir)
    foreach ($f in Newest-Files (Join-Path $CodexDir 'sessions') 'rollout-*.jsonl') {
        if ("$(Get-Content -LiteralPath $f -TotalCount 1 -Encoding UTF8)".Contains($want)) { return $f }
    }
    ''
}
function Codex-InstrFiles([string]$dir) { # the AGENTS.md files Codex reads for DIR: its own (~/.codex), then each folder from the git root down
    $o = New-List
    $x = Ctx-Join $CodexDir 'AGENTS.override.md'; if ((Ctx-Size $x) -gt 0) { Ctx-Files 'Codex 帳號' @($x) $o } else { Ctx-Files 'Codex 帳號' @(Ctx-Join $CodexDir 'AGENTS.md') $o }
    if ($dir) {
        foreach ($d in (Ctx-Up $dir)) {
            if (-not $d) { continue }
            $x = Ctx-Join $d 'AGENTS.override.md'; if ((Ctx-Size $x) -gt 0) { Ctx-Files '資料夾' @($x) $o } else { Ctx-Files '資料夾' @(Ctx-Join $d 'AGENTS.md') $o }
        }
    }
    , $o
}
function Codex-Reset($S) { foreach ($k in 'sysd', 'instr', 'skills', 'mcpl', 'user', 'reply', 'other', 'comp') { $S[$k] = 0.0 }; $S.tc.Clear(); $S.tr.Clear(); $S.tn.Clear(); $S.sk.Clear(); $S.dl.Clear() }
function Codex-Tools($T, [string]$s) { # the tools Codex lists (the last list counts), by namespace
    $T.nsw.Clear(); $T.nso.Clear(); $T.tw.Clear(); $T.tlo.Clear(); $T.ns = ''
    $i = $s.IndexOf('"tools":[', $Ord); if ($i -ge 0) { $s = $s.Substring($i) }
    foreach ($p in (Ctx-Parts $s $NsRx)) {
        $ty = Ctx-Strv $p 'type'; $nm = Ctx-Unesc (Ctx-Strv $p 'name'); $w = $Utf8.GetByteCount($p) / 4
        if ($ty -ceq 'namespace') { $T.ns = $nm; if (-not $T.nsw.ContainsKey($nm)) { $T.nso.Add($nm) }; Dict-Add $T.nsw $nm $w }
        elseif ($T.ns -cne '') {
            $key = $T.ns + "`t" + $nm
            if (-not $T.tw.ContainsKey($key)) { if (-not $T.tlo.ContainsKey($T.ns)) { $T.tlo[$T.ns] = New-List }; $T.tlo[$T.ns].Add($nm) }
            Dict-Add $T.tw $key $w
        }
        else { if (-not $T.nsw.ContainsKey($nm)) { $T.nso.Add($nm) }; Dict-Add $T.nsw $nm $w }
    }
}
function Codex-Skills($S, $root, [string]$v) { # the skills Codex lists, with the folder each is in
    foreach ($m in $RootRx.Matches($v)) { $e = $m.Value.Substring(3, $m.Length - 4); $root[$e.Substring(0, $e.IndexOf('`', $Ord))] = $e.Substring($e.IndexOf('= `', $Ord) + 3) }
    $i = $v.IndexOf('### Available skills', $Ord); if ($i -lt 0) { return }
    $parts = $ItemRx.Split($v.Substring($i))
    for ($j = 1; $j -lt $parts.Count; $j++) {
        $e = $parts[$j]; $k = $e.IndexOf('\n</skills_instructions>', $Ord); if ($k -ge 0) { $e = $e.Substring(0, $k) }
        $q = $e.IndexOf(': ', $Ord); $nm = if ($q -ge 0) { $e.Substring(0, $q) } else { '' }
        $rel = ''; $m = $FileRx.Match($e); if ($m.Success) { $rel = $m.Value.Substring(7, $m.Length - 8) }
        $q = $rel.IndexOf('/', $Ord); $k = if ($q -ge 0) { $rel.Substring(0, $q) } else { '' }
        $in = $root.ContainsKey($k); if ($in) { $rel = $root[$k] + $rel.Substring($q) }
        $S.sk.Add(@((Ctx-Unesc $nm), ($Utf8.GetByteCount($e) / 4), (Ctx-Unesc $rel), $(if ($in) { Ctx-Short (Ctx-Unesc $root[$k]) } else { '' })))
    }
}
function Codex-List($S, [string]$v) { # the deferred tools Codex lists (only their names and what they are)
    $parts = $ItemRx.Split($v)
    for ($j = 1; $j -lt $parts.Count; $j++) { $e = $parts[$j]; $q = $e.IndexOf(':', $Ord); $S.dl.Add(@((Ctx-Unesc $(if ($q -ge 0) { $e.Substring(0, $q) } else { '' })), ($Utf8.GetByteCount($e) / 4))) }
}
function Codex-Scan([string]$f, [string]$total, [string]$window, $files, $mcp, $R) { # the rollout -> rows
    $S = @{ tc = (New-Dict); tr = (New-Dict); tn = (New-Dict); sk = (New-List 'object'); dl = (New-List 'object') }; Codex-Reset $S
    $T = @{ nsw = (New-Dict); nso = (New-List); tw = (New-Dict); tlo = (New-Dict 'object'); ns = '' }
    $base = 0.0; $bstart = ''; $dup = $false; $cn = New-Dict 'string'; $root = New-Dict 'string'
    $conf = New-List; foreach ($x in $mcp) { if ($x -cne '' -and -not $conf.Contains($x)) { $conf.Add($x) } }
    $st = Ctx-Stream $f
    if ($st) {
        $rd = $st[0]; $first = $st[1]
        try {
            while ($true) {
                if ($null -ne $first) { $l = $first; $first = $null } else { $l = $rd.ReadLine(); if ($null -eq $l) { break } }
                $tt = ''; $m = $TypeRx.Match($l); if ($m.Success) { $tt = $m.Value.Substring(8, $m.Length - 9) }
                $pt = ''; $i = $l.IndexOf('"payload":{"type":"', $Ord); if ($i -ge 0) { $pt = $l.Substring($i + 19); $q = $pt.IndexOf('"', $Ord); $pt = if ($q -ge 0) { $pt.Substring(0, $q) } else { '' } }
                if ($tt -ceq 'session_meta') {
                    $i = $l.IndexOf('"base_instructions":', $Ord)
                    if ($i -ge 0) {
                        $b = $l.Substring($i); $bt = if ($b.StartsWith('"base_instructions":{', $Ord)) { Ctx-Strv $b 'text' } else { Ctx-Strv $b 'base_instructions' }
                        $base = $Utf8.GetByteCount($bt) / 4; $bstart = if ($bt -ceq '') { '' } else { Ctx-Head80 $bt }
                    }
                    continue
                }
                if ($tt -ceq 'compacted') { Codex-Reset $S; $S.comp = $Utf8.GetByteCount($l) / 4; continue }
                if ($tt -cne 'response_item') { continue }
                if ($pt -ceq 'message') {
                    $role = Ctx-Strv $l 'role'
                    if ($role -ceq 'user') { $S.user += (Ctx-Imgs $l) * 1600 }
                    foreach ($m in $TxtRx.Matches($l)) {
                        $v = $m.Value.Substring(8, $m.Length - 9); $n = $Utf8.GetByteCount($v) / 4
                        if ($role -ceq 'developer') {
                            if ($bstart -cne '' -and (Ctx-Head80 $v) -ceq $bstart) { $S.sysd += $n; $dup = $true }
                            elseif ($v.StartsWith('<skills_instructions>', $Ord)) { $S.skills += $n; Codex-Skills $S $root $v }
                            elseif ($v.StartsWith('<tools>', $Ord)) { $S.mcpl += $n; Codex-List $S $v }
                            else { $S.sysd += $n }
                        } elseif ($role -ceq 'user') {
                            if ($v.StartsWith('# AGENTS.md instructions', $Ord) -or $v.StartsWith('<user_instructions>', $Ord)) { $S.instr += $n }
                            elseif ($v.StartsWith('<environment_context>', $Ord)) { $S.sysd += $n }
                            else { $S.user += $n }
                        } elseif ($role -ceq 'assistant') { $S.reply += $n }
                        else { $S.other += $n }
                    }
                    continue
                }
                if ($pt -ceq 'reasoning') { continue }
                if ($pt -ceq 'function_call' -or $pt -ceq 'custom_tool_call') {
                    $nm = Ctx-Unesc (Ctx-Strv $l 'name'); $cn[(Ctx-Strv $l 'call_id')] = $nm
                    Dict-Add $S.tc $nm ($Utf8.GetByteCount((Ctx-Strv $l $(if ($pt -ceq 'function_call') { 'arguments' } else { 'input' }))) / 4); Dict-Add $S.tn $nm 1; continue
                }
                if ($pt -ceq 'function_call_output' -or $pt -ceq 'custom_tool_call_output') {
                    $nm = Dict-Get $cn (Ctx-Strv $l 'call_id') '?'
                    $i = $l.IndexOf('"output":', $Ord); Dict-Add $S.tr $nm (Ctx-Wt $(if ($i -ge 0) { $l.Substring($i) } else { $l })); continue
                }
                if ($pt -ceq 'local_shell_call' -or $pt -ceq 'web_search_call' -or $pt -ceq 'tool_search_call') { $nm = $pt.Substring(0, $pt.Length - 5); Dict-Add $S.tc $nm ($Utf8.GetByteCount($l) / 4); Dict-Add $S.tn $nm 1; continue }
                if ($pt -ceq 'additional_tools') { Codex-Tools $T $l; continue }
                if ($pt -ceq 'compaction' -or $pt -ceq 'compaction_summary') { Codex-Reset $S; $S.comp = $Utf8.GetByteCount($l) / 4; continue }
                $S.other += $Utf8.GetByteCount($l) / 4
            }
        } finally { $rd.Dispose() }
    }
    $tcs = 0.0; foreach ($x in $S.tc.Values) { $tcs += $x }; $trs = 0.0; foreach ($x in $S.tr.Values) { $trs += $x }
    $stl = 0.0; $mcpt = 0.0; $nst = New-Dict; $ism = New-Dict 'bool'
    foreach ($ns in $T.nso) {
        $nw = Dict-Get $T.nsw $ns; $lst = Dict-Get $T.tlo $ns @()
        foreach ($nm in $lst) { $nw += $T.tw[$ns + "`t" + $nm] }
        $nst[$ns] = $nw; $ism[$ns] = ($ns.StartsWith('mcp__', $Ord) -or $conf.Contains($ns)); if ($ism[$ns]) { $mcpt += $nw } else { $stl += $nw }
    }
    $mcpt += $S.mcpl
    $raw = New-Dict
    $raw['system_prompt'] = $(if ($dup) { 0 } else { $base }) + $S.sysd; $raw['instructions'] = $S.instr; $raw['skills'] = $S.skills; $raw['system_tools'] = $stl
    $raw['mcp_tools'] = $mcpt; $raw['messages'] = $S.user + $S.reply + $tcs + $trs + $S.other; $raw['compaction'] = $S.comp
    $order = @('system_prompt', 'instructions', 'skills', 'system_tools', 'mcp_tools', 'messages', 'compaction')
    $all = 0.0; foreach ($k in $order) { $all += $raw[$k] }
    $tv = Ctx-Val $total; $has = ($total -cne '' -and $tv -gt 0 -and $all -gt 0)
    $f = if ($has) { $tv / $all } else { 1 }
    $big = ''; $sum = 0.0; $sc = New-Dict
    foreach ($k in $order) { $sc[$k] = Ctx-Rnd ($raw[$k] * $f); $sum += $sc[$k]; if ($big -ceq '' -or $sc[$k] -gt $sc[$big]) { $big = $k } }
    if ($has) { $sc[$big] += $tv - $sum }
    if ($total -ceq '') { $R.Add("H`tused`t" + (Ctx-Num (Ctx-Rnd $all))) }
    foreach ($k in $order) { $R.Add("C`t$k`t`t" + (Ctx-Num $sc[$k]) + "`tused`t1") }
    if ($window -cne '' -and (Ctx-Val $window) -gt 0) { $fr = (Ctx-Val $window) - $(if ($total -cne '' -and $tv -gt 0) { $tv } else { Ctx-Rnd $all }); $R.Add("C`tfree_space`t`t" + (Ctx-Num $(if ($fr -gt 0) { $fr } else { 0 })) + "`tfree`t0") }
    # the AGENTS.md files: their sizes, scaled to what the instructions came to
    $fs = 0.0; foreach ($x in $files) { $y = $x.Split("`t"); if ($y.Count -ge 3) { $fs += (Ctx-Val $y[1]) / 4 } }
    $R.Add("G`tinstructions`t`t1")
    foreach ($x in $files) {
        $y = $x.Split("`t"); if ($y.Count -lt 3) { continue }
        $tk = if ($S.instr -gt 0 -and $fs -gt 0) { Ctx-Num (Ctx-Rnd ((Ctx-Val $y[1]) / 4 * $sc['instructions'] / $fs)) } else { '' }
        $R.Add("I`tinstructions`t" + (Ctx-Short $y[0]) + "`t$tk`t" + $(if ($S.instr -gt 0) { $y[2] } else { '這次對話沒讀到' }) + "`t" + $y[0] + "`t")
    }
    $R.Add("G`tskills`t`t1")
    foreach ($e in $S.sk) { $R.Add("I`tskills`t" + $e[0] + "`t" + $(if ($S.skills -gt 0) { Ctx-Num (Ctx-Rnd ($e[1] * $sc['skills'] / $S.skills)) } else { '' }) + "`t" + $e[3] + "`t" + $e[2] + "`t") }
    $R.Add("G`ttools`t`t1"); $R.Add("G`tmcp`t`t1")
    $seen = New-Object 'System.Collections.Generic.HashSet[string]'
    foreach ($ns in $T.nso) {
        $g = if ($ism[$ns]) { 'mcp' } else { 'tools' }; $lst = @(Dict-Get $T.tlo $ns @())
        $R.Add("I`t$g`t$ns`t" + (Ctx-Num (Ctx-Rnd ($nst[$ns] * $f))) + "`t$($lst.Count) 個工具`t`t")
        foreach ($nm in $lst) { $R.Add("I`t$g`t$nm`t" + (Ctx-Num (Ctx-Rnd ($T.tw[$ns + "`t" + $nm] * $f))) + "`t`t`t$ns") }
        [void]$seen.Add($ns)
    }
    foreach ($e in $S.dl) { $R.Add("I`tmcp`t" + $e[0] + "`t" + (Ctx-Num (Ctx-Rnd ($e[1] * $f))) + "`t延後載入（只放名字和說明）`t`t"); [void]$seen.Add($e[0]) }
    foreach ($k in $conf) { if (-not $seen.Contains($k) -and -not $seen.Contains('mcp__' + $k)) { $R.Add("I`tmcp`t$k`t`t設定裡有，這次對話沒看到它的工具`t`t") } }
    $R.Add("G`tmsgs`t`t1")
    foreach ($x in @(@('你的訊息', $S.user), @('回覆', $S.reply), @('工具呼叫', $tcs), @('工具結果', $trs), @('其他', $S.other))) { $R.Add("I`tmsgs`t$($x[0])`t" + (Ctx-Num (Ctx-Rnd ($x[1] * $f))) + "`t`t`t") }
    $R.Add("G`ttool_results`t`t1")
    foreach ($k in (Dict-Keys $S.tc $S.tr)) { $R.Add("I`ttool_results`t$k`t" + (Ctx-Num (Ctx-Rnd (((Dict-Get $S.tc $k) + (Dict-Get $S.tr $k)) * $f))) + "`t" + (Ctx-Num (Dict-Get $S.tn $k)) + " 次`t`t") }
}
function Codex-Detail([string]$dir, $R, [string]$cpid = '') { # the rows for a Codex
    foreach ($x in @("H`ttool`tcodex", "H`tcompact`t/compact", "H`twith_text`t0", "H`tclear`t/new", "H`tsource`trollout", "H`texact`t0")) { $R.Add($x) }
    $f = Codex-Rollout $dir $cpid; if (-not $f) { $R.Add("H`terror`t找不到這個資料夾的 Codex 對話紀錄（~/.codex/sessions）"); return }
    $c = Codex-Ctx $dir $cpid; $u = Num-Of 'used' $c; $w = Num-Of 'window' $c
    foreach ($x in @(("H`tmodel`t" + (Str-Of 'model' $c)), "H`tused`t$u", "H`twindow`t$w", ("H`tpct`t" + (Num-Of 'pct' $c)))) { $R.Add($x) }
    if ((Ctx-Size $f) -gt $CtxDetailTail) { $R.Add("H`tbig`t1") }
    $mcp = New-List; $cf = Ctx-Join $CodexDir 'config.toml'
    if (Test-Path -LiteralPath $cf -PathType Leaf) { foreach ($l in (Read-Text $cf).Split("`n")) { $m = $McpTomlRx.Match($l); if ($m.Success) { $mcp.Add($m.Groups[1].Value.Replace('"', '')) } } }
    Codex-Scan $f $u $w (Codex-InstrFiles $dir) $mcp $R
    $R.Add("H`tnote`t總數是 Codex 自己記的（最後一次 token_count）；分到各類是從對話紀錄估的（大小 ÷ 4），照比例對到總數。Codex 自己顯示的 % 會先扣掉 12000（它的基本用量）。")
}

# ---------- omp ----------
function Omp-InstrFiles([string]$dir) { # the instruction files omp reads for DIR (as unix/kit's omp_instr_files)
    $o = New-List
    foreach ($f in @((Ctx-Join $OmpDir 'AGENTS.md'), (Ctx-Join (Ctx-Join $UserHome '.agent') 'AGENTS.md'), (Ctx-Join (Ctx-Join $UserHome '.agents') 'AGENTS.md'))) {
        if ((Ctx-Size $f) -gt 0) { Ctx-Files 'omp 帳號' @($f) $o; break }
    }
    Ctx-Files 'omp 帳號' @(Ctx-Join $OmpDir 'RULES.md') $o
    if ($dir) {
        $nat = Omp-Nat $dir; $lev = (Omp-Levels $dir); [Array]::Reverse($lev)
        foreach ($d in $lev) { $f = Omp-Pick $d $dir $nat; if ($f) { Ctx-Files '資料夾' @($f) $o } }
        if ($nat) { Ctx-Files '資料夾' @(Ctx-Join (Ctx-Join $nat '.omp') 'RULES.md') $o }
    }
    , $o
}
function Omp-SkillFiles([string]$dir) { # "name TAB bytes TAB path TAB where" for the skills omp may list: their name and description
    # ("where" as unix/kit has it: the skill's folder name)
    $o = New-List; $seen = New-Object 'System.Collections.Generic.HashSet[string]'
    $ds = @((Ctx-Join $OmpDir 'skills'), $AgentsSkills)
    if ($dir) {
        $nat = Omp-Nat $dir; if ($nat) { $ds += Ctx-Join (Ctx-Join $nat '.omp') 'skills' }
        foreach ($d in (Omp-Levels $dir)) {
            $x = Ctx-Join (Ctx-Join $d '.agents') 'skills'; if (-not (Ctx-SamePath $x $AgentsSkills)) { $ds += $x }
            $x = Ctx-Join $d '.claude'; if (-not (Ctx-SamePath $x $ClaudeDir)) { $ds += Ctx-Join $x 'skills' }
        }
    }
    foreach ($d in $ds) {
        if (-not [IO.Directory]::Exists($d)) { continue }
        $subs = [string[]]@(foreach ($x in [IO.Directory]::GetDirectories($d)) { $n = [IO.Path]::GetFileName($x); if (-not $n.StartsWith('.', $Ord)) { $n } })
        [Array]::Sort($subs, [StringComparer]::Ordinal)
        foreach ($n in $subs) {
            $f = Ctx-Join (Ctx-Join $d $n) 'SKILL.md'
            try { $text = [IO.File]::ReadAllText($f, $Utf8) } catch { continue }
            $nm = $n; $w = $n; $nn = ''; $de = ''; $c = 0
            foreach ($l in $text.Split("`n")) {
                if ($l -ceq '---') { $c++; if ($c -eq 2) { break }; continue }
                if ($c -eq 1 -and $l.StartsWith('name:', $Ord)) { $nn = $l -creplace '^name:[ \t]*', '' }
                if ($c -eq 1 -and $l.StartsWith('description:', $Ord)) { $de = $l -creplace '^description:[ \t]*', '' }
            }
            if ($nn -cne '') { $nm = $nn }
            if (-not $seen.Add($nm)) { continue }
            $o.Add("$nm`t$($Utf8.GetByteCount($nm) + $Utf8.GetByteCount($de) + 20)`t$f`t$(Ctx-Short $w)")
        }
    }
    , $o
}
function Omp-Num([string]$s, [string]$k) { $m = [regex]::Match($s, '"' + $k + '":([0-9]+)'); if ($m.Success) { $m.Groups[1].Value } else { '' } }
function Omp-MsgText([string]$s) { $i = $s.IndexOf(',"details":', $Ord); if ($i -ge 0) { $s.Substring(0, $i) } else { $s } }   # what is sent (not "details")
function Omp-DetailScan([string]$f, [string]$total, [string]$window, $files, $skills, $mcp, $R) { # the session -> rows
    $ek = New-List; $en = New-List; $ew = New-List 'double'; $el = New-List 'long'
    $lid = New-Dict 'long'; $cl = [long]0; $keep = ''; $summ = 0.0; $rb = $false; $nmt = ''; $tst = ''; $nr = [long]0
    $st = Ctx-Stream $f
    if ($st) {
        $rd = $st[0]; $first = $st[1]
        try {
            while ($true) {
                if ($null -ne $first) { $l = $first; $first = $null } else { $l = $rd.ReadLine(); if ($null -eq $l) { break } }
                $nr++
                $id = Ctx-Strv (Ctx-Head $l 200) 'id'; if ($id -cne '') { $lid[$id] = $nr }
                if ($l.StartsWith('{"type":"compaction"', $Ord)) { $cl = $nr; $keep = Ctx-Strv $l 'firstKeptEntryId'; $summ = $Utf8.GetByteCount((Ctx-Strv $l 'summary')) / 4; $rb = $false; continue }
                if ($l.StartsWith('{"type":"reset_boundary"', $Ord)) { $cl = $nr; $keep = ''; $summ = 0.0; $rb = $true; continue }
                if ($l.StartsWith('{"type":"custom_message"', $Ord)) { $ek.Add('at'); $en.Add((Ctx-Strv $l 'customType')); $ew.Add((Ctx-Wt (Omp-MsgText $l))); $el.Add($nr); continue }
                if (-not $l.StartsWith('{"type":"message"', $Ord)) { continue }
                $role = Ctx-Strv $l 'role'; $s = Omp-MsgText $l
                if ($role -ceq 'assistant') {
                    if ($l.Contains('"stopReason":"aborted"') -or $l.Contains('"stopReason":"error"')) { continue }
                    $i = $l.IndexOf('"contextSnapshot":{', $Ord); if ($i -ge 0) { $cs = $l.Substring($i); $nmt = Omp-Num $cs 'nonMessageTokens'; $tst = Omp-Num $cs 'toolSchemaTokens' }
                    foreach ($p in (Ctx-Parts $s $OmpPartRx)) {
                        if ($p.StartsWith('{"type":"text"', $Ord)) { $ek.Add('reply'); $en.Add(''); $ew.Add($Utf8.GetByteCount((Ctx-Strv $p 'text')) / 4); $el.Add($nr) }
                        elseif ($p.StartsWith('{"type":"toolCall"', $Ord)) { $ek.Add('tc'); $en.Add((Ctx-Unesc (Ctx-Strv $p 'name'))); $ew.Add((Ctx-Wt $p)); $el.Add($nr) }
                    }
                } elseif ($role -ceq 'toolResult') { $nm = Ctx-Unesc (Ctx-Strv $l 'toolName'); if ($nm -ceq '') { $nm = '?' }; $ek.Add('tr'); $en.Add($nm); $ew.Add((Ctx-Wt $s)); $el.Add($nr) }
                elseif ($role -ceq 'user') { $ek.Add('user'); $en.Add(''); $ew.Add((Ctx-Wt $s)); $el.Add($nr) }
                else { $ek.Add('other'); $en.Add($role); $ew.Add((Ctx-Wt $s)); $el.Add($nr) }
            }
        } finally { $rd.Dispose() }
    }
    $start = [long]1
    if ($cl) { $start = $cl + 1; if ($keep -cne '' -and $lid.ContainsKey($keep) -and $lid[$keep] -lt $cl) { $start = $lid[$keep] } }
    $tc = New-Dict; $tr = New-Dict; $tn = New-Dict; $at = New-Dict; $raw = New-Dict; $tcs = 0.0; $trs = 0.0; $ats = 0.0
    for ($e = 0; $e -lt $ek.Count; $e++) {
        if ($el[$e] -lt $start -or $el[$e] -eq $cl) { continue }
        $k = $ek[$e]; $wv = $ew[$e]
        if ($k -ceq 'tc') { Dict-Add $tc $en[$e] $wv; Dict-Add $tn $en[$e] 1; $tcs += $wv }
        elseif ($k -ceq 'tr') { Dict-Add $tr $en[$e] $wv; $trs += $wv }
        elseif ($k -ceq 'at') { Dict-Add $at $en[$e] $wv; $ats += $wv }
        else { Dict-Add $raw $k $wv }
    }
    if ($cl -and -not $rb) { $raw['summ'] = $summ }
    $ru = Dict-Get $raw 'user'; $rr = Dict-Get $raw 'reply'; $ro = Dict-Get $raw 'other'; $rs = Dict-Get $raw 'summ'
    $all = $ru + $rr + $tcs + $trs + $ats + $ro + $rs
    $fsz = 0.0; foreach ($x in $files) { $y = $x.Split("`t"); if ($y.Count -ge 3) { $fsz += (Ctx-Val $y[1]) / 4 } }
    $ssz = 0.0; foreach ($x in $skills) { $y = $x.Split("`t"); if ($y.Count -ge 4) { $ssz += (Ctx-Val $y[1]) / 4 } }
    $tv = Ctx-Val $total
    if ($nmt -cne '' -and $total -cne '') {
        # the numbers omp keeps: what is not the conversation, and of that the tools
        $tools = Ctx-Val $tst; $rest = (Ctx-Val $nmt) - $tools; if ($rest -lt 0) { $rest = 0 }
        $fi = $fsz; $sk = $ssz; if ($fi + $sk -gt $rest) { if ($fi + $sk -gt 0) { $fi = Ctx-Rnd ($fsz * $rest / ($fsz + $ssz)); $sk = $rest - $fi } }
        $fi = Ctx-Rnd $fi; $sk = Ctx-Rnd $sk; $sp = $rest - $fi - $sk
        $mt = $tv - (Ctx-Val $nmt); if ($mt -lt 0) { $mt = 0 }
        $R.Add("C`tsystem_prompt`t`t" + (Ctx-Num $sp) + "`tused`t1"); $R.Add("C`tsystem_tools`t`t" + (Ctx-Num $tools) + "`tused`t0")
        $R.Add("C`tinstructions`t`t" + (Ctx-Num $fi) + "`tused`t1"); $R.Add("C`tskills`t`t" + (Ctx-Num $sk) + "`tused`t1")
    } else {
        $ar = Ctx-Rnd $all; $mt = if ($total -cne '') { $tv } else { $ar }; if ($mt -gt $ar) { $mt = $ar }
        $sp = $(if ($total -cne '') { $tv } else { $ar }) - $mt; $fi = 0; $sk = 0
        $R.Add("C`tsystem_prompt`t=系統提示、工具、指示檔、Skills（估算）`t" + (Ctx-Num $sp) + "`tused`t1")
    }
    $f = if ($all -gt 0) { $mt / $all } else { 1 }
    $cm = Ctx-Rnd ($rs * $f); $R.Add("C`tmessages`t`t" + (Ctx-Num ($mt - $cm)) + "`tused`t1"); $R.Add("C`tcompaction`t`t" + (Ctx-Num $cm) + "`tused`t1")
    if ($window -cne '' -and (Ctx-Val $window) -gt 0 -and $total -cne '') { $fr = (Ctx-Val $window) - $tv; $R.Add("C`tfree_space`t`t" + (Ctx-Num $(if ($fr -gt 0) { $fr } else { 0 })) + "`tfree`t0") }
    $R.Add("G`tinstructions`t`t1")
    foreach ($x in $files) { $y = $x.Split("`t"); if ($y.Count -ge 3) { $R.Add("I`tinstructions`t" + (Ctx-Short $y[0]) + "`t" + $(if ($fsz -gt 0 -and $fi -gt 0) { Ctx-Num (Ctx-Rnd ((Ctx-Val $y[1]) / 4 * $fi / $fsz)) } else { '' }) + "`t" + $y[2] + "`t" + $y[0] + "`t") } }
    $R.Add("G`tskills`t`t1")
    foreach ($x in $skills) { $y = $x.Split("`t"); if ($y.Count -ge 4) { $R.Add("I`tskills`t" + $y[0] + "`t" + $(if ($ssz -gt 0 -and $sk -gt 0) { Ctx-Num (Ctx-Rnd ((Ctx-Val $y[1]) / 4 * $sk / $ssz)) } else { '' }) + "`t" + $y[3] + "`t" + $y[2] + "`t") } }
    $R.Add("G`tmcp`t`t1")
    $seen = New-Object 'System.Collections.Generic.HashSet[string]'
    foreach ($x in $mcp) { if ($x -cne '' -and $seen.Add($x)) { $R.Add("I`tmcp`t$x`t`t設定的 MCP（它的工具算在「系統工具」）`t`t") } }
    $R.Add("G`tmsgs`t`t1")
    foreach ($x in @(@('你的訊息', $ru), @('回覆', $rr), @('工具呼叫', $tcs), @('工具結果', $trs), @('附加內容', $ats), @('其他', $ro))) { $R.Add("I`tmsgs`t$($x[0])`t" + (Ctx-Num (Ctx-Rnd ($x[1] * $f))) + "`t`t`t") }
    if ($cm -gt 0) { $R.Add("I`tmsgs`t壓縮後的摘要`t" + (Ctx-Num $cm) + "`t`t`t") }
    $R.Add("G`ttool_results`t`t1")
    foreach ($k in (Dict-Keys $tc $tr)) { $R.Add("I`ttool_results`t$k`t" + (Ctx-Num (Ctx-Rnd (((Dict-Get $tc $k) + (Dict-Get $tr $k)) * $f))) + "`t" + (Ctx-Num (Dict-Get $tn $k)) + " 次`t`t") }
    $R.Add("G`tattachments`t`t1")
    foreach ($k in $at.Keys) { $R.Add("I`tattachments`t$k`t" + (Ctx-Num (Ctx-Rnd ($at[$k] * $f))) + "`t`t`t") }
}
function Omp-McpNames([string]$dir) { # the MCP servers omp has there (its own, the folder's, the folder's Codex ones)
    $mcp = New-List; $mf = @(Ctx-Join $OmpDir 'mcp.json'); if ($dir) { $mf += @((Ctx-Join (Ctx-Join $dir '.omp') 'mcp.json'), (Ctx-Join $dir '.mcp.json'), (Ctx-Join $dir 'mcp.json'), (Ctx-Join (Ctx-Join $dir '.claude') 'mcp.json'), (Ctx-Join (Ctx-Join $dir '.claude') '.mcp.json')) }
    foreach ($x in $mf) { if (Test-Path -LiteralPath $x -PathType Leaf) { foreach ($k in @(Json-Keys $x @('mcpServers'))) { $mcp.Add($k) } } }
    if ($dir) { $x = Ctx-Join (Ctx-Join $dir '.codex') 'config.toml'
        if ((Test-Path -LiteralPath $x -PathType Leaf) -and -not (Ctx-SamePath (Ctx-Join $dir '.codex') $CodexDir)) {
            foreach ($l in (Read-Text $x) -split "`n") { if ($l.TrimEnd("`r") -cmatch '^[ \t]*\[mcp_servers\.([^\].]*)\][ \t]*$') { $mcp.Add($Matches[1].Replace('"', '')) } } } }
    , $mcp
}
function Omp-Detail([string]$opid, [string]$dir, $R) { # the rows for an omp
    foreach ($x in @("H`ttool`tomp", "H`tcompact`t/compact", "H`twith_text`t1", "H`tclear`t/new", "H`tsource`tsession", "H`texact`t0")) { $R.Add($x) }
    $f = Omp-Session $opid $dir; if (-not $f) { $R.Add("H`terror`t找不到這個 omp 的 session（~/.omp/agent/sessions）"); return }
    $c = Omp-Ctx $opid $dir
    foreach ($x in @(("H`tmodel`t" + (Str-Of 'model' $c)), ("H`tused`t" + (Num-Of 'used' $c)), ("H`twindow`t" + (Num-Of 'window' $c)))) { $R.Add($x) }
    $mcp = Omp-McpNames $dir
    Omp-DetailScan $f (Num-Of 'used' $c) (Num-Of 'window' $c) (Omp-InstrFiles $dir) (Omp-SkillFiles $dir) $mcp $R
    $R.Add("H`tnote`t總數和「系統工具」是 omp 自己記的（最後一次回覆的 context 快照）；其他分類和細項是從檔案和對話紀錄估的（大小 ÷ 4），照比例對到 omp 的數字。指示檔和 skills 是照現在的檔案估的。")
}

function Ctx-Rows([string]$cpid, [string]$tool, [string]$dir, $R) { # the rows for one agent
    if ($tool -ceq 'claude') { Claude-Detail $cpid $dir $R }
    elseif ($tool -ceq 'codex') { Codex-Detail $dir $R $cpid }
    elseif ($tool -ceq 'omp') { Omp-Detail $cpid $dir $R }
    else { $R.Add("H`terror`t不是 Claude Code、Codex 或 omp") }
}
function Ctx-Detail([string]$cpid, [string]$tool, [string]$dir, [bool]$fresh) { # the detail JSON, kept a minute
    $f = Join-Path $CtxDir "detail-$cpid.json"; $now = Unix-Now
    $ttl = if ($env:KIT_CTX_DETAIL_TTL) { $env:KIT_CTX_DETAIL_TTL } else { '60' }
    if (-not $fresh -and (Test-Path -LiteralPath $f -PathType Leaf)) {
        $j = ''; try { $j = (Read-Text $f).TrimEnd("`n") } catch { }
        $at = Num-Of 'at' $j
        if ($at -and $ttl -cmatch '^-?[0-9]+\z' -and $now - [long]$at -lt [long]$ttl -and $now - [long]$at -ge 0 -and (Str-Of 'tool' $j) -ceq $tool) { [Console]::Out.Write($j + "`n"); return }
    }
    $R = New-List
    Ctx-Rows $cpid $tool $dir $R
    $j = Ctx-Assemble $R ([string]$now)
    try { Ensure-Dir $CtxDir; $tmp = "$f.$PID"; [IO.File]::WriteAllText($tmp, $j + "`n", $Utf8); Move-Over $tmp $f } catch { }
    [Console]::Out.Write($j + "`n")
}

# ---------- kit files: the files an agent read or changed ----------
# The same JSON line as unix/kit (its comments there say what is taken from each tool's log). Only paths are taken from
# a log, and of what was said only the start of the person's messages (turns' "text", 30 characters at most). Each
# log: its last KIT_CTX_TAIL bytes (8 MB).
$script:FilesMax = 200
$script:TurnsMax = 30
$script:TurnFiles = 50
$script:FilesNoTurn = [string][char]1
$script:FilesTsNormRx = [regex]'^[0-9]{4}-[0-9]{2}-[0-9]{2}T[0-9]{2}:[0-9]{2}:[0-9]{2}(\.[0-9]+)?(Z|[+-][0-9]{2}:?[0-9]{2})?\z'
$script:FilesLeadRx = [regex]'^(?:[ \t]|\\[nrtf])+'
$script:FilesSkipRx = [regex]'^(?:<command-name>|<command-message>|<local-command-stdout>|<local-command-caveat>|Caveat:|\[Request interrupted|<task-notification>|<bash-input>|<bash-stdout>|<bash-stderr>|<environment_context>|<user_instructions>)'
$script:FilesStrRx = [regex]'^"((?:[^"\\]|\\.)*)"'
function Files-Div([long]$a, [long]$b) { [long][Math]::Truncate($a / $b) }   # (as awk's int(a / b))
function Files-TsNorm([string]$x) { # a timestamp as YYYY-MM-DDTHH:MM:SSZ (UTC), else ''
    $m = $FilesTsNormRx.Match($x); if (-not $m.Success) { return '' }
    $z = $m.Groups[2].Value
    if (-not $z -or $z -ceq 'Z') { return $x.Substring(0, 19) + 'Z' }
    [long]$o = ([int]$z.Substring(1, 2) * 60 + [int]$z.Substring($z.Length - 2, 2)) * $(if ($z[0] -ceq [char]'-') { -1 } else { 1 })
    [long]$y = [int]$x.Substring(0, 4); [long]$mo = [int]$x.Substring(5, 2); [long]$d = [int]$x.Substring(8, 2)
    if ($mo -le 2) { $y-- }; $era = Files-Div $y 400; $yoe = $y - $era * 400   # (days from 1970-01-01: H. Hinnant)
    $doe = $yoe * 365 + (Files-Div $yoe 4) - (Files-Div $yoe 100) + (Files-Div (153 * $(if ($mo -gt 2) { $mo - 3 } else { $mo + 9 }) + 2) 5) + $d - 1
    $mi = ($era * 146097 + $doe - 719468) * 1440 + [int]$x.Substring(11, 2) * 60 + [int]$x.Substring(14, 2) - $o
    $dd = Files-Div $mi 1440; if ($dd * 1440 -gt $mi) { $dd-- }; $mi -= $dd * 1440
    $dd += 719468; $era = Files-Div $dd 146097; $doe = $dd - $era * 146097
    $yoe = Files-Div ($doe - (Files-Div $doe 1460) + (Files-Div $doe 36524) - (Files-Div $doe 146096)) 365
    $y = $yoe + $era * 400; $doe -= 365 * $yoe + (Files-Div $yoe 4) - (Files-Div $yoe 100); $mp = Files-Div (5 * $doe + 2) 153
    $d = $doe - (Files-Div (153 * $mp + 2) 5) + 1; $mo = if ($mp -lt 10) { $mp + 3 } else { $mp - 9 }; if ($mo -le 2) { $y++ }
    $y.ToString($Inv) + '-' + $mo.ToString('00', $Inv) + '-' + $d.ToString('00', $Inv) + 'T' + (Files-Div $mi 60).ToString('00', $Inv) + ':' + ($mi % 60).ToString('00', $Inv) + ':' + $x.Substring(17, 2) + 'Z'
}
function Files-Text([string]$s) { # the start of a message (S: JSON-escaped) for a turn, still escaped (as ttext in unix/kit);
    # FilesNoTurn: not a message the person sent
    while ($true) {
        $s = $FilesLeadRx.Replace($s, '', 1)
        if (-not $s.StartsWith('<system-reminder>', $Ord)) { break }
        $i = $s.IndexOf('</system-reminder>', $Ord); if ($i -lt 0) { return '' }
        $s = $s.Substring($i + 18)
    }
    if ($FilesSkipRx.IsMatch($s)) { return $FilesNoTurn }
    if ($s.StartsWith('<hc from=\"', $Ord) -and ($i = $s.IndexOf('\">', 11, $Ord)) -ge 0) {
        $s = 'hc ' + $s.Substring(11, $i - 11) + '：' + $s.Substring($i + 3).Replace('</hc>', '')
    }
    $o = New-Object Text.StringBuilder; $n = 0; $sp = $false; $cut = $false; $L = $s.Length; $i = 0
    while ($i -lt $L) {
        $c = [string]$s[$i]; $w = $false; $st = $true
        if ($c -ceq '\') {
            $e = if ($i + 1 -lt $L) { [string]$s[$i + 1] } else { '' }
            if ($e -ceq 'u') {
                $h = $s.Substring($i + 2, [Math]::Min(4, $L - $i - 2)).ToLowerInvariant()
                if ($h -cnotmatch '^[0-9a-f]{4}\z') { $i += 2; continue }
                $i += 6
                if ($h -cmatch '^00[01]' -or $h -ceq '007f') { if ([string]::CompareOrdinal($h, '0009') -ge 0 -and [string]::CompareOrdinal($h, '000d') -le 0) { $w = $true } else { continue } }
                else { $c = '\u' + $h; if ($h -cmatch '^d[c-f]') { $st = $false } }   # (a low surrogate: the same character)
            } elseif ($e -ceq 'n' -or $e -ceq 'r' -or $e -ceq 't' -or $e -ceq 'f') { $w = $true; $i += 2 }
            elseif ($e -ceq 'b') { $i += 2; continue }
            elseif ($e -ceq '"' -or $e -ceq '\') { $c = '\' + $e; $i += 2 }
            else { $c = $e; $i += 2 }
        } else {
            $i++; $v = [int][char]$c
            if ($v -eq 32 -or ($v -ge 9 -and $v -le 13)) { $w = $true }
            elseif ($v -lt 32 -or $v -eq 127) { continue }
            elseif ($v -ge 0xDC00 -and $v -le 0xDFFF) { $st = $false }               # (a low surrogate: the same character)
        }
        if ($w) { $sp = $true; continue }
        if ($st) {
            if ($sp -and $n -gt 0) { if ($n -eq 30) { $cut = $true; break }; [void]$o.Append(' '); $n++ }
            $sp = $false
            if ($n -eq 30) { $cut = $true; break }
            $n++
        }
        [void]$o.Append($c)
    }
    $r = $o.ToString()
    if ($cut) { if ($r.EndsWith(' ', $Ord)) { $r = $r.Substring(0, $r.Length - 1) }; $r += '…' }
    $r
}
function Files-FirstText([string]$s) { # the first text item in S (an array of content items) that has words, JSON-escaped
    while (($i = $s.IndexOf('{"type":"text","text":"', $Ord)) -ge 0) {
        $s = $s.Substring($i + 15); $x = Ctx-Strv $s 'text'; if ((Files-Text $x) -cne '') { return $x }
    }
    ''
}
function Files-FirstTs([string]$l) { $m = $FilesTsRx.Match($l); if ($m.Success) { $m.Value.Substring(13, $m.Length - 14) } else { '' } }
function Files-MsgText([string]$s) { # the message (S: from its content on): a string, or the first text in an array of items
    if ($s.StartsWith('"', $Ord)) { $m = $FilesStrRx.Match($s); if ($m.Success) { return $m.Groups[1].Value }; return '' }
    Files-FirstText $s
}
$script:FilesZero = '00000000000000000'
$script:FilesTsRx = [regex]'"timestamp":"[^"]*"'
$script:FilesChangeRx = [regex]'"(?:[^"\\]|\\.)*":\{(?:"type":)?"(add|update|delete)"'
$script:FilesKindRx = [regex]'"path":"((?:[^"\\]|\\.)*)","kind":\{"type":"(add|update|delete)"'
$script:FilesMoveRx = [regex]'"move_path":"((?:[^"\\]|\\.)*)"'
$script:FilesPatchRx = [regex]'\*\*\* (Add File|Update File|Delete File|Move to): '
$script:FilesHashRx = [regex]'(?:^|\\n)\[([^\]]+)#[0-9A-Za-z]+\]\\n'
$script:FilesUriRx = [regex]'^[A-Za-z][A-Za-z0-9+.-]+://'
function Files-Ptxt([string]$s, [int]$lv) { # the path after "*** Add File: " up to the end of its line (LV: 2 when the patch is a string in a string)
    $o = New-Object Text.StringBuilder; $i = 0
    while ($i -lt $s.Length) {
        $c = $s[$i]
        if ($c -eq [char]'"') { break }
        if ($c -eq [char]'\') {
            if ($lv -eq 1 -and $i + 1 -lt $s.Length -and $s[$i + 1] -eq [char]'\') { [void]$o.Append('\'); $i += 2; continue }
            if ($lv -eq 1 -and $i + 1 -lt $s.Length -and $s[$i + 1] -eq [char]'/') { [void]$o.Append('/'); $i += 2; continue }
            if ($lv -eq 2 -and $i + 3 -lt $s.Length -and $s.Substring($i, 4) -ceq '\\\\') { [void]$o.Append('\'); $i += 4; continue }
            break
        }
        [void]$o.Append($c); $i++
    }
    $o.ToString().TrimEnd([char]' ', [char]"`t")
}
function Files-Scan([string]$tool, [string]$f, [int]$fi, [bool]$main, $Keys, $Vals, [bool]$used = $false, $mcps = @(), [long]$from = 0, [long]$to = -1) { # the rows of one
    # log: a sort key (time, file, n) in KEYS, in VALS @(tag, path, turn) (turn: the main log's turn number, - for a sub-agent's) or a
    # turn's start @('turn', '', n, at, text); USED (kit used): the whole log, only the lines that can matter, and @(skill|mcp, name, turn, time)
    # FROM, TO (Used-First): only the lines from byte FROM up to byte TO (whole lines: TO is just after an LF)
    if ($to -ge 0) {
        try { $fs = New-Object IO.FileStream($f, [IO.FileMode]::Open, [IO.FileAccess]::Read, ([IO.FileShare]::ReadWrite -bor [IO.FileShare]::Delete))
              [void]$fs.Seek($from, [IO.SeekOrigin]::Begin); $o = @((New-Object IO.StreamReader($fs, $Utf8)), $false) } catch { return }
    } else { $o = Ctx-Open $f $(if ($used) { 0 } else { $CtxTail }); if (-not $o) { return } }
    $t = ''; $r = 0; $tn = 0; $last = ''; $touched = $false; $got = $from
    try {
        while ($null -ne ($l = $o[0].ReadLine())) {
            # shortcut: counts LF line ends (all three tools write them); a CR would make it read a little past TO
            if ($to -ge 0) { if ($got -ge $to) { break }; $got += $Utf8.GetByteCount($l) + 1 }
            if ($used) {
                if (-not $UsedPick[$tool].IsMatch($l)) { continue }
                $ua = Used-Line $tool $l $mcps
                if ($ua.Count -gt 0) {
                    if ($tool -ceq 'claude') {
                        $ms = $FilesTsRx.Matches($l)
                        $x = ''; if ($ms.Count -gt 0) { $x = $ms[$ms.Count - 1].Value; $x = $x.Substring(13, $x.Length - 14) }
                        if ($x) { $t = (($x -creplace '[^0-9]', '') + $FilesZero).Substring(0, 17) } elseif (-not $t) { $t = $FilesZero }
                    } else { $t = $FilesZero }
                    $tu = if ($main) { [string]$tn } else { '-' }
                    foreach ($e in $ua) { $r++; $Keys.Add($t + $fi.ToString('D6', $Inv) + $r.ToString('D10', $Inv)); $Vals.Add(@($e[0], $e[1], $tu, $t)) }
                }
            }
            $add = New-Object 'System.Collections.Generic.List[object]'; $traw = $null; $tat = ''
            if ($tool -ceq 'claude') {
                if ($l.StartsWith('{"type":"api-request', $Ord)) { continue }
                $k = -1; if ($main -and $l.Contains('"type":"user"')) { $k = $l.IndexOf('"message":{"role":"user","content":', $Ord) }
                if ($k -ge 0 -and -not $l.Contains('"isMeta":true') -and -not $l.Contains('"isCompactSummary":true')) {
                    $ms = $FilesTsRx.Matches($l)
                    $x = ''; if ($ms.Count -gt 0) { $x = $ms[$ms.Count - 1].Value; $x = $x.Substring(13, $x.Length - 14) }
                    if ($x) { $t = (($x -creplace '[^0-9]', '') + $FilesZero).Substring(0, 17) } elseif (-not $t) { $t = $FilesZero }
                    $s = $l.Substring($k + 35)
                    if ($s.StartsWith('[', $Ord) -and $s.Contains('"type":"tool_result"')) { continue }
                    $traw = Files-MsgText $s; $tat = $x
                } elseif (-not $l.Contains('"type":"assistant"') -or -not $l.Contains('"type":"tool_use"')) { continue }
            }
            if ($tool -ceq 'claude' -and $null -eq $traw) {
                $ms = $FilesTsRx.Matches($l)
                $x = ''; if ($ms.Count -gt 0) { $x = $ms[$ms.Count - 1].Value; $x = $x.Substring(13, $x.Length - 14) }
                if ($x) { $t = (($x -creplace '[^0-9]', '') + $FilesZero).Substring(0, 17) } elseif (-not $t) { $t = $FilesZero }
                $i = $l.IndexOf('"content":[', $Ord); $bl = if ($i -ge 0) { Ctx-Blocks $l ($i + 10) } else { @() }   # (whatever order the keys come in)
                foreach ($b in $bl) {
                    if ((Dict-Get $b.f 'type' '') -cne 'tool_use') { continue }
                    $seg = $b.t; $n = Dict-Get $b.f 'name' ''; $g = ''
                    if ($n -ceq 'Read') { $g = 'read' } elseif ($n -ceq 'Write') { $g = 'write' } elseif ($n -ceq 'Edit' -or $n -ceq 'MultiEdit' -or $n -ceq 'NotebookEdit') { $g = 'edit' }
                    if (-not $g) { continue }
                    $p = Ctx-Strv $seg 'file_path'; if (-not $p) { $p = Ctx-Strv $seg 'notebook_path' }
                    if ($p) { $add.Add(@($g, (Ctx-Unesc $p))) }
                }
            } elseif ($tool -ceq 'codex') {
                $t = $FilesZero
                $i = $l.IndexOf('"changes":', $Ord); $u = -1; $j = -1
                if ($l.Contains('"type":"event_msg"')) { $u = $l.IndexOf('"payload":{"type":"user_message"', $Ord) }
                if ($u -lt 0 -and $l.Contains('"type":"item_completed"')) { $j = $l.IndexOf('"item":{"type":"UserMessage"', $Ord) }
                if ($u -ge 0) {
                    $s = $l.Substring($u + 10); $k = Ctx-Strv $s 'kind'; if ($k -and $k -cne 'plain') { continue }
                    $traw = Ctx-Strv $s 'message'; $tat = Files-FirstTs $l
                } elseif ($j -ge 0) {
                    $s = $l.Substring($j); $k = $s.IndexOf('"content":[', $Ord); if ($k -lt 0) { continue }
                    $traw = Files-FirstText $s.Substring($k + 11); $tat = Files-FirstTs $l
                } elseif (($l.Contains('"type":"FileChange"') -or $l.Contains('"type":"patch_apply_')) -and $i -ge 0) {
                    $s = $l.Substring($i + 10)
                    foreach ($m in $FilesChangeRx.Matches($s)) {
                        $v = $m.Value; $add.Add(@($(if ($m.Groups[1].Value -ceq 'add') { 'write' } else { 'edit' }), (Ctx-Unesc $v.Substring(1, $v.IndexOf('":{', $Ord) - 1))))
                    }
                    foreach ($m in $FilesKindRx.Matches($s)) { $add.Add(@($(if ($m.Groups[2].Value -ceq 'add') { 'write' } else { 'edit' }), (Ctx-Unesc $m.Groups[1].Value))) }
                    foreach ($m in $FilesMoveRx.Matches($s)) { $add.Add(@('edit', (Ctx-Unesc $m.Groups[1].Value))) }
                } elseif ($l.Contains('"type":"custom_tool_call"') -or $l.Contains('"type":"function_call"')) {
                    $pos = 0
                    foreach ($m in $FilesPatchRx.Matches($l)) {
                        $b = [Math]::Max($pos, $m.Index - 3); $lv = if ($l.Substring($b, $m.Index - $b) -ceq '\\n') { 2 } else { 1 }
                        $pos = $m.Index + $m.Length
                        $add.Add(@($(if ($m.Groups[1].Value -ceq 'Add File') { 'write' } else { 'edit' }), (Files-Ptxt $l.Substring($pos) $lv)))
                    }
                }
            } elseif ($tool -ceq 'omp') {
                $t = $FilesZero; $k = -1
                if ($l.Contains('"type":"message"')) { $k = $l.IndexOf('"message":{"role":"user","content":', $Ord) }
                if ($k -ge 0) { $traw = Files-MsgText $l.Substring($k + 35); $tat = Files-FirstTs $l }
                elseif (-not $l.Contains('"role":"assistant"') -or -not $l.Contains('{"type":"toolCall"')) { continue }
                $s = $l; $i = $s.IndexOf('{"type":"toolCall"', $Ord)
                while ($i -ge 0) {
                    $s = $s.Substring($i + 18); $i = $s.IndexOf('{"type":"toolCall"', $Ord)
                    $seg = if ($i -ge 0) { $s.Substring(0, $i) } else { $s }
                    $n = Ctx-Strv $seg 'name'; if ($n -cne 'read' -and $n -cne 'edit' -and $n -cne 'write') { continue }
                    $k = $seg.IndexOf('"arguments":{', $Ord); if ($k -lt 0) { continue }
                    $a = $seg.Substring($k + 12); $p = Ctx-Unesc (Ctx-Strv $a 'path')
                    if ($n -ceq 'read') { $p = $p -creplace ':[0-9][0-9,-]*\z', '' }
                    $add.Add(@($n, $p))
                    if ($n -cne 'edit') { continue }
                    $x = Ctx-Strv $a 'input'; $q = 0   # hashline edits: a [path#hash] line before each file
                    while (($m = $FilesHashRx.Match($x, $q)).Success) { $add.Add(@('edit', (Ctx-Unesc $m.Groups[1].Value))); $q = $m.Index + $m.Length - 2 }
                }
            }
            if ($null -ne $traw) {   # a turn starts (Codex: a version that writes both a user_message event and a UserMessage item: one turn)
                if ($tool -ceq 'codex' -and $traw -ceq $last -and -not $touched) { continue }
                $x = Files-Text $traw; if ($x -ceq '' -or $x -ceq $FilesNoTurn) { continue }
                $r++; $tn++; $Keys.Add($t + '000000' + $r.ToString('D10', $Inv)); $Vals.Add(@('turn', '', [string]$tn, (Files-TsNorm $tat), $x))
                $last = $traw; $touched = $false; continue
            }
            $tu = if ($main) { [string]$tn } else { '-' }
            foreach ($e in $add) {
                if (-not $e[1] -or ($tool -ceq 'omp' -and $FilesUriRx.IsMatch($e[1]))) { continue }
                $r++; $Keys.Add($t + $fi.ToString('D6', $Inv) + $r.ToString('D10', $Inv)); $Vals.Add(@($e[0], $e[1], $tu)); $touched = $true
            }
        }
    } finally { $o[0].Dispose() }
}
function Files-Rows([string]$tool, [string]$log, [bool]$used = $false, $mcps = @()) { # @(tag, path, turn) of every file the log (and, Claude, its
    # sub-agents) shows, and the turns' starts, oldest first (USED: kit used's rows too)
    if (@('claude', 'codex', 'omp') -cnotcontains $tool -or -not $log -or -not (Test-Path -LiteralPath $log -PathType Leaf)) { return , @() }
    $fs = @($log); $mf = $log
    if ($tool -ceq 'claude') {   # the oldest file first (as ls -tr)
        $sd = Join-Path $log.Substring(0, $log.Length - 6) 'subagents'
        $mf = (Get-Item -LiteralPath $log).FullName
        $all = @(Get-Item -LiteralPath $log) + @(Get-ChildItem -LiteralPath $sd -Filter '*.jsonl' -File -ErrorAction SilentlyContinue | Where-Object { $_.Name.EndsWith('.jsonl', $Ord) })
        $fs = @($all | Sort-Object @{ Expression = { $_.LastWriteTimeUtc }; Ascending = $true }, @{ Expression = { $_.FullName }; Descending = $true } | ForEach-Object { $_.FullName })
    }
    $K = New-List; $V = New-Object 'System.Collections.Generic.List[object]'; $fi = 0
    foreach ($f in $fs) { if (-not (Test-Path -LiteralPath $f -PathType Leaf)) { continue }; $fi++; Files-Scan $tool $f $fi ($f -ceq $mf) $K $V $used $mcps }
    $ka = $K.ToArray(); $ix = New-Object 'int[]' $ka.Length; for ($i = 0; $i -lt $ix.Length; $i++) { $ix[$i] = $i }
    [Array]::Sort($ka, $ix, [StringComparer]::Ordinal)   # (an index: PowerShell may hand Sort a copy of an object[])
    $out = New-Object 'System.Collections.Generic.List[object]'; foreach ($i in $ix) { $out.Add($V[$i]) }
    , $out
}
function Files-Git([string]$dir) { # what git status shows in the repo DIR is in (absolute; a rename: its new name)
    $out = New-List
    if (-not $dir -or -not (Test-Path -LiteralPath $dir -PathType Container)) { return , $out }
    $g = Prog-Path 'git'; if (-not $g) { return , $out }
    $old = $ErrorActionPreference; $ErrorActionPreference = 'Continue'; $ol = $env:GIT_OPTIONAL_LOCKS; $env:GIT_OPTIONAL_LOCKS = '0'
    try {
        $top = "$(& $g -C $dir rev-parse --show-toplevel 2>$null)".Trim()
        if ($LASTEXITCODE -ne 0 -or -not $top) { return , $out }
        $z = (@(& $g -C $dir status --porcelain -z --ignore-submodules=all 2>$null) | ForEach-Object { "$_" }) -join "`n"
        if ($LASTEXITCODE -ne 0) { return , $out }
        $skip = $false
        foreach ($e in $z.Split([char]0)) {
            if ($skip) { $skip = $false; continue }
            if ($e.Length -le 3) { continue }
            if ($e.Substring(0, 2) -cmatch '[RC]') { $skip = $true }
            $out.Add($top + '/' + $e.Substring(3))
        }
    } finally { $ErrorActionPreference = $old; $env:GIT_OPTIONAL_LOCKS = $ol }
    , $out
}
function Files-Abs([string]$p, [string]$dir) { # absolute (a relative one under DIR; ~/ is the home folder); a drive letter (or \\server): with /
    if ($p.StartsWith('~/', $Ord) -and $UserHome) { $p = $UserHome + $p.Substring(1) }
    if (-not $p.StartsWith('/', $Ord) -and $p -cnotmatch '^[A-Za-z]:[\\/]' -and -not $p.StartsWith('\\', $Ord)) {
        if (-not $dir) { return '' }
        while ($p.StartsWith('./', $Ord)) { $p = $p.Substring(2) }
        $p = ($dir -creplace '[\\/]+\z', '') + '/' + $p
    }
    if ($p -cmatch '^[A-Za-z]:[\\/]' -or $p.StartsWith('\\', $Ord)) { $p = $p.Replace('\', '/') }
    while (($i = $p.IndexOf('/./', $Ord)) -ge 0) { $p = $p.Substring(0, $i + 1) + $p.Substring($i + 3) }
    $p
}
function Files-Pick($rows, $gits, [string]$dir) { # newest first, one per path (with a drive letter: compared ignoring case); then the git ones
    $seen = New-Object 'System.Collections.Generic.HashSet[string]' ([StringComparer]::Ordinal)
    $out = New-Object 'System.Collections.Generic.List[object]'
    $all = New-Object 'System.Collections.Generic.List[object]'
    for ($i = $rows.Count - 1; $i -ge 0; $i--) { if ($rows[$i][0] -cne 'turn') { $all.Add($rows[$i]) } }
    foreach ($p in $gits) { $all.Add(@('git', $p)) }
    foreach ($e in $all) {
        $p = Files-Abs $e[1] $dir; if (-not $p) { continue }
        $k = if ($p -cmatch '^[A-Za-z]:/' -or $p.StartsWith('//', $Ord)) { $p.ToLowerInvariant() } else { $p }
        if ($seen.Add($k)) { $out.Add(@($e[0], $p)) }
    }
    , $out
}
function Files-Turns($rows, [string]$dir) { # the turns, newest first (n 0, the files before the first one seen, last): @(n, at, text, files
    # @(tag, path) newest first, one per path); a sub-agent's touch: in the turn that started last before it (the rows are in time order)
    $cur = 0; $top = 0; $at = @{}; $tx = @{}; $tu = New-Object 'int[]' $rows.Count
    for ($i = 0; $i -lt $rows.Count; $i++) {
        $e = $rows[$i]
        if ($e[0] -ceq 'turn') { $cur = [int]$e[2]; if ($cur -gt $top) { $top = $cur }; $at[$cur] = $e[3]; $tx[$cur] = $e[4]; continue }
        $tu[$i] = if ($e[2] -ceq '-') { $cur } else { [int]$e[2] }
    }
    $seen = New-Object 'System.Collections.Generic.HashSet[string]' ([StringComparer]::Ordinal); $lists = @{}
    for ($i = $rows.Count - 1; $i -ge 0; $i--) {
        $e = $rows[$i]; if ($e[0] -ceq 'turn') { continue }
        $p = Files-Abs $e[1] $dir; if (-not $p) { continue }
        $k = if ($p -cmatch '^[A-Za-z]:/' -or $p.StartsWith('//', $Ord)) { $p.ToLowerInvariant() } else { $p }
        if (-not $seen.Add([string]$tu[$i] + "`t" + $k)) { continue }
        if (-not $lists.ContainsKey($tu[$i])) { $lists[$tu[$i]] = New-Object 'System.Collections.Generic.List[object]' }
        $lists[$tu[$i]].Add(@($e[0], $p))
    }
    $out = New-Object 'System.Collections.Generic.List[object]'
    for ($u = $top; $u -ge 0; $u--) {
        if (-not $lists.ContainsKey($u)) { continue }
        $a = ''; $x = ''; if ($u -gt 0) { $a = $at[$u]; $x = $tx[$u] }
        $out.Add(@($u, $a, $x, $lists[$u]))
    }
    , $out
}
# ---------- kit note: one or two lines an agent writes about where it is (the same files as unix/kit) ----------
$script:NoteDir = Join-Path $KitConf 'notes'
$script:NoteMax = 1000; $script:NoteKeep = 500
$script:US = [string][char]31
function Agent-Pid { # @(pid, tool) of the agent above this kit (claude, codex, omp: the program's own name, or a script by that name)
    $up = @{}; $cl = @{}
    if ($OnWindows) {
        foreach ($c in @(Get-CimInstance Win32_Process -Property ProcessId, ParentProcessId, CommandLine -ErrorAction SilentlyContinue)) { $up[[int]$c.ProcessId] = [int]$c.ParentProcessId; $cl[[int]$c.ProcessId] = [string]$c.CommandLine }
    } else {
        foreach ($l in @(& ps -A -o pid= -o ppid= -o args= 2>$null)) {
            $w = "$l".Trim() -split '\s+', 3
            if ($w.Count -ge 2 -and $w[0] -match '^[0-9]+$' -and $w[1] -match '^[0-9]+$') { $up[[int]$w[0]] = [int]$w[1]; $cl[[int]$w[0]] = $(if ($w.Count -gt 2) { $w[2] } else { '' }) }
        }
    }
    if (-not $up.ContainsKey($PID)) { return $null }
    $p = $up[$PID]
    for ($n = 0; $n -lt 12 -and $p -gt 1 -and $up.ContainsKey($p); $n++) {
        $w = @(@("$($cl[$p])".Trim() -split '\s+')[0..1] | Where-Object { $_ } | ForEach-Object { ($_.Trim('"') -split '[\\/]')[-1] })
        foreach ($x in $w) {
            if ($x -cmatch '^(claude|claude\.exe|claude\.js|cli\.js)$') { return , @($p, 'claude') }
            if ($x -cmatch '^(codex|codex\.exe|codex\.js)$') { return , @($p, 'codex') }
            if ($x -cmatch '^(omp|omp\.exe)$') { return , @($p, 'omp') }
        }
        $p = $up[$p]
    }
    $null
}
function Proc-Start([string]$p) { # when the process started ('' if unknown): the same text unix/kit writes on macOS / Linux
    if ($OnWindows) { try { return (Get-Process -Id ([int]$p) -ErrorAction Stop).StartTime.ToUniversalTime().ToString('yyyy-MM-ddTHH:mm:ss.fffZ') } catch { return '' } }
    ("$(& ps -o lstart= -p $p 2>$null)" -replace '\s+', ' ').Trim()
}
function Proc-Alive([string]$p) { $null -ne (Get-Process -Id ([int]$p) -ErrorAction SilentlyContinue) }
function Note-Read([string]$p) { # @(tool, dir, at, text) of that note (P: a pid or codex-<thread>), or $null (none, or the pid was reused)
    $f = Join-Path $NoteDir $p
    if (-not (Test-Path -LiteralPath $f -PathType Leaf)) { return $null }
    $l = @([IO.File]::ReadAllText($f, $Utf8).TrimEnd("`n") -split "`n")
    if ($l.Count -lt 5) { return $null }
    if ($p -cmatch '^[0-9]+\z') { $st = Proc-Start $p; if ($st -and $l[0] -cne $st) { return $null } }   # another process now has that pid
    $t = ($l[4..($l.Count - 1)] -join "`n")
    if (-not $t) { return $null }
    $c = @($l[1].Split("`t")); while ($c.Count -lt 3) { $c += '' }                 # the tool, then the tab and its agent
    , @($c[0], $l[2], $l[3], $t, $c[1], $c[2])
}
function Codex-ThreadOf([string]$p) { # the thread id of the Codex in process P (the rollout it has open, else its folder's newest), or ''
    $g = Agent-Guess $p '' ''; if ([string]$g[0] -cne 'codex') { return '' }
    $f = Codex-Rollout ([string]$g[1]) $p; if (-not $f) { return '' }
    $b = [IO.Path]::GetFileNameWithoutExtension($f); if ($b.Length -lt 36) { return '' }
    $t = $b.Substring($b.Length - 36); if ($t -cmatch '^[0-9a-f-]+\z') { return $t }; ''
}
function Note-Find([string]$p) { # @(tool, dir, at, text, session) of that process's note, else (a Codex in its sandbox) its thread's
    $r = Note-Read $p; if ($r) { return , @($r[0], $r[1], $r[2], $r[3], '', $r[4], $r[5]) }
    $t = Codex-ThreadOf $p; if (-not $t) { return $null }
    $r = Note-Read "codex-$t"; if ($r) { return , @($r[0], $r[1], $r[2], $r[3], $t, $r[4], $r[5]) }
    $null
}
function Note-Json([string]$p, [string]$sess = '', $task = $null) { # task: TASK when given, else the task its tab has now (tab.tsv)
    $pj = if ($p) { $p } else { 'null' }
    $r = $null
    if ($sess) { $x = Note-Read "codex-$sess"; if ($x) { $r = @($x[0], $x[1], $x[2], $x[3], $sess, $x[4], $x[5]) } } else { $r = Note-Find $p }
    if ($r) {
        $tk = if ($null -ne $task) { [string]$task } elseif ($r[5]) { Tab-Get (Tab-Dir $r[5]) 'task' } else { '' }
        return '{"pid": ' + $pj + ', "session": ' + $(if ($r[4]) { Json-S $r[4] } else { 'null' }) + ', "tool": ' + (Json-S $r[0]) + ', "dir": ' + (Json-S $r[1]) + ', "at": ' + $(if ($r[2]) { $r[2] } else { 'null' }) + ', "text": ' + (Json-S $r[3]) + ', "tab": ' + (Json-OrNull $r[5]) + ', "agent": ' + (Json-OrNull $r[6]) + ', "task": ' + (Json-Uint $tk) + '}'
    }
    '{"pid": ' + $pj + ', "session": null, "tool": null, "dir": null, "at": null, "text": null, "tab": null, "agent": null, "task": null}'
}
function Here-Tab([string]$p = '') { # @(tab, agent): the tab this runs in (kit open's KIT_TAB, else Herdr's HC_TERMINAL_ID; of process
    # P's start environment when given) and its agent (kit open --agent, kit tab bind) (as unix/kit's here_tab; KIT_TAB <machine>/<tab>: KIT_AGENT)
    $tb = if ($env:KIT_TAB) { [string]$env:KIT_TAB } else { [string]$env:HC_TERMINAL_ID }
    if ($p) { $e = @(Proc-Env ([int]$p)); $tb = ''; foreach ($k in 'KIT_TAB=', 'HC_TERMINAL_ID=') { if (-not $tb) { foreach ($l in $e) { if ([string]$l -and ([string]$l).StartsWith($k)) { $tb = ([string]$l).Substring($k.Length); break } } } } }
    elseif (Far-Tab $tb) { $ag = [string]$env:KIT_AGENT; if (-not (Valid-Name $ag)) { $ag = '' }; return , @($tb, $ag) }
    if ($tb -cnotmatch '^[A-Za-z0-9_][A-Za-z0-9._-]{0,63}\z') { return , @('', '') }
    $t = Tab-Dir $tb; $r = Tab-Get $t 'agent'
    , @($tb, $r)
}
function Note-Ago([string]$at) {
    $d = [long]([DateTimeOffset]::UtcNow.ToUnixTimeSeconds()) - [long]$(if ($at) { $at } else { 0 })
    if ($d -lt 60) { '剛剛' } elseif ($d -lt 3600) { "$([math]::Floor($d / 60)) 分鐘前" } elseif ($d -lt 86400) { "$([math]::Floor($d / 3600)) 小時前" } else { "$([math]::Floor($d / 86400)) 天前" }
}
function Note-Page([bool]$force, [string]$text, [string]$dir, $ht) { # this tab's agent-page status.json made from kit (the note TEXT, its pending
    # items, the card actions it has, done ones kept), "by": "kit"; not FORCE: only over one kit made (or none yet). The path, or '' (not written) (as unix/kit's note_page)
    $b = Join-Path $UserHome '.config/herdr-app/mods/agent-page'
    if (-not $ht[0] -or (Far-Tab $ht[0]) -or -not (Test-Path -LiteralPath $b -PathType Container)) { return '' }
    $d = Join-Path (Join-Path $b $(if (Test-Path -LiteralPath (Join-Path $b 'main.js') -PathType Leaf) { '.pages' } else { 'pages' })) $ht[0]   # (agent-page not installed here: pages/)
    $np = Join-Path $d 'status.json'
    if (-not $force -and (Test-Path -LiteralPath $np -PathType Leaf) -and -not ([IO.File]::ReadAllText($np, $Utf8)).Contains('"by": "kit"')) { return '' }
    if (-not $env:KIT_TASKS_HERE -and (Office-Get 'tasks')) {         # the questions are with the cards (Pend-Far): this tab's from there
        $sv = $script:DieThrow; $script:DieThrow = $true; $g = $null; $me = "$(Office-Get 'machine')/$($ht[0])"
        try { $g = ([string](Task-Far @('pending', '--json'))[0]) | ConvertFrom-Json } catch { } finally { $script:DieThrow = $sv }
        $w = @(if ($g) { foreach ($x in @($g.pending)) { if ([string]$x.tab -ceq $me) { '{"text": ' + (Json-S ([string]$x.what)) + ', "cmd": ' + (Json-S "kit pending answer $($x.id) …") + '}' } } })
    } else { $w = @(foreach ($id in @(Pend-Ids)) { $r = Pend-Read $id; if ($r -and $r[5] -ceq $ht[0]) { '{"text": ' + (Json-S $r[3]) + ', "cmd": ' + (Json-S "kit pending answer $id …") + '}' } }) }   # waiting: what this tab asked you
    [array]::Reverse($w)                                             # newest first
    $dg = New-List; $td = New-List; $dn = New-List 'object'; $fp = $null
    $out = @()
    if (-not $env:KIT_TASKS_HERE -and (Office-Get 'tasks')) {         # the cards on another machine: its page lines from there
        # shortcut: a kit error there (e.g. an older kit) ends this kit with exit 1 (Task-Far), after the note is written; upgrade when that bites
        $sv = $script:DieThrow; $script:DieThrow = $true
        try { $out = @(([string](Task-Far @('task', 'page'))[0]).Split("`n") | ForEach-Object { $_.TrimEnd("`r") } | Where-Object { $_ }) } catch { } finally { $script:DieThrow = $sv }
    } else { $out = @(Task-Cards 'page' @(Task-Ids) $false 0 '' '' 7200 @($ht[0], $ht[1], (Tab-Get (Tab-Dir $ht[0]) 'task'))) }
    foreach ($l in $out) {                                           # the card actions it has
        $c = @(([string]$l).Split([char]31)); if ($c.Count -lt 7) { continue }
        $x = "#$($c[0]) 行動 $($c[1])：$($c[3])"; $pj = Json-S $(if ($c[4]) { "#$($c[4])" } else { "任務 #$($c[0])" })
        if ($c[2] -ceq 'done') { $dn.Add(@([long]$c[5], ('{"text": ' + (Json-S $x) + ', "project": ' + $pj + ', "date": ' + (Json-S ([DateTimeOffset]::FromUnixTimeSeconds([long]$c[5]).ToLocalTime().ToString('yyyy-MM-dd'))) + '}'))) }
        elseif ($c[2] -ceq 'todo') { $td.Add('{"text": ' + (Json-S $x) + ', "project": ' + $pj + '}') }
        else { $dg.Add('{"text": ' + (Json-S ($x + $(if ($c[6]) { "（等 $($c[6])）" }))) + ', "project": ' + $pj + '}') }
        if ($c[2] -cne 'done' -and -not $fp) { $fp = $pj }
    }
    if ($text) { $dg.Insert(0, '{"text": ' + (Json-S ($text.Split("`n")[0])) + ', "project": ' + $(if ($fp) { $fp } else { Json-S (Split-Path -Leaf $dir) }) + '}') }   # the note: under its card, else its folder
    $dj = @($dn.ToArray() | Sort-Object { $_[0] } -Descending | Select-Object -First 20 | ForEach-Object { $_[1] })
    $tl = @($text.Split("`n")); $ti = if ($tl.Count -gt 1 -and $tl[1]) { $tl[1] } elseif ($ht[1]) { $ht[1] } else { $ht[0] }
    try { Ensure-Dir $d; Write-Text "$np.tmp" ('{"title": ' + (Json-S $ti) + ', "updated": ' + (Json-S ((Get-Date).ToString('yyyy-MM-ddTHH:mm:sszzz'))) + ', "by": "kit", "waiting": [' + ($w -join ', ') + '], "doing": [' + ($dg.ToArray() -join ', ') + '], "todo": [' + ($td.ToArray() -join ', ') + '], "done": [' + ($dj -join ', ') + "]}`n"); Move-Over "$np.tmp" $np } catch { return '' }
    $np
}
function Cmd-Note($rest) { # kit note [text...] [--task N] [--page] | --page | --clear | --pid PID [--json] [text...] | --history [--dir DIR] [--json]
    $use = '用法：kit note ["做了什麼；下一步"] [--task 編號] [--page] | kit note --page [--json] | kit note --clear | kit note --pid <pid> [--json] | kit note --history [--dir 資料夾 | --agent 名字] [--json]'
    $rest = @($rest); $tk = ''; $ag = ''; $own = $false; $cpid = ''; $tool = ''; $dir = ''; $json = $false; $clear = $false; $hist = $false; $pg = $false; $words = New-List; $sess = 
    for ($i = 0; $i -lt $rest.Count; $i++) {
        $a = [string]$rest[$i]
        if ($a -ceq '--json') { $json = $true; continue }
        if ($a -ceq '--clear') { $clear = $true; continue }
        if ($a -ceq '--history') { $hist = $true; continue }
        if ($a -ceq '--page') { $pg = $true; continue }
        if ($a -ceq '--') { for ($j = $i + 1; $j -lt $rest.Count; $j++) { $words.Add([string]$rest[$j]) }; break }
        if ($a -ceq '--pid' -or $a -ceq '--dir' -or $a -ceq '--agent' -or $a -ceq '--task') {
            if ($i + 1 -ge $rest.Count) { Die-C usage $use }
            $v = [string]$rest[++$i]; if ($a -ceq '--pid') { $cpid = $v } elseif ($a -ceq '--dir') { $dir = $v } elseif ($a -ceq '--task') { $tk = $v } else { $ag = $v }; continue
        }
        if ($a.StartsWith('-')) { Die-C usage $use }
        $words.Add($a)
    }
    if ($json) { $script:JsonOut = $true }
    if ($cpid -and $cpid -cnotmatch '^[0-9]+\z') { Die-C usage $use }
    if ($ag -and (-not $hist -or $dir)) { Die-C usage $use }
    $nf = -not $env:KIT_TASKS_HERE -and (Office-Get 'tasks')   # the cards on another machine (tasks=): the note goes there (as unix/kit's)
    if ($tk) { if (-not ($words.ToArray() -join ' ') -or $hist -or $clear) { Die-C usage $use }; if ($nf) { if ($tk -cnotmatch '^[0-9]+\z') { Die-C usage "任務編號只能是數字：$tk" } } else { [void](Task-N $tk) } }   # --task: only when writing
    if ($pg -and ($hist -or $clear -or $ag -or $dir)) { Die-C usage $use }
    if (-not $cpid -and -not $dir -and -not $ag) {              # the agent above (history: only for its folder)
        $ap = Agent-Pid
        if ($ap) { $cpid = [string]$ap[0]; $tool = [string]$ap[1]; $own = $true }
        elseif ($env:CODEX_THREAD_ID) {                           # in Codex's sandbox: no process list, its thread instead
            $sess = [string]$env:CODEX_THREAD_ID; $tool = 'codex'
            if ($sess -cnotmatch '^[0-9A-Za-z-]+\z') { Die-C no-agent "CODEX_THREAD_ID 不對：$sess" }
        }
        elseif (-not $hist) { Die-C no-agent '找不到上面的 agent（claude、codex、omp）：kit note 要在 agent 自己的 shell 裡跑，或用 --pid 指定' }
    }
    $hf = Join-Path $NoteDir 'history.tsv'
    if ($hist) {
        if (-not $ag) {                                          # by folder; by agent: what any tab with that agent wrote
            if (-not $dir -and $cpid) { $dir = Proc-Cwd ([int]$cpid) }
            if (-not $dir) { $dir = (Get-Location).ProviderPath }
        }
        $rows = New-List
        if (Test-Path -LiteralPath $hf) { foreach ($l in [IO.File]::ReadAllLines($hf, $Utf8)) { $f = @($l -split "`t"); if ($f.Count -ge 5 -and $(if ($ag) { $f.Count -ge 7 -and $f[6] -ceq $ag } else { $f[3] -ceq $dir })) { $rows.Add($l) } } }
        $sel = [string[]]$rows.ToArray(); if ($sel.Count -gt 20) { $sel = [string[]]$sel[($sel.Count - 20)..($sel.Count - 1)] }
        [array]::Reverse($sel)
        $sel = @(foreach ($l in $sel) { $f = @($l -split "`t"); while ($f.Count -lt 7) { $f += '' }; , $f })
        if ($json) {
            $items = @(foreach ($f in $sel) { '{"pid": ' + $(if ($f[1].StartsWith('codex-')) { 'null, "session": ' + (Json-S $f[1].Substring(6)) } else { $f[1] + ', "session": null' }) + ', "tool": ' + (Json-S $f[2]) + ', "dir": ' + (Json-S $f[3]) + ', "at": ' + $f[0] + ', "text": ' + (Json-S ($f[4].Replace($US, "`n"))) + ', "tab": ' + (Json-OrNull $f[5]) + ', "agent": ' + (Json-OrNull $f[6]) + '}' })
            Out-Json ($(if ($ag) { '{"agent": ' + (Json-S $ag) } else { '{"dir": ' + (Json-S $dir) }) + ', "notes": [' + ($items -join ', ') + ']}')
        } elseif ($sel.Count -eq 0) { Say "（$(if ($ag) { $ag } else { $dir }) 還沒有人寫過進度）" }
        else { foreach ($f in $sel) { Say "$(Note-Ago $f[0])（$($f[2]) $($f[1] -replace '^codex-', '')$(if ($f[5]) { "，格子 $($f[5])" })$(if ($f[6]) { "，$($f[6])" })）"; foreach ($x in $f[4].Split([char]31)) { Say "  $x" } } }
        return
    }
    $key = if ($sess) { "codex-$sess" } else { $cpid }
    if ($clear) { $f = Join-Path $NoteDir $key; if (Test-Path -LiteralPath $f) { Remove-Item -LiteralPath $f -Force }; Say '進度清掉了'; return }
    $text = ($words.ToArray() -join ' ')
    if (-not $text -and $pg) {                                       # --page: the status.json from kit (its newest note)
        $ht = if ($own -or $sess) { Here-Tab } else { Here-Tab $cpid }   # (as a note is written)
        $r = if ($sess) { Note-Read $key } else { Note-Find $cpid }
        $np = Note-Page $true $(if ($r) { [string]$r[3] } else { '' }) $(if ($r -and $r[1]) { [string]$r[1] } else { (Get-Location).ProviderPath }) $ht
        if (-not $np) { Die-C no-page '寫不了說明頁的 status.json（要在 Herdr 的格子裡跑，這台要有 ~/.config/herdr-app/mods/agent-page）' }
        if ($json) { Out-Json ('{"file": ' + (Json-S $np) + '}') } else { Say "說明頁進度寫好了：$np" }
        return
    }
    if (-not $text) {
        if ($json) { Out-Json (Note-Json $cpid $sess) }
        else { $r = if ($sess) { Note-Read $key } else { Note-Find $cpid }; if ($r) { Say $r[3]; Say "（$(Note-Ago $r[2])）" } else { Say '（還沒寫過進度）' } }
        return
    }
    # write: one or two lines, each trimmed, a TAB made a space
    $lines = @(($text -replace "[`t`r]", ' ') -split "`n" | ForEach-Object { $_.Trim(' ') } | Where-Object { $_ })
    if ($lines.Count -eq 0) { Die-C usage $use }
    if ($lines.Count -gt 2) { Die-C too-long '進度最多兩行：第一行寫剛做了什麼、下一步，第二行（選用）寫目標' }
    $text = $lines -join "`n"
    if ($Utf8.GetByteCount($text) -gt $NoteMax) { Die-C too-long "進度太長（最多 $NoteMax bytes）：寫一兩句就好" }
    if (-not $sess) {
        if (-not (Proc-Alive $cpid)) { Die-C no-agent "沒有這個程序：$cpid" }
        if (-not $tool) { $tool = [string](Agent-Guess $cpid '' '')[0] }
        $dir = Proc-Cwd ([int]$cpid)
    }
    if (-not $dir) { $dir = (Get-Location).ProviderPath }
    $ht = if ($own -or $sess) { Here-Tab } else { Here-Tab $cpid }      # --pid: that agent's tab
    try { Ensure-Dir $NoteDir } catch { }
    if (-not (Test-Path -LiteralPath $NoteDir -PathType Container)) { Die-C no-write "寫不進 $NoteDir（Codex 的沙箱：kit sync 會把它加到 config.toml 的 writable_roots，Codex 要重開）" }
    if (-not $sess) {                                            # (in a sandbox a live process may look gone: not there)
        foreach ($e in @(Get-ChildItem -LiteralPath $NoteDir -File -ErrorAction SilentlyContinue)) {   # notes of processes that are gone (history keeps them)
            if ($e.Name -cmatch '^[0-9]+\z' -and -not (Proc-Alive $e.Name)) { Remove-Item -LiteralPath $e.FullName -Force }
        }
    }
    foreach ($e in @(Get-ChildItem -LiteralPath $NoteDir -File -Filter 'codex-*' -ErrorAction SilentlyContinue)) {   # Codex threads: a week
        if ($e.LastWriteTime -lt (Get-Date).AddDays(-7)) { Remove-Item -LiteralPath $e.FullName -Force -ErrorAction SilentlyContinue }
    }
    $at = [string]([DateTimeOffset]::UtcNow.ToUnixTimeSeconds())
    $f = Join-Path $NoteDir $key
    try {
        Write-Text "$f.tmp" ($(if ($sess) { '' } else { Proc-Start $cpid }) + "`n$tool`t$($ht[0])`t$($ht[1])`n$dir`n$at`n$text`n"); Move-Over "$f.tmp" $f
        [IO.File]::AppendAllText($hf, "$at`t$key`t$tool`t$dir`t$($text.Replace("`n", $US))`t$($ht[0])`t$($ht[1])`n", $Utf8)
    } catch { Die-C no-write "寫不進 $NoteDir" }
    $all = [IO.File]::ReadAllLines($hf, $Utf8)
    if ($all.Count -gt $NoteKeep + 100) { [IO.File]::WriteAllText($hf, (($all[($all.Count - $NoteKeep)..($all.Count - 1)] -join "`n") + "`n"), $Utf8) }
    $th = $null
    if ($nf) { $n = if ($tk) { $tk } elseif ($ht[0]) { Tab-Get (Tab-Dir $ht[0]) 'task' } else { '' }   # (there: the card's own checks)
        if ($n -cmatch '^[0-9]+\z') { $sv = $script:DieThrow; $script:DieThrow = $true
            $th = @($n, '')
            try { $null = Task-Far @('task', 'say', $n, '--kind', 'note', '--', $text.Replace("`n", ' ')) } catch { Warn "進度沒記到任務 #$n 上（放卡片那台）" } finally { $script:DieThrow = $sv } }
    } else { $th = Task-Here $tk $ht[0]; if ($th) { Task-Add $th[1] 'note' $text.Replace("`n", $US) '' $ht[1] $ht[0] } }   # the task (--task, else the tab's) gets it too
    # shortcut: not --page with the cards on another machine (tasks=): not written (unix/kit does it in the background; hc exec here would wait), upgrade when Windows tabs need it
    if ($pg -or -not (Office-Get 'tasks')) { if (-not (Note-Page $pg $text $dir $ht) -and $pg) { Warn '寫不了說明頁的 status.json（要在 Herdr 的格子裡跑）' } }   # (not --page: only over one kit made)
    if ($json) { Out-Json (Note-Json $cpid $sess $(if ($th) { [string]$th[0] } else { '' })) } else { Say '進度記下了' }
}
# ---------- kit pending: what an agent (or a service) waits on its owner for (the same files as unix/kit) ----------
$script:PendDir = Join-Path $NoteDir 'pending'
$script:PendMax = 300
$script:TaskMax = 1500   # bytes; what is said on a card (say, act, meet, reply, goal)
$script:PendChoiceMax = 80   # bytes; each --choice (one line each after the 8 lines; kit pending answer: decisions.log, as unix/kit)
$script:PendUndo = 10        # seconds an answer can be taken back (kit pending undo; pending/.answered/<id>, as unix/kit)
function Proc-Up([string]$p) { # that process and the ones above it (at most 12, space separated), as unix/kit's proc_up
    $out = New-List; $i = 0
    while ($i -lt 12 -and $p -match '^[0-9]+$' -and [int]$p -gt 1) { $out.Add($p); $p = [string](Proc-Parent ([int]$p)); $i++ }
    $out.ToArray() -join ' '
}
$script:PageDir = Join-Path $UserHome '.config/herdr-app/mods/agent-page/.pages'   # the agents' pages (agent-page): <tab>/<time>-<title>.html (as unix/kit's PAGE_DIR)
function Page-Find([string]$text) { # the pages its words name (說明頁 <name>, 說明頁「<name>」), 4 at most (as unix/kit's page_find, #180)
    if (-not (Test-Path -LiteralPath $script:PageDir -PathType Container)) { return }
    $o = New-List
    foreach ($m in [regex]::Matches($text, '說明頁[ :：「〈　]*([^ ),」〉），、。「　]+)')) {
        $n = $m.Groups[1].Value -replace '\.html?$', ''; if ($Utf8.GetByteCount($n) -lt 4) { continue }
        foreach ($d in @(Get-ChildItem -LiteralPath $script:PageDir -Directory | Sort-Object Name)) {
            foreach ($x in @(Get-ChildItem -LiteralPath $d.FullName -File | Where-Object { $_.Name.Contains($n) -and $_.Name -match '\.htm' } | Sort-Object Name)) { if (-not $o.Contains($x.FullName)) { $o.Add($x.FullName) } }
        }
    }
    @($o.ToArray() | Select-Object -First 4)
}
function Page-Arg([string]$p) { # a --page: its path added to $script:PG (here: full and there; from another machine: <machine>:<its path>, kept; a web address as it is) (as unix/kit's page_arg)
    if ($p -cmatch '^https?://') { if ($p -match '\s') { Die-C usage '--page 的網址不能有空白' }; $script:PG.Add($p); return }
    if ($p -cmatch '^([a-z0-9][a-z0-9-]+):(/|[A-Za-z]:)') { if ($Matches[1] -cne (Office-Get 'machine')) { $script:PG.Add($p); return }; $p = $p.Substring($Matches[1].Length + 1) }
    if (-not [IO.Path]::IsPathRooted($p)) { $p = Join-Path (Get-Location).ProviderPath $p }
    if (-not (Test-Path -LiteralPath $p -PathType Leaf)) { Die-C not_found "沒有這個檔：$p（--page 給說明頁或設計稿的檔案）" }
    if ($p -match "[`t`n]") { Die-C usage '--page 的路徑不能有 tab 或換行' }
    $script:PG.Add($p); if ($script:PG.Count -gt 4) { Die-C usage '--page 最多 4 個' }
}
function Page-Union($a, $b) { $o = New-List; foreach ($x in @($a) + @($b)) { if ($x -and -not $o.Contains([string]$x) -and $o.Count -lt 4) { $o.Add([string]$x) } }; @($o.ToArray()) }   # (each once, 4 at most)
function Page-Json($paths) { # [{"path", "title", "machine"}] of those (<machine>:<path> from another machine) (as unix/kit's page_json)
    (@($paths | Where-Object { $_ } | ForEach-Object { $p = [string]$_; $m = 'null'
        if ($p -cmatch '^https?://') { $t = ($p -replace '[?#].*$', '' -replace '/+$', '' -split '/')[-1]; '{"path": null, "url": ' + (Json-S $p) + ', "title": ' + (Json-S $t) + ', "machine": null}'; return }   # (a web address: opened in the browser, t56k)
        if ($p -cmatch '^([a-z0-9][a-z0-9-]+):(/|[A-Za-z]:)') { $m = Json-S $Matches[1]; $p = $p.Substring($Matches[1].Length + 1) }
        $t = ($p -split '[\\/]')[-1] -replace '\.html?$', ''; '{"path": ' + (Json-S $p) + ', "url": null, "title": ' + (Json-S $t) + ', "machine": ' + $m + '}' }) -join ', ')
}
function Pend-Read([string]$id, [string]$file = '') { # @(pid, dir, at, what, up, tab, agent, choices (one a line), sign, fyi, say, in, blocking) of that item (FILE: that file instead), or $null (none, or its agent is gone)
    $f = if ($file) { $file } else { Join-Path $PendDir $id }
    if (-not (Test-Path -LiteralPath $f -PathType Leaf)) { return $null }
    $l = @([IO.File]::ReadAllText($f, $Utf8) -split "`n")
    while ($l.Count -lt 8) { $l += '' }
    $p = $l[1]
    if ($p -and -not $l[7]) {                                    # gone: no such process, or another process has that pid (an agent's waits on until done)
        if (-not (Proc-Alive $p)) { return $null }
        $st = Proc-Start $p; if ($st -and $l[0] -cne $st) { return $null }
    }
    if (-not $l[4]) { return $null }
    $rest = @(if ($l.Count -gt 8) { $l[8..($l.Count - 1)] })       # the choices; --sign: a line "<TAB>sign" (a choice never has a tab)
    $ch = @($rest | Where-Object { $_ -and -not $_.StartsWith("`t") }) -join "`n"
    $sy = ''; $tin = ''; $df = ''; $au = ''
    foreach ($x in $rest) { if ($x.StartsWith("`tsay`t", [StringComparison]::Ordinal)) { $sy = $x.Substring(5) } elseif ($x.StartsWith("`tin`t", [StringComparison]::Ordinal)) { $tin = $x.Substring(4) }
        elseif ($x.StartsWith("`tdefault`t", [StringComparison]::Ordinal)) { $df = $x.Substring(9) } elseif ($x.StartsWith("`tauto`t", [StringComparison]::Ordinal)) { $au = $x.Substring(6) } }
    $pg = @($rest | Where-Object { $_.StartsWith("`tpage`t", [StringComparison]::Ordinal) } | ForEach-Object { $_.Substring(6) })   # --page   # --say, --in, --default and its time (as unix/kit: the last one)
    $stp = @($rest | Where-Object { $_.StartsWith("`tstep`t", [StringComparison]::Ordinal) } | ForEach-Object { $_.Substring(6) })   # (#198) text TAB copy TAB note TAB open
    $ck = ''; $ckw = ''; $ckr = ''
    foreach ($x in $rest) { if ($x.StartsWith("`tcheck`t", [StringComparison]::Ordinal)) { $ck = $x.Substring(7) } elseif ($x.StartsWith("`tcheckwhat`t", [StringComparison]::Ordinal)) { $ckw = $x.Substring(11) } elseif ($x.StartsWith("`tcheckres`t", [StringComparison]::Ordinal)) { $ckr = $x.Substring(10) } }
    , @($p, $l[2], $l[3], $l[4], ($l[5] -replace '[^0-9 ]', ''), $l[6], $l[7], $ch, ($rest -ccontains "`tsign"), ($rest -ccontains "`tfyi"), $sy, $tin, ($rest -ccontains "`tblocking"), $df, $au, $pg, $stp, $ck, $ckw, $ckr)
}
function Pend-Ids { # the items' names, in byte order (as unix/kit lists them)
    if (-not (Test-Path -LiteralPath $PendDir -PathType Container)) { return }
    $n = [string[]]@(Get-ChildItem -LiteralPath $PendDir -File | Where-Object { -not $_.Name.EndsWith('.tmp') } | ForEach-Object { $_.Name })
    [Array]::Sort($n, [StringComparer]::Ordinal); $n
}
function Host-Short { if ($OnWindows) { [string]$env:COMPUTERNAME } else { "$(& hostname -s 2>$null)".Trim() } }
function Pend-Task([string]$id, [string]$since, $asks) { # the task item ID was asked in (its newest ask line at or after SINCE), or ''
    if ($null -eq $asks) { $asks = @(Task-Asks) }
    $s = [long]$(if ($since -match '^[0-9]+\z') { $since } else { 0 }); $b = [long]0; $t = ''
    foreach ($a in @($asks)) { if ($a[0] -ceq $id -and $a[1] -ge $s -and $a[1] -ge $b) { $b = $a[1]; $t = $a[2] } }
    $t
}
function Pend-StepsJson($steps) { # {"text", "copy", "note", "open"} items of the step lines (as unix/kit's pend_steps_json)
    (@($steps | Where-Object { $_ } | ForEach-Object { $c = @(([string]$_).Split("`t")); while ($c.Count -lt 4) { $c += '' }
        '{"text": ' + (Json-S $c[0]) + ', "copy": ' + (Json-OrNull $c[1]) + ', "note": ' + (Json-OrNull $c[2]) + ', "open": ' + $(if ($c[3]) { Page-Json @($c[3]) } else { 'null' }) + '}' })) -join ', '
}
function Pend-ChkJson([string]$r) { # {"state", "at", "why"} of "state TAB ms TAB why", none: null (as unix/kit's pend_chk_json)
    if (-not $r) { return 'null' }
    $c = @($r.Split("`t")); while ($c.Count -lt 3) { $c += '' }
    '{"state": ' + (Json-S $c[0]) + ', "at": ' + $(if ($c[1] -cmatch '^[0-9]+\z') { $c[1] } else { '0' }) + ', "why": ' + (Json-OrNull $c[2]) + '}'
}
$script:PendCheckSec = if ($env:KIT_PEND_CHECK_SEC -cmatch '^[0-9]+\z') { [long]$env:KIT_PEND_CHECK_SEC } else { 300 }   # a --check: the patrol runs it again at most this often
function Pend-CheckRes([string]$id, [string]$st, [string]$why) { # the item's checkres line (state, now in ms, why) replaced (as unix/kit's pend_checkres)
    $f = Join-Path $PendDir $id; if (-not (Test-Path -LiteralPath $f -PathType Leaf)) { return }
    $l = @([IO.File]::ReadAllText($f, $Utf8).TrimEnd("`n").Split("`n") | Where-Object { -not $_.StartsWith("`tcheckres`t", [StringComparison]::Ordinal) })
    try { Write-Text "$f.tmp" (($l -join "`n") + "`n`tcheckres`t$st`t$([DateTimeOffset]::UtcNow.ToUnixTimeSeconds())000`t$why`n"); Move-Over "$f.tmp" $f } catch { }
}
function Pend-Check([string]$id) { # @(passed, why): its --check run, 10 s at most, in its folder (sh -c; on Windows PowerShell) (as unix/kit's pend_check)
    $r = Pend-Read $id; if (-not $r -or -not $r[17]) { return , @($false, '') }
    Pend-CheckRes $id 'running' ''
    $psi = New-Object Diagnostics.ProcessStartInfo; $psi.UseShellExecute = $false; $psi.RedirectStandardOutput = $true; $psi.RedirectStandardError = $true; $psi.RedirectStandardInput = $true
    if ($OnWindows) { $psi.FileName = (Get-Process -Id $PID).Path; $psi.Arguments = '-NoProfile -EncodedCommand ' + [Convert]::ToBase64String([Text.Encoding]::Unicode.GetBytes($r[17])) }
    else { $psi.FileName = 'sh'; $psi.ArgumentList.Add('-c'); $psi.ArgumentList.Add($r[17]) }   # (pwsh 7 off Windows: ArgumentList, no quoting)
    $psi.WorkingDirectory = if ($r[1] -and (Test-Path -LiteralPath $r[1] -PathType Container)) { $r[1] } else { $UserHome }
    $why = ''; $ok = $false
    try { $pr = [Diagnostics.Process]::Start($psi); $pr.StandardInput.Close(); $o = $pr.StandardOutput.ReadToEndAsync(); $e = $pr.StandardError.ReadToEndAsync()
        if (-not $pr.WaitForExit(10000)) { try { $pr.Kill() } catch { }; $why = '檢查超過 10 秒沒跑完' }
        else { $ok = $pr.ExitCode -eq 0; $t = @(("$($o.Result)$($e.Result)" -replace "`r", '').Split("`n") | Where-Object { $_.Trim() }); if ($t.Count) { $why = $t[-1].Replace("`t", ' ') }; if ($why.Length -gt 200) { $why = $why.Substring(0, 200) }
            if (-not $ok -and -not $why) { $why = "檢查沒過（結束碼 $($pr.ExitCode)）" } } } catch { $why = "檢查跑不起來：$($_.Exception.Message)" }
    if ($ok) { Pend-CheckRes $id 'ok' '' } else { Pend-CheckRes $id 'fail' $why }
    , @($ok, $why)
}
function Pend-AutoCheck { # the items with a --check (not --sign) last checked PendCheckSec ago: run; passed: answered 做好了 from check (as unix/kit's pend_autocheck)
    $now = [DateTimeOffset]::UtcNow.ToUnixTimeSeconds()
    foreach ($id in @(Pend-Ids)) {
        $r = Pend-Read $id; if (-not $r -or -not $r[17] -or $r[8]) { continue }
        $l = ([string]$r[19]).Split("`t"); $la = if ($l.Count -gt 1 -and $l[1] -cmatch '^[0-9]+000\z') { [long]$l[1].Substring(0, $l[1].Length - 3) } else { 0 }
        if ($now - $la -lt $script:PendCheckSec) { continue }
        if (-not (Pend-Check $id)[0]) { continue }
        $sv = @($script:JsonOut, $script:Quiet, $script:WarnOff, $script:DieThrow); $script:JsonOut = $false; $script:Quiet = $true; $script:WarnOff = $true; $script:DieThrow = $true
        $ef = $env:KIT_ANSWER_FROM; $env:KIT_ANSWER_FROM = 'check'; $eh = $env:KIT_TASKS_HERE; $env:KIT_TASKS_HERE = $null; $ok = $false
        try { Cmd-Pending @('answer', $id, '--', '做好了'); $ok = $true } catch { } finally { $script:JsonOut = $sv[0]; $script:Quiet = $sv[1]; $script:WarnOff = $sv[2]; $script:DieThrow = $sv[3]; $env:KIT_ANSWER_FROM = $ef; $env:KIT_TASKS_HERE = $eh }
        if ($ok) { Say "$id 檢查過了（$(if ($r[18]) { $r[18] } else { '做好了' })）：當成你答「做好了」" }
    }
}
function Pend-Json { # one {"kind": "owner", ...} per item that still waits
    $m = Host-Short; $asks = @(Task-Asks)
    foreach ($id in @(Pend-Ids)) {
        $r = Pend-Read $id; if (-not $r) { continue }
        '{"kind": "owner", "id": ' + (Json-S $id) + ', "what": ' + (Json-S $r[3]) + ', "since": ' + $(if ($r[2]) { $r[2] } else { '0' }) + '000, "machine": ' + (Json-S $m) + ', "dir": ' + (Json-OrNull $r[1]) + ', "pid": ' + $(if ($r[0]) { $r[0] } else { 'null' }) + ', "up": [' + ((@($r[4] -split ' ' | Where-Object { $_ }) | ForEach-Object { [string][long]$_ }) -join ', ') + '], "tab": ' + (Json-OrNull $r[5]) + ', "agent": ' + (Json-OrNull $r[6]) + ', "choices": [' + ((@($r[7] -split "`n" | Where-Object { $_ }) | ForEach-Object { Json-S $_ }) -join ', ') + '], "task": ' + (Json-Uint (Pend-Task $id $r[2] $asks)) + ', "sign": ' + $(if ($r[8]) { 'true' } else { 'false' }) + ', "fyi": ' + $(if ($r[9]) { 'true' } else { 'false' }) + ', "say": ' + (Json-OrNull $r[10]) + ', "in": ' + (Json-OrNull $r[11]) + ', "blocking": ' + $(if ($r[12]) { 'true' } else { 'false' }) + ', "default": ' + (Json-OrNull $r[13]) + ', "auto_at": ' + $(if ($r[13] -and $r[14] -cmatch '^[0-9]+\z') { "$([long]$r[14])000" } else { 'null' }) + ', "pages": [' + (Page-Json $r[15]) + '], "steps": [' + (Pend-StepsJson $r[16]) + '], "check": ' + $(if ($r[17]) { Json-S $(if ($r[18]) { $r[18] } else { 'kit 會自己檢查做好了沒' }) } else { 'null' }) + ', "check_result": ' + (Pend-ChkJson $r[19]) + '}'
    }
}
function Pend-From([string]$f) { # where an answer came from (desktop, phone, terminal; '': terminal), else usage (as unix/kit's pend_from)
    if (-not $f) { $f = 'terminal' }
    if ($f -cnotin 'desktop', 'phone', 'terminal', 'auto', 'check') { Die-C usage "--from 只能是 desktop、phone、terminal、auto、check：$f" }   # (auto: its --default, no one answered in time; check: its --check passed)
    if ($env:KIT_TASKS_HERE -and -not (Office-Get 'tasks')) { $f = 'terminal' }   # sent from another machine: its --from is whoever ran it there (as unix/kit's pend_from; #152 action 25)
    $f
}
function Pend-Answered { # the newest 20 answers of the last day in decisions.log, newest first, as JSON items (a, b, ...) (as unix/kit's pend_answered)
    $log = Join-Path $KitConf 'decisions.log'
    if (-not (Test-Path -LiteralPath $log -PathType Leaf)) { return '' }
    $now = [DateTimeOffset]::UtcNow.ToUnixTimeSeconds(); $ls = @([IO.File]::ReadAllText($log, $Utf8).TrimEnd("`n").Split("`n")); if ($ls.Count -gt 200) { $ls = $ls[($ls.Count - 200)..($ls.Count - 1)] }
    $q = { param($x) '"' + ($x.Replace('\', '\\').Replace('"', '\"') -replace '[\x01-\x1f]', '') + '"' }; $qn = { param($x) if ($x) { & $q $x } else { 'null' } }
    $l = @(foreach ($x in $ls) { $c = @($x.Split("`t")); while ($c.Count -lt 11) { $c += '' }
        if ($c[0] -cmatch '^[0-9]+\z' -and $now - [long]$c[0] -lt 86400) { '{"id": ' + (& $q $c[1]) + ', "question": ' + (& $q $c[2]) + ', "answer": ' + (& $q $c[3]) + ', "at": ' + $c[0] + '000, "host": ' + (& $q $c[4]) + ', "tab": ' + (& $qn $c[5]) + ', "agent": ' + (& $qn $c[6]) + ', "signed": ' + $(if ($c[8]) { 'true' } else { 'false' }) + ', "from": ' + (& $qn $c[9]) + ', "by": ' + (& $qn $c[10]) + '}' } })
    [array]::Reverse($l); (@($l | Select-Object -First 20)) -join ', '
}
function Pend-Prune { foreach ($id in @(Pend-Ids)) { if (-not (Pend-Read $id)) { Remove-Item -LiteralPath (Join-Path $PendDir $id) -Force -ErrorAction SilentlyContinue } } }
function Pend-Expire { # the items with a --default whose time came: answered with it, from auto (as unix/kit's pend_expire)
    $now = [DateTimeOffset]::UtcNow.ToUnixTimeSeconds()
    foreach ($id in @(Pend-Ids)) {
        $r = Pend-Read $id; if (-not $r -or -not $r[13] -or $r[14] -cnotmatch '^[0-9]+\z' -or [long]$r[14] -gt $now) { continue }
        $sv = @($script:JsonOut, $script:Quiet, $script:WarnOff, $script:DieThrow); $script:JsonOut = $false; $script:Quiet = $true; $script:WarnOff = $true; $script:DieThrow = $true
        $ef = $env:KIT_ANSWER_FROM; $env:KIT_ANSWER_FROM = 'auto'; $eh = $env:KIT_TASKS_HERE; $env:KIT_TASKS_HERE = $null; $ok = $false   # (kit's own: auto even in a kit run from another machine)
        try { Cmd-Pending @('answer', $id, '--', $r[13]); $ok = $true } catch { } finally { $script:JsonOut = $sv[0]; $script:Quiet = $sv[1]; $script:WarnOff = $sv[2]; $script:DieThrow = $sv[3]; $env:KIT_ANSWER_FROM = $ef; $env:KIT_TASKS_HERE = $eh }
        if ($ok) { Say "$id 沒人按，時間到照預設答「$($r[13])」" }
    }
}
$script:SignPubHere = Join-Path $UserHome '.config/herdr-app/sign/pub.txt'   # herdr-sign's public key on the Mac that signs (not pinned)
$script:SignPubPinned = '/etc/herdr/decision-sign.pub'                       # the one root installed on the server: kit decisions verify trusts it
function Dec-Msg([string]$id, [string]$task, [string]$q, [string]$a, [string]$at, [string]$h) { # the message herdr-sign signs (as unix/kit's dec_msg)
    "herdr-decision-v1`n$id`n$task`n$q`n$a`n$at`n$h"
}
function Pend-SigCheck([string]$msg, [string]$sig, [string]$at) { # an answer's signature checked before it is kept, else refused (as unix/kit's pend_sig_check, #177)
    $f = $SignPubPinned; $own = $false                                # only root's pinned file, not writable here (the App's pub.txt is not: an agent can write it, t1h)
    if (-not $OnWindows -and (Test-Path -LiteralPath $f -PathType Leaf)) { try { $own = (Get-Item -LiteralPath $f).User -eq 'root' -or ((& stat -f %u $f 2>$null) -ceq '0') -or ((& stat -c %u $f 2>$null) -ceq '0') } catch { }
        if ($own) { try { $fs = [IO.File]::Open($f, 'Open', 'Write'); $fs.Close(); $own = $false } catch { } }   # (writable here: not root's alone)
        $dd = Split-Path -Parent $f; if ($own -and -not (((& stat -f %u $dd 2>$null) -ceq '0') -or ((& stat -c %u $dd 2>$null) -ceq '0'))) { $own = $false }   # its folder root's too (t1h)
        if ($own) { try { $tf = Join-Path $dd ".kit-w-$PID"; [IO.File]::WriteAllText($tf, ''); Remove-Item -LiteralPath $tf -Force; $own = $false } catch { } } }
    if (-not $own) { Die-C no-pub "這台沒有 root 釘住的公鑰（${SignPubPinned}），簽過的回答不收：站長在這台用 sudo 把手機的公鑰釘上去" }
    if ([Math]::Abs([DateTimeOffset]::UtcNow.ToUnixTimeSeconds() - [long]$at) -gt 600) { Die-C stale-sig '簽章的時間跟現在差超過 10 分鐘，不收（同一個簽章不能再用）：請重新按指紋簽' }
    foreach ($k in [IO.File]::ReadAllText($f, $Utf8).Split("`n")) {
        $k = $k -replace '[ \r]', ''; if (-not $k) { continue }
        $r = Dec-Check $msg $sig $k
        if ($r -eq 0) { return }; if ($r -eq 2) { Die-C no-verifier '這台不能驗簽章（.NET 沒有 ECDsa），簽過的回答不收' }
    }
    Die-C bad-sig '簽章不對（簽的訊息要跟 kit 組的一字不差：herdr-decision-v1、id、卡、問題、回答、時間、主機）'
}
function Dec-Check([string]$msg, [string]$sig, [string]$pub) { # 0 the signature is good, 1 it is not, 2 nothing here to check it with
    # .NET's ECDsa, not herdr-sign or openssl as unix/kit: PowerShell 5.1 adds a newline to what it pipes to a program
    try { $p = [Convert]::FromBase64String($pub); $d = [Convert]::FromBase64String($sig) } catch { return 1 }
    if ($p.Length -ne 65 -or $p[0] -ne 4) { return 1 }
    $rs = New-Object byte[] 64; $i = 2                                # DER SEQUENCE { INTEGER r, INTEGER s } -> r and s, 32 bytes each
    if ($d.Length -lt 8 -or $d[0] -ne 0x30 -or $d[1] -ne $d.Length - 2) { return 1 }
    foreach ($k in 0, 1) {
        if ($i + 2 -gt $d.Length -or $d[$i] -ne 2) { return 1 }
        $n = [int]$d[$i + 1]; $s = $i + 2; $i = $s + $n
        if ($n -lt 1 -or $i -gt $d.Length) { return 1 }
        while ($n -gt 32 -and $d[$s] -eq 0) { $s++; $n-- }
        if ($n -gt 32) { return 1 }
        [Array]::Copy($d, $s, $rs, $k * 32 + 32 - $n, $n)
    }
    if ($i -ne $d.Length) { return 1 }
    try {
        $pt = New-Object System.Security.Cryptography.ECPoint; $pt.X = [byte[]]$p[1..32]; $pt.Y = [byte[]]$p[33..64]
        $par = New-Object System.Security.Cryptography.ECParameters; $par.Curve = [System.Security.Cryptography.ECCurve+NamedCurves]::nistP256; $par.Q = $pt
        $ec = [System.Security.Cryptography.ECDsa]::Create($par)
    } catch { return 2 }
    if ($ec.VerifyData($Utf8.GetBytes($msg), $rs, [System.Security.Cryptography.HashAlgorithmName]::SHA256)) { 0 } else { 1 }
}
function Pend-Far($rest) { # $true: kit pending REST forwarded to office.conf's tasks= machine (Task-Far), with the cards; $false: run it here
    # (as unix/kit's pend_far; its comment says more)
    if ($env:KIT_TASKS_HERE -or -not (Office-Get 'tasks')) { return $false }
    $rest = @($rest | Where-Object { $null -ne $_ } | ForEach-Object { [string]$_ }); $sub = if ($rest.Count -gt 0) { $rest[0] } else { '' }
    $rest = @(if ($rest.Count -gt 1) { $rest[1..($rest.Count - 1)] })
    $json = $sub -ceq '--json'; foreach ($a in $rest) { if ($a -ceq '--') { break }; if ($a -ceq '--json') { $json = $true } }
    $fw = New-List
    if ($sub -ceq 'add') {
        $me = Office-Get 'machine'
        for ($i = 0; $i -lt $rest.Count; $i++) {
            $a = $rest[$i]
            if ($a -cin '--pid', '--in', '--id', '--task', '--choice', '--say', '--default', '--after', '--page', '--step', '--copy', '--note', '--open', '--check', '--check-what') {
                if ($i + 1 -ge $rest.Count) { return $false }; $v = $rest[++$i]
                if ($a -ceq '--pid') { continue }                            # (a program here: kept until done there)
                if ($a -cin '--page', '--open' -and $v -cnotmatch '^https?://') { if (-not [IO.Path]::IsPathRooted($v)) { $v = Join-Path (Get-Location).ProviderPath $v }; $v = "${me}:$v" }   # (a page here: this machine's, there)
                if ($a -ceq '--in' -and $v -cmatch '^t[0-9]' -and -not $v.Contains('/')) { $v = "$me/$v" }   # a tab here: <machine>/<tab> there
                $fw.Add($a); $fw.Add($v); continue
            }
            if ($a -ceq '--') { for (; $i -lt $rest.Count; $i++) { $fw.Add($rest[$i]) }; break }
            $fw.Add($a)
        }
    } elseif ($sub -cin 'done', 'answer', 'sign-message', 'undo') {
        $id = ''
        for ($i = 0; $i -lt $rest.Count; $i++) { $a = $rest[$i]; if ($a -ceq '--json') { continue }; if ($a -cin '--sig', '--at', '--host', '--from') { $i++; continue }; if ($a -cne '--') { $id = $a }; break }
        if ($id -cnotmatch '^[A-Za-z0-9_-][A-Za-z0-9._-]*\z') { return $false }   # (usage: said here)
        if (Test-Path -LiteralPath $(if ($sub -ceq 'undo') { Join-Path (Join-Path $PendDir '.answered') $id } else { Join-Path $PendDir $id })) { return $false }   # kept here: here
        if ($sub -cin 'answer', 'undo' -and $env:KIT_ANSWER_FROM) { $fw.Add('--from'); $fw.Add([string]$env:KIT_ANSWER_FROM) }   # (its env is not passed on: a --from after it wins, as here)
        foreach ($a in $rest) { $fw.Add($a) }
    } elseif ($sub -ceq '' -or $sub -ceq '--json') { foreach ($a in $rest) { $fw.Add($a) } }
    else { return $false }
    if ($json) { $script:JsonOut = $true }
    $r = Task-Far (@('pending') + @(if ($sub) { $sub }) + $fw.ToArray())
    if ($sub -ceq 'sign-message' -and -not $json) { [Console]::Out.Write($r[0]) } elseif ($r[0]) { [Console]::Out.WriteLine($r[0]) }   # (the exact message: no newline at the end)
    if (-not $sub) { Pend-Prune; if (@(Pend-Ids).Count) { Say "【這台（$(Host-Short)）的】"; Cmd-Pending @() } }   # kit's own asks here
    $true
}
function Cmd-Pending($rest) { # kit pending | kit pending add "<what>" [--id ID] [--pid PID | --keep] [--choice C]... [--task N] [--sign | --fyi] [--say S [--in TAB]] [--blocking] | kit
    # pending done ID | kit pending answer ID <answer> [--sig SIG [--at EPOCH] [--host HOST]] [--json] | kit pending undo ID [--json] |
    # kit pending sign-message ID <answer> [--at EPOCH] [--host HOST] [--json]
    $use = '用法：kit pending | kit pending add "在等你什麼" [--id 名字] [--pid 程式編號 | --keep] [--choice 選項]... [--task 編號] [--sign | --fyi] [--say "你要打的那一句" [--in 格子]] [--blocking] [--default 選項 [--after 24h]] | kit pending done <名字> | kit pending answer <名字> <你的回答> [--from desktop|phone|terminal] [--sig 簽章 [--at 時間] [--host 主機]] [--json] | kit pending undo <名字> [--from desktop|phone|terminal] [--json] | kit pending --json | kit pending sign-message <名字> <你的回答> [--at 時間] [--host 主機] [--json]'
    $rest = @($rest | Where-Object { $null -ne $_ }); $sub = if ($rest.Count -gt 0) { [string]$rest[0] } else { '' }
    $rest = @(if ($rest.Count -gt 1) { $rest[1..($rest.Count - 1)] })
    $from = [string]$env:KIT_ANSWER_FROM
    if ($sub -ceq '--json') {                                         # the items that wait (as status --json has them), the answers of the last day
        $script:JsonOut = $true; if ($rest.Count) { Die-C usage $use }
        Pend-Prune; Out-Json ('{"pending": [' + (@(Pend-Json) -join ', ') + '], "answered": [' + (Pend-Answered) + ']}'); return
    }
    if ($sub -ceq '') {
        Pend-Prune; $any = $false
        $rs = New-Dict 'object'; $ks = [string[]]@(foreach ($id in @(Pend-Ids)) { $r = Pend-Read $id; if ($r) { $rs[$id] = $r   # 卡住上線 first, then 不急; newest first in each, then by name (as unix/kit's sort)
            $(if ($r[12]) { '0' } else { '1' }) + (99999999999 - $(if ($r[2] -cmatch '^[0-9]{1,11}\z') { [long]$r[2] } else { 0 })).ToString('00000000000') + "`t$id" } })
        [Array]::Sort($ks, [StringComparer]::Ordinal); $g = $null
        foreach ($k in $ks) {
            $id = $k.Substring($k.IndexOf("`t") + 1); $r = $rs[$id]; $any = $true
            if ($g -ne [bool]$r[12]) { $g = [bool]$r[12]; Say $(if ($g) { '【卡住上線】' } else { '【不急】' }) }
            Say "${id}：$($r[3])（$(Note-Ago $r[2])$(if ($r[6]) { "，$($r[6])" })$(if ($r[1]) { "，$($r[1])" })）"
            if ($r[10]) { Say "  $(if ($r[11]) { "到 $($r[11]) " })打：$($r[10])" }
            if ($r[7]) { Say "  選項：$(($r[7] -split "`n") -join '｜')" }
            if ($r[8]) { Say '  要按指紋簽（手機或 Mac）' }
            if ($r[9]) { Say '  看就好' }
            if ($r[13] -and $r[14] -cmatch '^[0-9]+\z') { Say "  $([DateTimeOffset]::FromUnixTimeSeconds([long]$r[14]).ToLocalTime().ToString('MM/dd HH:mm')) 沒人按就照「$($r[13])」" }
        }
        if (-not $any) { Say '（沒有在等你的事）' }
        return
    }
    if ($sub -ceq 'done') {
        if ($rest.Count -ne 1) { Die-C usage $use }
        $id = [string]$rest[0]; if ($id -cnotmatch '^[A-Za-z0-9_-][A-Za-z0-9._-]*\z') { Die-C usage $use }
        $f = Join-Path $PendDir $id
        if (Test-Path -LiteralPath $f -PathType Leaf) { try { Remove-Item -LiteralPath $f -Force -ErrorAction Stop } catch { Die-C no-write "寫不進 $PendDir" }; Say "拿掉了：$id"
            $sv = @($script:JsonOut, $script:Quiet, $script:WarnOff, $script:DieThrow); $script:JsonOut = $false; $script:Quiet = $true; $script:WarnOff = $true; $script:DieThrow = $true
            try { $null = Cmd-Event @('ask', $id, 'done', '--note', '題目收掉了（kit pending done）') } catch { } finally { $script:JsonOut = $sv[0]; $script:Quiet = $sv[1]; $script:WarnOff = $sv[2]; $script:DieThrow = $sv[3] } }   # (#198: an action waiting on it woken)
        else { Say "（沒有 $id 這一項）" }
        return
    }
    if ($sub -ceq 'undo') {                                           # take an answer back within PendUndo seconds (as unix/kit)
        $json = $false; $id = ''
        foreach ($a in $rest) { if ([string]$a -ceq '--json') { $json = $true } }
        if ($json) { $script:JsonOut = $true }
        for ($i = 0; $i -lt $rest.Count; $i++) { $a = [string]$rest[$i]
            if ($a -ceq '--json') { continue }
            if ($a -ceq '--from') { if ($i + 1 -ge $rest.Count) { Die-C usage $use }; $from = [string]$rest[++$i]; continue }
            if ($id) { Die-C usage $use }; $id = $a }
        if ($id -cnotmatch '^[A-Za-z0-9_-][A-Za-z0-9._-]*\z') { Die-C usage $use }
        $from = Pend-From $from
        $f = Join-Path (Join-Path $PendDir '.answered') $id
        if (-not (Test-Path -LiteralPath $f -PathType Leaf)) { Die-C not_found "沒有剛回答的 ${id}（只有回答後 $PendUndo 秒內能收回）" }
        $l = @([IO.File]::ReadAllText($f, $Utf8) -split "`n"); while ($l.Count -lt 2) { $l += '' }
        $at = if ($l[0] -match '^[0-9]+\z') { [long]$l[0] } else { [long]0 }; $text = $l[1]
        if ([DateTimeOffset]::UtcNow.ToUnixTimeSeconds() - $at -gt $PendUndo) { Die-C too-late "${id} 回答超過 $PendUndo 秒了，不能收回：要改就請 agent 再問一次" }
        $pf = Join-Path $PendDir $id
        if (Test-Path -LiteralPath $pf) { Die-C exists "${id} 又在等你了，不用收回" }
        try { Write-Text "$pf.tmp" (@($l[2..($l.Count - 1)]) -join "`n"); Move-Over "$pf.tmp" $pf; Remove-Item -LiteralPath $f -Force -ErrorAction Stop } catch { Die-C no-write "寫不進 $PendDir" }
        $r = Pend-Read $id $pf; if (-not $r) {                           # (its agent gone: back anyway; kit pending prunes it)
            $q = @([IO.File]::ReadAllText($pf, $Utf8) -split "`n"); while ($q.Count -lt 8) { $q += '' }; $r = @('', $q[2], $q[3], $q[4], '', $q[6], $q[7]) }
        $hn = Host-Short; $tn = Pend-Task $id $r[2] $null; $ht = Here-Tab
        try { [IO.File]::AppendAllText((Join-Path $KitConf 'decisions.log'), "$([DateTimeOffset]::UtcNow.ToUnixTimeSeconds())`t$id`t$($r[3])`t收回：$text`t$hn`t$($r[5])`t$($r[6])`t`t`t$from`t$($ht[0])`n", $Utf8) } catch { Die-C no-write "寫不進 $(Join-Path $KitConf 'decisions.log')" }
        if ($tn) { $tf = Join-Path $TaskDir "$tn.tsv"; if ((Test-Path -LiteralPath $tf -PathType Leaf) -and (Get-Item -LiteralPath $tf).Length -gt 0) { Task-Add $tf 'answer' "收回：$text" $id $ht[1] $ht[0] } }
        $sent = $false
        if ($r[5] -and (Has-Command 'hc')) {                            # never silent: the agent told the answer does not count
            $o = Hc-Out @('send', $r[5], "[收回回答] $($r[3])：剛才回的「$text」不算，題目回到等站長") -Err
            if ($script:HcRc -eq 0) { $sent = $true } else { Warn "沒送到 $($r[5])（收回已經記下了）：$o" }
        }
        Say "收回了 $id 的回答「$text」，題目回到等你$(if ($sent) { "（已告訴 $($r[5])）" })"
        if ($json) { Out-Json ('{"id": ' + (Json-S $id) + ', "undone": ' + (Json-S $text) + ', "sent": ' + $(if ($sent) { 'true' } else { 'false' }) + ', "from": ' + (Json-S $from) + ', "host": ' + (Json-S $hn) + ', "tab": ' + (Json-OrNull $ht[0]) + '}') }
        return
    }
    if ($sub -ceq 'answer' -or $sub -ceq 'sign-message') {            # sign-message: what herdr-sign is to sign for that answer
        $json = $false; foreach ($a in $rest) { if ([string]$a -ceq '--') { break }; if ([string]$a -ceq '--json') { $json = $true } }   # after --: all the answer (it may start with -)
        if ($json) { $script:JsonOut = $true }
        $id = ''; $words = New-List; $sig = ''; $at = ''; $hn = ''
        for ($i = 0; $i -lt $rest.Count; $i++) {
            $a = [string]$rest[$i]
            if ($a -ceq '--json') { continue }
            if ($a -ceq '--sig' -or $a -ceq '--at' -or $a -ceq '--host' -or $a -ceq '--from') {
                if ($i + 1 -ge $rest.Count) { Die-C usage $use }
                $v = [string]$rest[++$i]; if ($a -ceq '--sig') { $sig = $v } elseif ($a -ceq '--at') { $at = $v } elseif ($a -ceq '--from') { $from = $v } else { $hn = $v }; continue
            }
            if ($a -ceq '--') { for ($j = $i + 1; $j -lt $rest.Count; $j++) { $words.Add([string]$rest[$j]) }; break }
            if (-not $id) { $id = $a } else { $words.Add($a) }
        }
        if ($id -cnotmatch '^[A-Za-z0-9_-][A-Za-z0-9._-]*\z') { Die-C usage $use }
        $from = Pend-From $from
        if ($sig -cnotmatch '^[A-Za-z0-9+/=]{0,200}\z' -or $at -cnotmatch '^[0-9]*\z' -or $hn -cnotmatch '^([A-Za-z0-9_-][A-Za-z0-9._-]{0,63})?\z') { Die-C usage $use }
        if (-not $sig -and $sub -ceq 'answer' -and ($at -or $hn)) { Die-C usage $use }
        $text = (($words.ToArray() -join ' ') -replace "[`t`r`n]", ' ').Trim(' ')
        if (-not $text) { Die-C usage $use }
        if ($Utf8.GetByteCount($text) -gt $PendMax) { Die-C too-long "回答太長（最多 $PendMax bytes）" }
        $r = Pend-Read $id; if (-not $r) { Die-C not_found "沒有 ${id} 這一項（打 kit pending 看有哪些）" }
        if ($r[8] -and -not $sig -and $sub -ceq 'answer') { Die-C need-sig '這題要按指紋簽（手機或 Mac 的 Herdr），不能直接回答' }
        $tn = Pend-Task $id $r[2] $null                                  # asked in a task: the answer goes there too
        if (-not $at) { $at = [string][DateTimeOffset]::UtcNow.ToUnixTimeSeconds() }; if (-not $hn) { $hn = Host-Short }
        $tk = if ($tn) { $tn } else { '-' }
        if ($sub -ceq 'sign-message') {                                  # the answer with --sig --at --host takes the same
            $msg = Dec-Msg $id $tk $r[3] $text $at $hn
            if ($json) { Out-Json ('{"message": ' + (Json-S $msg) + ', "at": ' + $at + ', "host": ' + (Json-S $hn) + '}') } else { [Console]::Out.Write($msg) }
            return
        }
        if ($sig) { Pend-SigCheck (Dec-Msg $id $tk $r[3] $text $at $hn) $sig $at }   # (refused before anything is kept, #177)
        if ($r[17] -and $text -ceq '做好了' -and $from -cne 'check') { $cr = Pend-Check $id; if (-not $cr[0]) { Die-C check-failed "還沒好：$($cr[1])（題目留著，好了再按一次）" } }   # (#198: 做好了 checked first)
        $ht = Here-Tab                                                   # where it was answered from: kept with it
        if ($tn) { $tf = Join-Path $TaskDir "$tn.tsv"; if ((Test-Path -LiteralPath $tf -PathType Leaf) -and (Get-Item -LiteralPath $tf).Length -gt 0) { Task-Add $tf 'answer' $text $id $ht[1] $ht[0]; if ($from -ceq 'auto') { Task-Add $tf 'notice' "$id 沒人按，時間到照預設答「$text」" '' $ht[1] $ht[0] } } }
        $log = Join-Path $KitConf 'decisions.log'
        try { Ensure-Dir $KitConf; [IO.File]::AppendAllText($log, "$at`t$id`t$($r[3])`t$text`t$hn`t$($r[5])`t$($r[6])$(if ($sig) { "`t$tk`t$sig" } else { "`t`t" })`t$from`t$($ht[0])`n", $Utf8) }
        catch { Die-C no-write "寫不進 $log" }
        $sent = $false
        if ($r[5] -and (Has-Command 'hc')) {
            $o = Hc-Out @('send', $r[5], "$(if ($from -ceq 'auto') { '[沒人按，時間到照預設]' } elseif ($from -ceq 'check') { '[kit 檢查過了]' } else { '[你的回答]' }) $($r[3])：$text") -Err
            if ($script:HcRc -eq 0) { $sent = $true } else { Warn "沒送到 $($r[5])（回答已經記下了）：$o" }
        }
        $ud = ''                                                         # kept PendUndo seconds to take back (a signed one: not)
        if (-not $sig) {
            $ad = Join-Path $PendDir '.answered'
            try {
                Ensure-Dir $ad
                Get-ChildItem -LiteralPath $ad -File | Where-Object { $_.LastWriteTime -lt (Get-Date).AddMinutes(-5) } | Remove-Item -Force -ErrorAction SilentlyContinue
                Write-Text (Join-Path $ad $id) ("$at`n$text`n" + [IO.File]::ReadAllText((Join-Path $PendDir $id), $Utf8)); $ud = [string]([long]$at + $PendUndo)
            } catch { }
        }
        try { Remove-Item -LiteralPath (Join-Path $PendDir $id) -Force -ErrorAction Stop } catch { Die-C no-write "寫不進 $PendDir" }
        $sv = @($script:JsonOut, $script:Quiet, $script:WarnOff, $script:DieThrow); $script:JsonOut = $false; $script:Quiet = $true; $script:WarnOff = $true; $script:DieThrow = $true
        $ef = $env:KIT_EVENT_FROM; $env:KIT_EVENT_FROM = $from
        try { Cmd-Event @('ask', $id, 'answered', '--note', $text) } catch { } finally { $script:JsonOut = $sv[0]; $script:Quiet = $sv[1]; $script:WarnOff = $sv[2]; $script:DieThrow = $sv[3]; $env:KIT_EVENT_FROM = $ef }   # an action waiting on it (--wait ask:ID): woken
        if ($tn) { $tf = Join-Path $TaskDir "$tn.tsv"; if ((Test-Path -LiteralPath $tf -PathType Leaf) -and (Get-Item -LiteralPath $tf).Length -gt 0) { Pend-TellCard $tn $tf $id $text $from $r[3] $r[5] $ht[0] } }
        Say "記下了你的回答：${id}$(if ($sent) { "（已告訴 $($r[5])）" })"
        if ($json) { Out-Json ('{"id": ' + (Json-S $id) + ', "answer": ' + (Json-S $text) + ', "sent": ' + $(if ($sent) { 'true' } else { 'false' }) + ', "undo": ' + $(if ($ud) { "${ud}000" } else { 'null' }) + ', "from": ' + (Json-S $from) + ', "host": ' + (Json-S $hn) + ', "tab": ' + (Json-OrNull $ht[0]) + '}') }
        return
    }
    if ($sub -cne 'add') { Die-C usage $use }
    $id = ''; $cpid = ''; $tk = ''; $keep = $false; $sign = $false; $fyi = $false; $words = New-List; $ch = New-List; $sy = ''; $tin = ''; $blk = $false; $df = ''; $af = ''; $script:PG = New-List; $stp = New-List 'object'; $ck = ''; $ckw = ''
    for ($i = 0; $i -lt $rest.Count; $i++) {
        $a = [string]$rest[$i]
        if ($a -ceq '--page') { if ($i + 1 -ge $rest.Count) { Die-C usage $use }; Page-Arg ([string]$rest[++$i]); continue }
        if ($a -ceq '--default' -or $a -ceq '--after') {
            if ($i + 1 -ge $rest.Count) { Die-C usage $use }
            $v = [string]$rest[++$i]; if ($a -ceq '--after') { $af = $v } else { $df = ($v -replace "[`t`r`n]", ' ').Trim(' '); if (-not $df) { Die-C usage $use } }; continue
        }
        if ($a -ceq '--keep') { $keep = $true; continue }
        if ($a -ceq '--sign') { $sign = $true; continue }
        if ($a -ceq '--fyi') { $fyi = $true; continue }
        if ($a -ceq '--blocking') { $blk = $true; continue }
        if ($a -ceq '--say' -or $a -ceq '--in') {
            if ($i + 1 -ge $rest.Count) { Die-C usage $use }
            $v = [string]$rest[++$i]; if ($a -ceq '--in') { $tin = $v } else { $sy = ($v -replace "[`t`r`n]", ' ').Trim(' '); if (-not $sy) { Die-C usage $use } }; continue
        }
        if ($a -ceq '--') { for ($j = $i + 1; $j -lt $rest.Count; $j++) { $words.Add([string]$rest[$j]) }; break }
        if ($a -ceq '--id' -or $a -ceq '--pid' -or $a -ceq '--task') {
            if ($i + 1 -ge $rest.Count) { Die-C usage $use }
            $v = [string]$rest[++$i]; if ($a -ceq '--id') { $id = $v } elseif ($a -ceq '--task') { $tk = $v } else { $cpid = $v }; continue
        }
        if ($a -cin '--step', '--copy', '--note', '--open', '--check', '--check-what') {   # (#198: 要你做 as steps, a check kit runs)
            if ($i + 1 -ge $rest.Count) { Die-C usage $use }
            $v = [string]$rest[++$i]; $c = ($v -replace "[`t`r`n]", ' ').Trim(' '); if (-not $c) { Die-C usage $use }
            if ($Utf8.GetByteCount($c) -gt $PendMax) { Die-C too-long "$a 太長（最多 $PendMax bytes）" }
            if ($a -ceq '--step') { $stp.Add(@($c, '', '', '')); if ($stp.Count -gt 8) { Die-C usage '最多 8 步' } }
            elseif ($a -ceq '--check') { $ck = $c } elseif ($a -ceq '--check-what') { $ckw = $c }
            else { if ($stp.Count -eq 0) { Die-C usage "$a 要接在一個 --step 後面（那一步的）" }
                if ($a -ceq '--open') { $o0 = $script:PG; $script:PG = New-List; Page-Arg $v; $c = $script:PG[0]; $script:PG = $o0 }
                $stp[$stp.Count - 1][$(if ($a -ceq '--copy') { 1 } elseif ($a -ceq '--note') { 2 } else { 3 })] = $c }
            continue
        }
        if ($a -ceq '--choice') {
            if ($i + 1 -ge $rest.Count) { Die-C usage $use }
            $c = ([string]$rest[++$i] -replace "[`t`r`n]", ' ').Trim(' ')
            if (-not $c) { Die-C usage $use }
            if ($Utf8.GetByteCount($c) -gt $PendChoiceMax) { Die-C too-long "選項太長（最多 $PendChoiceMax bytes）：$c" }
            $ch.Add($c); if ($ch.Count -gt 6) { Die-C usage '最多 6 個選項' }
            continue
        }
        if ($a.StartsWith('-')) { Die-C usage $use }
        $words.Add($a)
    }
    $text = (($words.ToArray() -join ' ') -replace "[`t`r`n]", ' ').Trim(' ')
    if (-not $text) { Die-C usage $use }
    if ($Utf8.GetByteCount($text) -gt $PendMax) { Die-C too-long "太長（最多 $PendMax bytes）：一句話說在等什麼就好" }
    if ($cpid -and $cpid -cnotmatch '^[0-9]+\z') { Die-C usage $use }
    if ($keep -and $cpid) { Die-C usage $use }
    if ($sign -and $fyi) { Die-C usage $use }
    if ($Utf8.GetByteCount($sy) -gt $PendMax) { Die-C too-long "--say 太長（最多 $PendMax bytes）：只寫要打的那一句" }
    if ($tin -and -not $sy) { Die-C usage '--in 要跟 --say 一起給（到哪一格打那一句）' }
    if ($tin -and -not ((Task-Who $tin) -or ($tin -cmatch '^([A-Za-z0-9_][A-Za-z0-9._-]*)?\z' -and $tin.Length -le 64))) { Die-C usage "--in 只能是格子、機器/格子或 agent 名稱：$tin" }
    if ($af -and -not $df) { Die-C usage '--after 要跟 --default 一起給（時間到照哪個選項答）' }
    $pgs = Page-Union $script:PG.ToArray() (Page-Find $text)         # --page, and the pages its words name (說明頁 <name>)
    if ($ckw -and -not $ck) { Die-C usage '--check-what 要跟 --check 一起給（檢查在看什麼）' }
    if ($ch.Count -eq 0 -and -not $fyi -and ($stp.Count -or $ck -or $text.StartsWith('要你做', [StringComparison]::Ordinal) -or $text.StartsWith('請你', [StringComparison]::Ordinal))) { $ch.Add('做好了') }   # (#198: 要你做 has 做好了 to press)
    if ($id -cmatch '^(real|key|secret|dbw|del|money|sec)-' -and -not $sign) { Die-C usage "$($Matches[1])- 開頭的題目要站長本人答：加 --sign（指紋簽章）。這些前綴是真錢（real-）、金鑰密碼（key-、secret-）、正式資料庫寫入（dbw-）、刪找不回的資料（del-）、花錢（money-）、放寬資安（sec-）" }   # (home/t2, #95)
    $au = ''
    if ($df) {                                                       # no one answers by then: kit answers with it (Pend-Expire)
        if ($sign) { Die-C usage '--sign 的題目不能有預設：要站長本人簽' }
        if ($ch -cnotcontains $df) { Die-C usage "--default 要是其中一個 --choice：$df" }
        $aa = if ($af) { $af } else { '24h' }
        if ($aa -cnotmatch '^([1-9][0-9]{0,6})([hm])\z') { Die-C usage "--after 寫成 小時h 或 分鐘m（例如 24h、90m）：$af" }
        $sec = [long]$Matches[1] * $(if ($Matches[2] -ceq 'h') { 3600 } else { 60 })
        if ($sec -gt 2592000) { Die-C usage "--after 最多 30 天：$af" }
        $au = [string]([DateTimeOffset]::UtcNow.ToUnixTimeSeconds() + $sec)
    }
    if ($tk) { [void](Task-N $tk) }
    if ($id) { if ($id.Length -gt 64 -or $id -cnotmatch '^[A-Za-z0-9_-][A-Za-z0-9._-]*\z') { Die-C usage $use } }
    else { $id = "$([DateTimeOffset]::UtcNow.ToUnixTimeSeconds())-$PID" }
    if ($cpid) { if (-not (Proc-Alive $cpid)) { Die-C no-agent "沒有這個程序：$cpid" } }
    $own = -not $cpid
    if (-not $cpid -and -not $keep -and -not (Far-Tab ([string]$env:KIT_TAB))) { $ap = Agent-Pid; if ($ap) { $cpid = [string]$ap[0] } }   # none found (a service, Codex's sandbox), a tab on another machine (Pend-Far; no folder or processes here): kept until done
    $ht = if ($own) { Here-Tab } else { Here-Tab $cpid }
    try { Ensure-Dir $PendDir } catch { }
    if (-not (Test-Path -LiteralPath $PendDir -PathType Container)) { Die-C no-write "寫不進 $PendDir" }
    Pend-Prune
    $since = [string]([DateTimeOffset]::UtcNow.ToUnixTimeSeconds()); $old = Pend-Read $id; if ($old) { $since = $old[2] }   # the same item again: it has waited since then
    $dir = if ($cpid) { Proc-Cwd ([int]$cpid) } elseif (Far-Tab $ht[0]) { '' } else { (Get-Location).ProviderPath }
    $f = Join-Path $PendDir $id
    $up = if (Far-Tab $ht[0]) { '' } else { Proc-Up $(if ($cpid) { $cpid } else { [string](Proc-Parent $PID) }) }
    try { Write-Text "$f.tmp" ($(if ($cpid) { Proc-Start $cpid } else { '' }) + "`n$cpid`n$dir`n$since`n$text`n$up`n$($ht[0])`n$($ht[1])`n" + (@($ch.ToArray() | ForEach-Object { "$_`n" }) -join '') + $(if ($sign) { "`tsign`n" }) + $(if ($fyi) { "`tfyi`n" }) + $(if ($sy) { "`tsay`t$sy`n" }) + $(if ($tin) { "`tin`t$tin`n" }) + $(if ($blk) { "`tblocking`n" }) + $(if ($df) { "`tdefault`t$df`n`tauto`t$au`n" }) + (@($pgs | ForEach-Object { "`tpage`t$_`n" }) -join '') + (@($stp.ToArray() | ForEach-Object { "`tstep`t$($_ -join "`t")`n" }) -join '') + $(if ($ck) { "`tcheck`t$ck`n" }) + $(if ($ckw) { "`tcheckwhat`t$ckw`n" })); Move-Over "$f.tmp" $f }
    catch { Die-C no-write "寫不進 $PendDir" }
    $th = Task-Here $tk $ht[0]; if ($th) { Task-Add $th[1] 'ask' $text $id $ht[1] $ht[0] }   # the task (--task, else the tab's): an ask line
    Say "記下了：${id}（等到了跑 kit pending done ${id}）"
}
# ---------- kit decisions verify: the signed answers in decisions.log, checked against the pinned public key (as unix/kit) ----------
function Cmd-Decisions($rest) { # kit decisions verify [--pub B64|@FILE] [--json] : exit 1 when one is signed wrong or not signed
    $use = '用法：kit decisions verify [--pub <公鑰 base64|@檔案>] [--json]'
    $rest = @($rest | Where-Object { $null -ne $_ })
    if ($rest.Count -lt 1 -or [string]$rest[0] -cne 'verify') { Die-C usage $use }
    $json = $false; $pub = ''; $pinned = $false
    foreach ($a in $rest) { if ([string]$a -ceq '--json') { $json = $true; $script:JsonOut = $true } }
    for ($i = 1; $i -lt $rest.Count; $i++) {
        $a = [string]$rest[$i]
        if ($a -ceq '--json') { continue }
        if ($a -ceq '--pub' -and $i + 1 -lt $rest.Count) { $pub = [string]$rest[++$i]; continue }
        Die-C usage $use
    }
    if (-not $pub) {
        if (-not $OnWindows -and (Test-Path -LiteralPath $SignPubPinned -PathType Leaf)) { $pub = "@$SignPubPinned"; $pinned = $true }
        elseif (Test-Path -LiteralPath $SignPubHere -PathType Leaf) { $pub = "@$SignPubHere"; Warn "用的是這台的 ${SignPubHere}：沒有釘住（agent 改得到），只能當參考；要算數用伺服器上 root 釘住的 $SignPubPinned 驗" }
        else { Die-C no-pub "沒有公鑰：給 --pub，或在釘了公鑰的伺服器上驗（$SignPubPinned）" }
    }
    if ($pub.StartsWith('@')) { $f = $pub.Substring(1); try { $pub = ([IO.File]::ReadAllText($f, $Utf8)) -replace '[ \r]', '' } catch { Die-C not_found "讀不到 $f" } }   # (a file: one key a line, the Mac's and the phone's)
    $keys = @($pub.Split("`n") | Where-Object { $_ })
    if (-not $keys.Count -or @($keys | Where-Object { $_ -cnotmatch '^B[A-Za-z0-9+/=]{87}\z' }).Count) { Die-C usage '公鑰的格式不對（要 herdr-sign pub 印的 base64，一行一把）' }   # X9.63: 65 bytes from 04
    $n = 0; $ok = 0; $bad = New-List; $js = New-List
    $log = Join-Path $KitConf 'decisions.log'
    $lines = @(if (Test-Path -LiteralPath $log -PathType Leaf) { [IO.File]::ReadAllText($log, $Utf8) -split "`n" | Where-Object { $c = $_.Split("`t"); $c.Count -ge 8 -and $c[7] } })
    foreach ($l in $lines) {                                             # only the lines of signed answers have the 8th field (not empty)
        $c = @($l.Split("`t")); while ($c.Count -lt 9) { $c += '' }
        $n++; $why = ''
        if (-not $c[8]) { $why = 'missing' }
        else {
            $r = 1; foreach ($k in $keys) { $r = Dec-Check (Dec-Msg $c[1] $c[7] $c[2] $c[3] $c[0] $c[4]) $c[8] $k; if ($r -ne 1) { break } }
            if ($r -eq 2) { Die-C no-verifier '這台不能驗（這個 PowerShell 沒有 ECDsa）' }
            if ($r -eq 0) { $ok++ } else { $why = 'bad' }
        }
        if (-not $why) { continue }
        $bad.Add("$(if ($why -ceq 'bad') { '簽章不對' } else { '沒有簽章' })：$($c[1])（$(Note-Ago $c[0])，$($c[4])）$($c[2]) → $($c[3])")
        $js.Add('{"id": ' + (Json-S $c[1]) + ', "at": ' + (Json-Uint $c[0]) + '000, "host": ' + (Json-S $c[4]) + ', "question": ' + (Json-S $c[2]) + ', "answer": ' + (Json-S $c[3]) + ', "why": "' + $why + '"}')
    }
    if ($json) { Out-Json ('{"pinned": ' + $(if ($pinned) { 'true' } else { 'false' }) + ', "checked": ' + $n + ', "ok": ' + $ok + ', "bad": [' + ($js.ToArray() -join ', ') + ']}') }
    else {
        foreach ($b in $bad) { Say $b }
        if ($n -eq 0) { Say '（decisions.log 裡沒有要簽的決定）' }
        else { Say "簽過的決定 $n 筆：對 $ok 筆$(if ($ok -ne $n) { "，不對或沒簽 $($n - $ok) 筆" })" }
    }
    if ($ok -ne $n) { exit 1 }
}
# ---------- kit task: a task card the agents (and you) work on together (the same files and output as unix/kit) ----------
# $NoteDir/tasks/<N>.tsv, only appended to: time TAB kind TAB agent TAB tab TAB text TAB extra (see unix/kit's kit task;
# note, ask, answer: kit note, kit pending add, kit pending answer; act, actdone: kit task act; meet, meetend: kit task meet)
$script:TaskDir = Join-Path $NoteDir 'tasks'
$script:TaskStatusMax = 30
function Task-Ids { # the tasks' numbers, newest first
    if (-not (Test-Path -LiteralPath $TaskDir -PathType Container)) { return }
    @(Get-ChildItem -LiteralPath $TaskDir -File | Where-Object { $_.Name -cmatch '^[1-9][0-9]{0,17}\.tsv\z' } | ForEach-Object { [long]$_.Name.Substring(0, $_.Name.Length - 4) } | Sort-Object -Descending)
}
function Task-Q([string]$s) { '"' + ($s.Replace('\', '\\').Replace('"', '\"').Replace($US, '\n') -replace '[\x00-\x1f]', '') + '"' }
function Task-Qn([string]$s) { if ($s) { Task-Q $s } else { 'null' } }
function Task-Af([string]$e) { $p = $e.IndexOf('|'); if ($p -ge 0 -and $e.Substring(0, $p) -cmatch '^[0-9]+(,[0-9]+)*\z') { $e.Substring(0, $p) } else { '' } }   # act: after
function Task-Ax([string]$e) { $p = $e.IndexOf('|'); if ($p -ge 0) { $e.Substring($p + 1) } else { '' } }   # act: --agent
function Task-Eqt([string]$a, [string]$ta, [string]$b, [string]$tb) { if ($ta -and $tb) { $ta -ceq $tb } else { Task-Sm $a $b } }   # the same code: the same tree (CI may test a patch), no tree: the shas (as unix/kit's eqt)
function Task-Tk([string]$s, [int]$n) { $x = $s.Split(' '); if ($x.Count -lt $n -or $x[$n - 1] -ceq '-') { '' } else { $x[$n - 1] } }   # a set sent|reviewed|live line: "sha tree from from-tree" (as unix/kit's tk)
function Task-Kd([string]$s) { if ($s.StartsWith('file:', [StringComparison]::Ordinal)) { 'file' } else { 'git' } }
function Task-Bare([string]$s) { if ($s.StartsWith('file:', [StringComparison]::Ordinal)) { $s.Substring(5) } else { $s } }
function Task-Eqk([string]$a, [string]$ta, [string]$b, [string]$tb) { if (-not $a -or -not $b) { 'false' } elseif ((Task-Kd $a) -cne (Task-Kd $b)) { 'null' } elseif ((Task-Kd $a) -ceq 'file') { if ($a -ceq $b) { 'true' } else { 'false' } } elseif (Task-Eqt $a $ta $b $tb) { 'true' } else { 'false' } }   # (as unix/kit's eqk)
function Task-Sm([string]$a, [string]$b) { $a -and $b -and ($a.StartsWith($b, [StringComparison]::Ordinal) -or $b.StartsWith($a, [StringComparison]::Ordinal)) }   # two shas the same (one a prefix of the other)
function Task-Ev($e, [string]$an = '') { '{"at": ' + $e[0] + '000, "kind": ' + (Task-Q $e[1]) + ', "agent": ' + (Task-Qn $e[2]) + ', "tab": ' + (Task-Qn $e[3]) + ', "text": ' + (Task-Q $e[4]) + ', "extra": ' + (Task-Qn $e[5]) + $(if ($an) { ', "answered": ' + $an }) + '}' }   # AN: a question of yours, answered (true|false)
function Task-Open([string]$f) { # as unix/kit's task_open: the actions on card file F not done, @(k, owner, what it waits for, text) each (owner: its --agent or whom it was given to, else who wrote it)
    $o = @{}; $tx = @{}; $w = @{}; $k = 0
    foreach ($l in [IO.File]::ReadAllLines($f, $Utf8)) { $e = $l.Split("`t"); if ($e.Count -lt 5 -or $e[0] -cnotmatch '^[0-9]+\z') { continue }
        $x6 = if ($e.Count -gt 5) { $e[5] } else { '' }; $pp = $x6.Split('|'); $j = [string][long]('0' + ($pp[0] -replace '[^0-9]', ''))
        if ($e[1] -ceq 'act') { $k++; $x = $x6.Substring($x6.IndexOf('|') + 1); $o["$k"] = if ($x) { $x } elseif ($e[2]) { $e[2] } else { $e[3] }; $tx["$k"] = $e[4] } elseif ($e[1] -ceq 'give') { if ($pp.Count -gt 1) { $o[$j] = $pp[1] } }
        elseif ($e[1] -ceq 'wait') { $w[$j] = $e[4] } elseif ($e[1] -ceq 'met') { $w.Remove($j) } elseif ($e[1] -ceq 'actdone') { $o.Remove($j); $w.Remove($j) } }
    foreach ($kk in @($o.Keys | Sort-Object { [long]$_ })) { , @($kk, [string]$o[$kk], $(if ($w.ContainsKey($kk)) { [string]$w[$kk] } else { '' }), [string]$tx[$kk]) }
}
function Task-Nz([string]$s) { $s -creplace '[0-9A-Fa-f]{7,}', '' -creplace '[0-9 \t\n\v\f\r!-/:-@\[-`{-~]', '' -creplace '[，。、：；！？「」『』（）【】《》〈〉…—～·　]', '' }   # repeat: a text with no shas, digits, spaces, punctuation (as unix/kit's nz)
function Wait-Text([string]$x, $live, [long]$now) { # a wait for people, after 等 (as unix/kit's wtx; the Kit panel's waitText, #171)
    if ($x.StartsWith('after:', [StringComparison]::Ordinal)) { return ' #' + $x.Substring(6).Replace(',', '、#') + ' 做完' }
    $p = $x.IndexOf(':'); $k = $x.Substring(0, $p); $y = $x.Substring($p + 1)
    if ($k -ceq 'ask') { if ($live.ContainsKey($y)) { return '你回答' } else { return " $y 回" } }
    if ($k -ceq 'time') { return '到點（' + $(if ([long]$y -gt $now) { "還 $([Math]::Floor(([long]$y - $now + 59) / 60)) 分" } else { '到了' }) + '）' }
    if ($y -cmatch '^[0-9a-f]+\z' -and $y.Length -gt 7) { $y = $y.Substring(0, 7) }
    $l = switch -CaseSensitive ($k) { 'ci' { ' CI' } 'scratch' { '試跑' } 'pr' { ' PR' } 'review' { '審查' } 'deploy' { '上線' } 'on' { '事件' } default { " $k" } }
    "$l $y"
}
function Ask-Agents { # the agent names an ask: can wait for: each tab's agent here, the supervisor, each channel's lead, space between (as unix/kit's ask_agents)
    $a = New-List; $d = Join-Path $KitConf 'tabs'
    if (Test-Path -LiteralPath $d -PathType Container) { foreach ($t in @(Get-ChildItem -LiteralPath $d -Directory)) { $f = Join-Path $t.FullName 'tab.tsv'
        if (Test-Path -LiteralPath $f -PathType Leaf) { foreach ($l in [IO.File]::ReadAllLines($f, $Utf8)) { $c = $l.Split("`t"); if ($c[0] -ceq 'agent' -and $c.Count -ge 2) { $a.Add($c[1]); break } } } } }
    $ob = Office-Boss; if ($ob[1]) { $a.Add($ob[0]) }
    $cf = Join-Path $KitConf 'office.conf'
    if (Test-Path -LiteralPath $cf -PathType Leaf) { foreach ($l in [IO.File]::ReadAllLines($cf, $Utf8)) { if ($l -cmatch '^channel\.[a-z0-9-]+\.lead=(.*)$') { $a.Add($Matches[1].TrimEnd("`r")) } } }
    $u = [string[]]@($a.ToArray() | Select-Object -Unique); [Array]::Sort($u, [StringComparer]::Ordinal); $u -join ' '
}
function Task-Cards([string]$mode, $ids, [bool]$all = $false, [int]$max = 0, [string]$find = '', [string]$wake = '', [long]$idle = 7200, [string[]]$left = @('', '', ''), [string[]]$evq = @('', '', '')) { # as unix/kit's TASK_AWK (the same modes; left: @(tab, agent, the task its tab.tsv has); evq: @(event kind, its key, the kinds ever sent ,a,b,))
    $actidle = [long]$(if ([string]$env:TASK_ACTIDLE -cmatch '^[0-9]{1,9}\z') { $env:TASK_ACTIDLE } else { 1800 })   # an action given, not moved: nudged after (#93)
    $cnt = 0; $live = New-Dict 'long'; $now = [DateTimeOffset]::UtcNow.ToUnixTimeSeconds()                                  # the cards: the items that still wait (id: since)
    $aa = if ($mode -ceq 'left') { ' ' + (Ask-Agents) + ' ' } else { '' }                                                       # ask: the agents it can wait for (#188)
    if ($mode -cin 'json', 'show', 'status', 'patrol', 'left') { foreach ($x in @(Pend-Ids)) { $r = Pend-Read $x; if ($r) { $live[$x] = [long]$(if ($r[2] -match '^[0-9]+\z') { $r[2] } else { 0 }) } } }
    foreach ($id in @($ids)) {
        $f = Join-Path $TaskDir "$id.tsv"
        if (-not (Test-Path -LiteralPath $f -PathType Leaf)) { continue }
        $ev = @(foreach ($l in [IO.File]::ReadAllText($f, $Utf8).Split("`n")) { $c = @($l.Split("`t")); if ($c.Count -ge 5 -and $c[0] -cmatch '^[0-9]+\z') { while ($c.Count -lt 6) { $c += '' }; , $c } })
        $n = $ev.Count; if ($n -eq 0) { continue }
        $gc = ''; $lp = ''; $dp = @{}; $st = 'new'; $hit = -not $find; $ti = ''; $ch = ''; $go = ''; $ve = ''; $wy = ''; $bd = ''; $pv = $false; $ls = ''; $last = -1; $sd = -1; $since = ''; $pgs = New-List; $pgu = @{}
        $on = New-Dict 'int'; $ord = New-List; $ak = New-List; $ci = New-List 'int'; $dn = New-Dict 'bool'; $dt = New-Dict 'long'; $pt = New-Dict 'long'; $pc = New-Dict 'int'; $lt = [long]0; $a1 = [long]-1; $x1 = ''; $uq = New-Dict 'bool'; $la = -1
        $hs = ''; $hr = ''; $hts = ''; $htr = ''; $lvO = New-List; $lvS = [Collections.Generic.Dictionary[string, string]]::new(); $lvT = [Collections.Generic.Dictionary[string, string]]::new(); $lvF = [Collections.Generic.Dictionary[string, string]]::new(); $lvFT = [Collections.Generic.Dictionary[string, string]]::new(); $lvH = [Collections.Generic.Dictionary[string, string]]::new(); $hhs = ''; $hhr = ''; $mst = @{}; $mo = @{}; $mrc = @{}   # the 3 shas; meetings' step, options (by m: a list), the one recommended
        $mi = New-List 'int'; $me = New-Dict 'int'; $wk = @{}; $ws = @{}; $we = @{}; $wm = @{}; $wr = @{}; $wn = @{}; $wp = @{}; $wpr = @{}; $wpn = @{}; $gtm = @{}   # the actions' waits (by k); gtm: when an action was given again
        for ($i = 0; $i -lt $n; $i++) {
            $e = $ev[$i]; $k = [string]$e[1]
            if ($find -and ([string]$e[4]).Contains($find)) { $hit = $true }
            if (($k -ceq 'reply' -or $k -ceq 'notice') -and ([string]$e[4]).StartsWith('巡邏：', [StringComparison]::Ordinal)) { $pt[[string]$e[4]] = [long]$e[0]; $pc[[string]$e[4]] = 1 + (Dict-Get $pc ([string]$e[4]) 0)   # (a patrol is not a sign of life; pc: in a row)
                $p = ([string]$e[4]).IndexOf('次都沒動（', [StringComparison]::Ordinal)
                if ($p -ge 0 -and ([string]$e[4]).EndsWith('，請改派或決定', [StringComparison]::Ordinal)) { $kk = ([string]$e[4]).Substring($p + 5); $p = $kk.IndexOf('：', [StringComparison]::Ordinal); $pt["巡邏：$(if ($p -ge 0) { $kk.Substring(0, $p) })，現在卡在哪？"] = [long]$e[0] } }   # (given to the supervisor: that nudge within idle too)
            else { $lt = [long]$e[0]; $pc.Clear() }
            if (($k -ceq 'reply' -or $k -ceq 'fyi') -and -not ([string]$e[4]).StartsWith('巡邏：', [StringComparison]::Ordinal)) { if ($e[2] -or $e[3]) { $la = $i } elseif ($e[5]) { $uq["$i"] = $true } }   # you asked someone (kit task say: extra whom); a later word from an agent answers it
            if ($k -ceq 'new') { $since = $e[0]; $ti = $e[4]; $ch = $e[5] }
            elseif ($k -ceq 'set') { switch -CaseSensitive ([string]$e[5]) { 'state' { $st = $e[4] } 'title' { $ti = $e[4] } 'channel' { $ch = $e[4] } 'goal' { $go = $e[4] } 'verify' { $ve = $e[4] } 'why' { $wy = $e[4] } 'bounds' { $bd = $e[4] } 'private' { $pv = $e[4] -ceq '1' } 'goalcard' { $gc = $e[4] } 'sent' { $hs = Task-Tk $e[4] 1; $hts = Task-Tk $e[4] 2; $hhs = Task-Tk $e[4] 5 } 'reviewed' { $hr = Task-Tk $e[4] 1; $htr = Task-Tk $e[4] 2; $hhr = Task-Tk $e[4] 5 }
                default { if ($_ -ceq 'live' -or $_.StartsWith('live:', [StringComparison]::Ordinal)) { $lm = $(if ($_.Length -gt 5) { $_.Substring(5) } else { '' })   # each machine (live alone: an old line, machine null)
                    if (-not $lvS.ContainsKey($lm)) { $lvO.Add($lm) }; $lvS[$lm] = Task-Tk $e[4] 1; $lvT[$lm] = Task-Tk $e[4] 2; $lvF[$lm] = Task-Tk $e[4] 3; $lvFT[$lm] = Task-Tk $e[4] 4; $lvH[$lm] = Task-Tk $e[4] 5 } } } }   # the 3 shas: sent for review, reviewed OK, installed
            elseif ($k -ceq 'take' -or $k -ceq 'off' -or $k -ceq 'from') {   # from: kit office say --tab (in its tabs, the state left as it is)
                $key = if ($e[3]) { [string]$e[3] } else { '@' + $e[2] }
                if ($k -ceq 'off') { [void]$on.Remove($key) } else { if (-not $ord.Contains($key)) { $ord.Add($key) }; $on[$key] = $i; if ($st -ceq 'new' -and $k -ceq 'take') { $st = 'doing' } }
            }
            elseif ($k -ceq 'page') { $pp = [string]$e[4]; if (-not $pgu.ContainsKey($pp)) { $pgu[$pp] = 1; $pgt = ($pp -split '[\\/]')[-1] -replace '\.html?$', ''; $web = $pp -cmatch '^https?://'; if ($web) { $pgt = ($pp -replace '[?#].*$', '' -replace '/+$', '' -split '/')[-1] }   # a page (kit task say --page): each once (as unix/kit)
                $pgs.Add('{"path": ' + $(if ($web) { 'null, "url": ' + (Task-Q $pp) } else { (Task-Q $pp) + ', "url": null' }) + ', "title": ' + (Task-Q $pgt) + ', "machine": ' + (Task-Qn ([string]$e[5])) + ', "tab": ' + (Task-Qn ([string]$e[3])) + ', "at": ' + $e[0] + '000}') } }
            elseif ($k -ceq 'reply' -or $k -ceq 'fyi' -or $k -ceq 'notice') { $last = $i; if ($k -ceq 'reply' -and [string]$e[3] -cmatch '(^|/)t[0-9][0-9a-z]*\z' -and -not ([string]$e[4]).StartsWith('巡邏：', [StringComparison]::Ordinal)) { $sd = $i } }   # said: a tab's own word (not a program's line, not the patrol)
            elseif ($k -ceq 'done') { $st = 'done'; $ls = $e[4]; $lp = $(if ($e.Count -gt 6) { [string]$e[6] } else { '' }) }
            elseif ($k -ceq 'act') { $ci.Add($i) }
            elseif ($k -ceq 'give' -and ([string]$e[5]).IndexOf('|') -gt 0) {   # act N K --agent X: action K given to X (every Task-Ax after this sees X)
                $gp = ([string]$e[5]).IndexOf('|'); $gk = ([string]$e[5]).Substring(0, $gp)
                if ($gk -cmatch '^[0-9]{1,9}\z' -and [long]$gk -ge 1 -and [long]$gk -le $ci.Count) { $ga = $ev[$ci[[int]$gk - 1]]; $gx = [string]$ga[5]; $gt = $gx.IndexOf('|')
                    $ga[5] = $(if ($gt -ge 0) { $gx.Substring(0, $gt) } else { $gx }) + '|' + ([string]$e[5]).Substring($gp + 1); $gtm[[string][long]$gk] = [long]$e[0] } }
            elseif ($k -ceq 'actdone') { $kk = $(if ([string]$e[5] -cmatch '^[0-9]+\z') { [string][long]$e[5] } else { '0' }); $dn[$kk] = $true; $dt[$kk] = [long]$e[0]; $dp[$kk] = $(if ($e.Count -gt 6) { [string]$e[6] } else { '' }) }
            elseif ($k -ceq 'meet') { $mi.Add($i) }
            elseif (($k -ceq 'wait' -or $k -ceq 'met' -or $k -ceq 'prog') -and ($gp = ([string]$e[5]).IndexOf('|')) -ge 0) {
                $kk = ([string]$e[5]).Substring(0, $gp); $kk = $(if ($kk -cmatch '^[0-9]+\z') { [string][long]$kk } else { '0' }); $rv = ([string]$e[5]).Substring($gp + 1)
                if ($k -ceq 'wait') { $wk[$kk] = [string]$e[4]; $ws[$kk] = [string]$e[0]; $we[$kk] = $rv; $wm.Remove($kk); $wp.Remove($kk) }
                elseif (-not $wk.ContainsKey($kk) -or $wm.ContainsKey($kk)) { }
                elseif ($k -ceq 'met') { $wm[$kk] = [string]$e[0]; $wr[$kk] = $rv; $wn[$kk] = [string]$e[4] }
                else { $wp[$kk] = [string]$e[0]; $wpr[$kk] = $rv; $wpn[$kk] = [string]$e[4] }
            }
            elseif ($k -ceq 'meetend') { $kk = $(if ([string]$e[5] -cmatch '^[0-9]+\z') { [string][long]$e[5] } else { '0' }); if (-not $me.ContainsKey($kk)) { $me[$kk] = $i } }
            elseif ($k -cin 'meetstep', 'meetopt', 'meetrec') { $kk = $(if ([string]$e[5] -cmatch '^[0-9]+\z') { [string][long]$e[5] } else { '0' }); $v = $(if ([string]$e[4] -cmatch '^[0-9]+\z') { [string][long]$e[4] } else { '0' })
                if ($k -ceq 'meetstep') { $mst[$kk] = $v } elseif ($k -ceq 'meetrec') { $mrc[$kk] = $v } else { if (-not $mo.ContainsKey($kk)) { $mo[$kk] = New-List }; $mo[$kk].Add([string]$e[4]) } }
            elseif ($k -ceq 'ask' -and $live.ContainsKey([string]$e[5]) -and $live[[string]$e[5]] -le [long]$e[0] -and -not $ak.Contains([string]$e[5])) { $ak.Add([string]$e[5]); if ($ak.Count -eq 1) { $a1 = [long]$e[0]; $x1 = [string]$e[4] } }
        }
        $qa = -1; for ($i = $la + 1; $i -lt $n; $i++) { if ($uq.ContainsKey("$i")) { $qa = $i; break } }   # asking: your oldest question not answered yet
        $gv = @('', '', '', ''); if ($gc) { $x = $gc.Split([char]'|', 4); for ($t = 0; $t -lt $x.Count; $t++) { $gv[$t] = $x[$t] } }; $gd = $(if ($gv[1] -cmatch '^[0-9]{1,12}\z') { [long]$gv[1] } else { [long]0 })   # the goal card: owner, due (unix seconds), due for people, 完成條件
        $gm = { param($x) $x -and ($x -ceq $left[1] -or $x -ceq $left[0]) }   # an owner or --agent: this tab or its agent
        $tev = { param($i) Task-Ev $ev[$i] $(if ($uq.ContainsKey("$i")) { if ($i -lt $la) { 'true' } else { 'false' } }) }
        if (-not $since -or -not $hit -or (($mode -ceq 'json' -or $mode -ceq 'line' -or $mode -ceq 'status' -or $mode -ceq 'patrol' -or $mode -ceq 'left' -or $mode -ceq 'event' -or $mode -ceq 'page' -or $mode -ceq 'mine') -and -not $all -and $st -ceq 'done')) { continue }
        if ($max -and ++$cnt -gt $max) { continue }
        if ($mode -ceq 'chan') { "$ch`t$st"; continue }                 # kit channel list: "channel TAB state" of every task, done ones too
        $mg = @{}; $rp = @{}; $mw = @{}; $mr = @{}                        # meetings: who replied (a reply line of theirs before its end; not a patrol; mr: its last reply)
        for ($j = 1; $j -le $mi.Count; $j++) {
            $i = $mi[$j - 1]; $ee = if ($me.ContainsKey("$j")) { $me["$j"] } else { $n }; $g = ([string]$ev[$i][5]).Split(','); $mg[$j] = $g.Count; $rp[$j] = 0; $miss = New-List; $xi = 0
            $sp = [string]$ev[$i][4] -ceq '分工'                          # split work (kit task take): an action it wrote answers it too
            foreach ($x in $g) { $xi++; $ok = $false; for ($t = $i + 1; $t -lt $ee; $t++) { if (($ev[$t][1] -ceq 'reply' -or ($sp -and $ev[$t][1] -ceq 'act')) -and ($ev[$t][2] -ceq $x -or $ev[$t][3] -ceq $x) -and -not ([string]$ev[$t][4]).StartsWith('巡邏：', [StringComparison]::Ordinal)) { $ok = $true; $mr["$j,$xi"] = $t } }
                if ($ok) { $rp[$j]++ } else { $miss.Add($x) } }
            $mw[$j] = $miss.ToArray() -join ','
            if (($mode -ceq 'patrol' -or $mode -ceq 'left') -and $sp -and -not $me.ContainsKey("$j") -and -not $rp[$j] -and $now - [long]$ev[$i][0] -ge 600) { "$id" + $US + 'splitx' + $US + $j + $US + $ch }   # no one answered in ten minutes: closed (Split-Close)
        }
        $wkd = { param($j) $w = [string]$wk["$j"]; $x = $w.IndexOf(':'); if ($x -lt 0) { '' } else { $w.Substring(0, $x) } }   # an action's wait: its kind, its key, its state
        $wky = { param($j) $w = [string]$wk["$j"]; $w.Substring($w.IndexOf(':') + 1) }
        $wdue = { param($j) if (-not $we["$j"]) { return '' }; $d = [long]$we["$j"]   # when it is overdue: its eta; running (kit event progress): the eta window again from then, if later
            if ($wp.ContainsKey("$j") -and $wpr["$j"] -cin 'running', 'queued' -and [long]$wp["$j"] + $d - [long]$ws["$j"] -gt $d) { $d = [long]$wp["$j"] + $d - [long]$ws["$j"] }; [string]$d }
        $wst = { param($j) if (-not $wk.ContainsKey("$j")) { '' } elseif ($wm.ContainsKey("$j")) { 'met' } elseif ($we["$j"] -and $now -ge [long](& $wdue $j)) { 'over' } else { 'wait' } }
        $wj = { param($j) if (-not $wk.ContainsKey("$j")) { 'null' } else { '{"kind": ' + (Task-Q (& $wkd $j)) + ', "key": ' + (Task-Q (& $wky $j)) + ', "since": ' + $ws["$j"] + '000, "eta": ' + $(if ($we["$j"]) { $we["$j"] + '000' } else { 'null' }) + ', "met": ' + $(if ($wm.ContainsKey("$j")) { '{"at": ' + $wm["$j"] + '000, "result": ' + (Task-Q $wr["$j"]) + ', "note": ' + (Task-Qn $wn["$j"]) + '}' } else { 'null' }) + ', "progress": ' + $(if ($wp.ContainsKey("$j")) { '{"at": ' + $wp["$j"] + '000, "result": ' + (Task-Q $wpr["$j"]) + ', "note": ' + (Task-Qn $wpn["$j"]) + '}' } else { 'null' }) + '}' } }
        $wto = { param($e) $ag = Task-Ax $e[5]; $t = if ($ag) { '' } else { [string]$e[3] }; if (-not $ag) { $ag = [string]$e[2] }   # whom an action wakes: "agent US tab"
            if (-not $t -and $ag) { foreach ($key in $ord) { if ($on.ContainsKey($key) -and $ev[$on[$key]][2] -ceq $ag -and $ev[$on[$key]][3]) { $t = [string]$ev[$on[$key]][3]; break } } }
            $ag + $US + $t }
        # each action now (#93; as unix/kit's TASK_AWK): done; waiting (its --wait not met, or the actions it comes after); doing (its owner said something on the card, or set a
        # wait, since it was given; or its wait was met); idle. The card: where it is stuck now (its first action not done nor moving)
        $nw = @{}; $nsx = @{}; $sw = ''
        for ($j = 1; $j -le $ci.Count; $j++) { $i = $ci[$j - 1]; $e = $ev[$i]; $x = Task-Ax $e[5]; $ow = $(if ($x) { $x } elseif ($e[2]) { [string]$e[2] } else { [string]$e[3] }); $bt = $(if ($x) { '' } else { [string]$e[3] })
            $t0 = $(if ($gtm.ContainsKey("$j")) { [long]$gtm["$j"] } else { [long]$e[0] }); $l = -1
            for ($t = $i + 1; $t -lt $n; $t++) { $c = $ev[$t]; if ([string]$c[1] -cin 'reply', 'fyi', 'notice', 'wait' -and [long]$c[0] -ge $t0 -and -not ([string]$c[4]).StartsWith('巡邏：', [StringComparison]::Ordinal) -and (($c[2] -and [string]$c[2] -ceq $ow) -or ($c[3] -and ([string]$c[3] -ceq $ow -or [string]$c[3] -ceq $bt)))) { $l = $t } }
            $px = ''; foreach ($y in @((Task-Af $e[5]).Split(',') | Where-Object { $_ })) { if (-not $dn.ContainsKey([string][long]$y)) { $px += $(if ($px) { ',' }) + '#' + $y } }
            $wt = ''; $nx = ''
            if ($dn.ContainsKey("$j")) { $sn = 'done'; $si = [long]$dt["$j"] }
            elseif ($wk.ContainsKey("$j") -and -not $wm.ContainsKey("$j")) { $sn = 'waiting'; $si = [long]$ws["$j"]; $wt = [string]$wk["$j"]; $nx = $(if ((& $wkd $j) -ceq 'time') { [string][long](& $wky $j) } else { & $wdue $j }) }
            elseif ($px) { $sn = 'waiting'; $si = $t0; $wt = "after:$px" }
            elseif ($l -ge 0 -or $wm.ContainsKey("$j")) { $sn = 'doing'; $a = $(if ($l -ge 0) { [long]$ev[$l][0] } else { [long]0 }); $b = $(if ($wm.ContainsKey("$j")) { [long]$wm["$j"] } else { [long]0 }); $si = [Math]::Max($a, $b) }
            else { $sn = 'idle'; $si = $t0 }
            $nsx[$j] = @($sn, $si, $ow)
            $nw[$j] = '{"state": ' + (Task-Q $sn) + ', "who": ' + (Task-Qn $ow) + ', "since": ' + $si + '000, "wait": ' + (Task-Qn $wt) + ', "next": ' + $(if ($nx) { "$([long]$nx)000" } else { 'null' }) + ', "last": ' + $(if ($l -ge 0) { '{"at": ' + $ev[$l][0] + '000, "who": ' + (Task-Q $(if ($ev[$l][2]) { $ev[$l][2] } else { $ev[$l][3] })) + ', "text": ' + (Task-Q $ev[$l][4]) + '}' } else { 'null' }) + '}'
            if (-not $sw -and $st -cne 'done' -and ($sn -ceq 'idle' -or $sn -ceq 'waiting')) { $d = $now - $si
                $sw = '行動 #' + $j + $(if ($sn -ceq 'idle') { ' 還沒動' } else { ' 等' + (Wait-Text $wt $live $now) }) + '（' + $(if ($ow) { $ow } else { '你' }) + '，' + $(if ($d -lt 60) { '不到 1 分鐘' } elseif ($d -lt 3600) { "$([Math]::Floor($d / 60)) 分鐘" } elseif ($d -lt 86400) { "$([Math]::Floor($d / 3600)) 小時" } else { "$([Math]::Floor($d / 86400)) 天" }) + '）' } }
        if ($mode -ceq 'patrol') {   # "id US why US since US text US why for people US patrolled within idle US nudged in a row US ago" (as unix/kit's)
            if ($st -cne 'done') { foreach ($j in @($nsx.Keys | Sort-Object)) { $q = $nsx[$j]; if ($q[0] -cin 'doing', 'idle' -and $q[2]) { "$id" + $US + 'held' + $US + $j + $US + $q[2] + $US + [string]$ev[$ci[$j - 1]][4] } } }   # what each one holds, not waiting (Held-Nudge)
            $now = [DateTimeOffset]::UtcNow.ToUnixTimeSeconds()
            $ow = ''; foreach ($key in $ord) { if ($on.ContainsKey($key)) { $e = $ev[$on[$key]]; $ow = if ($e[2]) { [string]$e[2] } else { [string]$e[3] }; break } }   # repeat (as unix/kit's): who took the card
            $rc = New-Dict 'int'; $rf = New-Dict 'int'; $ro = New-List; $hv = New-Dict 'bool'
            for ($i = 0; $i -lt $n; $i++) { $e = $ev[$i]; $x = [string]$e[4]
                if ($e[1] -ceq 'act' -and $x.StartsWith('做成機制：', [StringComparison]::Ordinal)) { $hv[$x] = $true; continue }
                if ($e[1] -cnotin 'act', 'reply', 'fyi' -or $x.StartsWith('巡邏：', [StringComparison]::Ordinal)) { continue }
                if (-not $e[2] -and [string]$e[3] -cnotmatch '(^|/)t[0-9][0-9a-z]*$') { continue }   # a program said it (no tab), not someone doing it again (as unix/kit's)
                $x = Task-Nz $x; if ($Utf8.GetByteCount($x) -lt 7) { continue }; if (-not $rc.ContainsKey($x)) { $rf[$x] = $i; $ro.Add($x); $rc[$x] = 0 }; $rc[$x] = $rc[$x] + 1 }
            foreach ($x in $ro) { $t = Office-Cut ([string]$ev[$rf[$x]][4]); if ($rc[$x] -ge 3 -and -not $hv.ContainsKey("做成機制：$t")) { "$id" + $US + 'repeat' + $US + $rc[$x] + $US + $t + $US + $ow } }
            $pz = { param($w, $s, $x, $z, $y, $iw) $kk = "巡邏：$z，現在卡在哪？"; "$id" + $US + $w + $US + $s + $US + $x + $US + $z + $US + $(if ($pt.ContainsKey($kk) -and $now - $pt[$kk] -lt $(if ($iw) { $iw } else { $idle })) { '1' } else { '0' }) + $US + (Dict-Get $pc $kk 0) + $US + (Note-Ago "$s") + $US + $y }
            $aw = $false; for ($j = 1; $j -le $ci.Count; $j++) { if ($dn.ContainsKey("$j")) { continue }; if ((& $wst $j) -cne 'wait') { $aw = $false; break }; $aw = $true }   # every action not done waits for its event (not met nor overdue): not idle
            if ($st -cne 'new' -and $now - $lt -ge $idle -and -not $aw) { & $pz 'idle' $lt $ti '很久沒有動靜' }
            if ($a1 -ge 0 -and $now - $a1 -ge 3600) { & $pz 'ask' $a1 $x1 '問的事還沒有回' }
            if ($qa -ge 0 -and $now - [long]$ev[$qa][0] -ge 600) { & $pz 'user' $ev[$qa][0] $ev[$qa][4] '站長問的話還沒回' $ev[$qa][5] 600 }   # user: you wait for it, ten minutes (extra: whom it was sent to)
            $b = [long]-1; $bx = ''
            for ($j = 1; $j -le $ci.Count; $j++) {
                $e = $ev[$ci[$j - 1]]; $a2 = Task-Af $e[5]; if ($dn.ContainsKey("$j") -or -not $a2 -or (& $wst $j) -ceq 'wait') { continue }   # (it waits for its own event: not idle; as unix/kit)
                $t = [long]0; foreach ($x in $a2.Split(',')) { $kk = [string][long]$x; if (-not $dn.ContainsKey($kk)) { $t = -1; break }; if ($dt[$kk] -gt $t) { $t = $dt[$kk] } }
                if ($t -gt 0 -and $now - $t -ge $idle -and ($b -lt 0 -or $t -lt $b)) { $b = $t; $bx = [string]$e[4]; $bo = Task-Ax $e[5]; if (-not $bo) { $bo = [string]$e[3] } }
            }
            if ($b -ge 0) { & $pz 'act' $b $bx '等的行動都做完了還沒開始' $bo }   # extra: whose it is (its --agent, else the tab that wrote it)
            $b = [long]-1; $bk = 0; for ($j = 1; $j -le $ci.Count; $j++) { $v = $nsx[$j]; if ($v[0] -ceq 'idle' -and -not (Task-Af $ev[$ci[$j - 1]][5]) -and $now - [long]$v[1] -ge $actidle -and ($b -lt 0 -or [long]$v[1] -lt $b)) { $b = [long]$v[1]; $bx = [string]$ev[$ci[$j - 1]][4]; $bo = [string]$v[2]; $bk = $j } }   # given, not moved for ACTIDLE (#93: 30 min)
            if ($b -ge 0) { & $pz 'act' $b $bx "行動 #$bk 派了還沒動" $bo $actidle }
            $b = [long]-1; $bx = ''; $by = ''                              # meet: the oldest open one still waiting for a reply, IDLE since it began
            for ($j = 1; $j -le $mi.Count; $j++) { $e = $ev[$mi[$j - 1]]; if (-not $me.ContainsKey("$j") -and [string]$e[4] -cne '分工' -and $mw[$j] -and $now - [long]$e[0] -ge $idle -and ($b -lt 0 -or [long]$e[0] -lt $b)) { $b = [long]$e[0]; $bx = [string]$e[4]; $by = "$j|" + $mw[$j] } }
            if ($b -ge 0) { & $pz 'meet' $b $bx '會議等回覆' $by }
            for ($j = 1; $j -le $ci.Count; $j++) { $e = $ev[$ci[$j - 1]]; $ag = Task-Ax $e[5]; if (-not $dn.ContainsKey("$j") -and $ag) { & $pz 'assigned' ([long]$e[0]) $e[4] "行動 #$j 派給的 $ag 叫不醒（叫不到，或那格沒有 agent 在跑），請重開那格或改派" $ag } }   # (patrol: kept when it is not live)
            for ($j = 1; $j -le $ci.Count; $j++) {                         # waits: a time come, past the eta (nudged once a wait), a kind never sent
                $e = $ev[$ci[$j - 1]]; if ($dn.ContainsKey("$j") -or -not $wk.ContainsKey("$j") -or $wm.ContainsKey("$j")) { continue }
                $x = & $wkd $j
                if ($x -ceq 'time') { if ($now -ge [long]$we["$j"]) { "$id" + $US + 'timeup' + $US + $j + $US + (& $wto $e) + $US + $e[4] + $US + $ch + $US + (& $wky $j) }; continue }
                if (-not $evq[2].Contains(",$x,")) { "$id" + $US + 'unwired' + $US + $x }
                $du = & $wdue $j
                if ($du -and $now -ge [long]$du) {
                    $kk = "巡邏：等 $($wk["$j"]) 過了預計時間（行動 #$j），現在卡在哪？"; $bo = Task-Ax $e[5]; if (-not $bo) { $bo = [string]$e[3] }
                    "$id" + $US + 'overdue' + $US + $du + $US + $e[4] + $US + "等 $($wk["$j"]) 過了預計時間（行動 #$j）" + $US + $(if ($pt.ContainsKey($kk) -and $pt[$kk] -ge [long]$ws["$j"]) { '1' } else { '0' }) + $US + (Dict-Get $pc $kk 0) + $US + (Note-Ago $du) + $US + $bo + $US + $j + $US + $wk["$j"] + $US + [string][Math]::Floor(($now - [long]$du) / 60)
                }
            }
            if ($gc -and $now -ge $gd) { & $pz 'goal_overdue' $gd $gv[3] "目標卡過了期限還沒達成（負責 $($gv[0])）" $gv[0] }   # kit task goal: past its due, the card not done
            continue
        }
        $sa = New-List; $sb = New-List; $sn = New-List; $take = New-List
        foreach ($key in $ord) {
            if (-not $on.ContainsKey($key)) { continue }; $e = $ev[$on[$key]]
            $take.Add([string]$e[3] + $US + $e[2])
            $nm = if ($e[2]) { [string]$e[2] } else { [string]$e[3] }; if (-not $sn.Contains($nm)) { $sn.Add($nm) }   # (for people: the agent, else the tab)
            if ($e[2] -and -not $sa.Contains($e[2])) { $sa.Add($e[2]) }
            if ($e[3] -and -not $sb.Contains($e[3])) { $sb.Add($e[3]) }
        }
        if ($mode -ceq 'tabs') { [string]$ch; $take.ToArray(); continue }
        if ($mode -ceq 'left' -or $mode -ceq 'page' -or $mode -ceq 'mine') {   # "id US act US k US text", "id US meet US m US topic"; page (kit note --page): "id US k US done|todo|wait|doing US text US channel US done at US waits for", done ones too (as unix/kit's)
            $ok = $left[0] -and "$id" -ceq $left[2]
            foreach ($key in $ord) { if ($on.ContainsKey($key) -and $left[0] -and $ev[$on[$key]][3] -ceq $left[0]) { $ok = $true } }
            if ($mode -ceq 'mine') {                                     # mine: the cards this tab is on (took, or an action of its own not done): "id US channel US title"
                for ($j = 1; $j -le $ci.Count -and -not $ok; $j++) { $ag = Task-Ax $ev[$ci[$j - 1]][5]; if (-not $dn.ContainsKey("$j") -and $ag -and ($ag -ceq $left[1] -or $ag -ceq $left[0])) { $ok = $true } }
                if ($ok) { "$id" + $US + $ch + $US + $ti }; continue }
            for ($j = 1; $j -le $ci.Count; $j++) {
                $e = $ev[$ci[$j - 1]]; $ag = Task-Ax $e[5]
                if (($dn.ContainsKey("$j") -and $mode -ceq 'left') -or $(if ($ag) { $ag -cne $left[1] -and $ag -cne $left[0] } else { -not $ok -or $e[3] -cne $left[0] })) { continue }   # (a card another tab took: its --agent only)
                $a2 = Task-Af $e[5]
                $ready = -not ($a2 -and @($a2.Split(',') | Where-Object { -not $dn.ContainsKey([string][long]$_) }).Count -gt 0)
                if ($mode -ceq 'page') { "$id" + $US + $j + $US + $(if ($dn.ContainsKey("$j")) { 'done' } elseif (-not $ready) { 'todo' } elseif ((& $wst $j) -ceq 'wait') { 'wait' } else { 'doing' }) + $US + $e[4] + $US + $ch + $US + $(if ($dn.ContainsKey("$j")) { $dt["$j"] } else { 0 }) + $US + $(if ($wk.ContainsKey("$j") -and -not $wm.ContainsKey("$j")) { $wk["$j"] }); continue }
                if (-not $ready) { continue }
                $y = & $wst $j
                if ($y -ceq 'wait') {                                       # (waiting for an event still to come: the event wakes it)
                    $ky = [string]$wk["$j"]; $ak = $ky.Substring($ky.IndexOf(':') + 1)   # ask:X no one answers: not a question here now, not a tab, not an agent known, not a question on this card ever (as unix/kit's nask)
                    if ($mode -ceq 'left' -and $ky.StartsWith('ask:', [StringComparison]::Ordinal) -and -not $live.ContainsKey($ak) -and $ak -cnotmatch '(^|/)t[0-9][0-9a-z]*\z' -and -not $aa.Contains(" $ak ") -and @($ev | Where-Object { $_[1] -ceq 'ask' -and $_[5] -ceq $ak }).Count -eq 0) {
                        "$id" + $US + 'act' + $US + $j + $US + [string]$e[4] + $US + "（等的 ask:$ak 不是待答題，也不是哪一格或 agent：等不到。做完就標 done，還要等就改等別的）" }
                    continue }
                $x = [string]$e[4]
                "$id" + $US + 'act' + $US + $j + $US + $x + $US + $(if ($y -ceq 'met') { "（等的 $($wk["$j"]) 到了：$($wr["$j"])" + $(if ($wn["$j"]) { "，$($wn["$j"])" }) + '）' } elseif ($y -ceq 'over') { if ((& $wkd $j) -ceq 'time') { '（等的時間到了）' } else { "（等的 $($wk["$j"]) 過了預計時間還沒到）" } } elseif ($x.Contains('等') -or $x.ToLowerInvariant().Contains('wait')) { "（要等什麼就用 kit task act $id $j --wait 種類:鍵 記下來，到了會叫醒你）" })
            }
            if ($ok -and $left[1] -and $mode -ceq 'left') { for ($j = 1; $j -le $mi.Count; $j++) { if (-not $me.ContainsKey("$j") -and [string]$ev[$mi[$j - 1]][4] -cne '分工' -and (",$($mw[$j]),").Contains(",$($left[1]),")) { "$id" + $US + 'meet' + $US + $j + $US + $ev[$mi[$j - 1]][4] } } }
            if ($mode -ceq 'left') { for ($j = 1; $j -le $mi.Count; $j++) { $e = $ev[$mi[$j - 1]]   # split work open: its taker closes it, the ones asked answer
                if ($me.ContainsKey("$j") -or [string]$e[4] -cne '分工' -or (-not $rp[$j] -and $now - [long]$e[0] -ge 600)) { continue }
                if ($left[0] -and $e[3] -ceq $left[0]) { "$id" + $US + 'split' + $US + $j + $US + $ch } elseif ($left[1] -and (",$($mw[$j]),").Contains(",$($left[1]),")) { "$id" + $US + 'splitq' + $US + $j + $US + $ch } } }
            if ($mode -ceq 'left') { for ($i = $la + 1; $i -lt $n; $i++) { if ($uq.ContainsKey("$i") -and (($left[1] -and $ev[$i][5] -ceq $left[1]) -or ($left[0] -and $ev[$i][5] -ceq $left[0]))) { "$id" + $US + 'user' + $US + '0' + $US + $ev[$i][4]; break } } }   # your words sent to it, not answered yet
            if ($mode -ceq 'left' -and (& $gm $gv[0])) { $t = $false   # the goal card of its owner, not done: left, unless an action of its own waits for something to come
                for ($j = 1; $j -le $ci.Count; $j++) { $e = $ev[$ci[$j - 1]]; $ag = Task-Ax $e[5]; if (-not $dn.ContainsKey("$j") -and (& $wst $j) -ceq 'wait' -and $(if ($ag) { & $gm $ag } else { (& $gm $e[2]) -or (& $gm $e[3]) })) { $t = $true } }
                if (-not $t) { "$id" + $US + 'goal' + $US + '0' + $US + $gv[3] + $US + $gv[2] } }
            continue
        }
        if ($mode -ceq 'wake') {
            [string]$ch
            for ($j = 1; $j -le $ci.Count; $j++) {
                $e = $ev[$ci[$j - 1]]; $a2 = Task-Af $e[5]
                if ($dn.ContainsKey("$j") -or -not (",$a2,").Contains(",$wake,")) { continue }
                if (@($a2.Split(',') | Where-Object { -not $dn.ContainsKey([string][long]$_) }).Count -gt 0) { continue }
                "$j" + $US + (& $wto $e) + $US + $e[4]
            }
            continue
        }
        if ($mode -ceq 'event') {                                       # "id US k US agent US tab US text US channel" of each action whose wait it meets
            for ($j = 1; $j -le $ci.Count; $j++) {
                $e = $ev[$ci[$j - 1]]; if ($dn.ContainsKey("$j") -or -not $wk.ContainsKey("$j") -or $wm.ContainsKey("$j") -or (& $wkd $j) -cne $evq[0]) { continue }
                $x = & $wky $j
                if ($(if ($evq[0] -cin 'ci', 'scratch', 'review') { -not $x.StartsWith($evq[1], [StringComparison]::Ordinal) -and -not $evq[1].StartsWith($x, [StringComparison]::Ordinal) } else { $x -cne $evq[1] })) { continue }
                "$id" + $US + $j + $US + (& $wto $e) + $US + $e[4] + $US + $ch
            }
            continue
        }
        $agt = $sn.ToArray() -join '、'
        if ($mode -ceq 'line') { '#' + $id + ' [' + $st + '] ' + $ti + '（' + $(if ($ch) { '#' + $ch + '，' }) + $(if ($agt) { $agt + '，' }) + (Note-Ago $ev[$n - 1][0]) + '）'; continue }
        if ($mode -ceq 'text') {
            '#' + $id + ' ' + $ti
            '狀態：' + $st + $(if ($ch) { '　頻道：#' + $ch }) + '　接的：' + $(if ($agt) { $agt } else { '還沒有人' })
            if ($go) { '目標：' + $go }
            if ($gc) { '目標卡：負責 ' + $gv[0] + '，期限 ' + $gv[2] + '，完成條件 ' + $gv[3] }
            if ($wy) { '為什麼：' + $wy }
            if ($bd) { '邊界：' + $bd }
            if ($ve) { '驗證：' + $ve }
            if ($ls) { '下次怎麼改：' + $ls }
            if ($lp) { '驗證過：' + $lp }
            if ($hs -or $hr -or $lvO.Count) { $ltx = @(foreach ($lvm in $lvO) { $(if ($lvm) { "$lvm " }) + (Task-Bare $lvS[$lvm]).Substring(0, [Math]::Min(7, (Task-Bare $lvS[$lvm]).Length)) + $(if ($lvH[$lvm] -cne 'read') { '（回報）' }) }) -join '、'
                $lbx = @(foreach ($lvm in $lvO) { if ($hr -and $(if ($lvF[$lvm]) { Task-Eqk $lvF[$lvm] $lvFT[$lvm] $hr $htr } else { Task-Eqk $lvS[$lvm] $lvT[$lvm] $hr $htr }) -cne 'true') { $(if ($lvm) { "$lvm " }) } }) -join '、'; $shOk = (Task-Eqk $hs $hts $hr $htr) -ceq 'true'; $shRd = @($lvO | Where-Object { $lvH[$_] -ceq 'read' }); $shAll = $shRd.Count -and -not @($shRd | Where-Object { $(if ($lvF[$_]) { Task-Eqk $lvF[$_] $lvFT[$_] $hr $htr } else { Task-Eqk $lvS[$_] $lvT[$_] $hr $htr }) -cne 'true' }).Count
                $b1 = Task-Bare $hs; $b2 = Task-Bare $hr; '送審：' + $(if ($b1) { $b1.Substring(0, [Math]::Min(7, $b1.Length)) } else { '—' }) + '　審查 OK：' + $(if ($b2) { $b2.Substring(0, [Math]::Min(7, $b2.Length)) } else { '—' }) + '　實際裝的：' + $(if ($ltx) { $ltx } else { '—' }) + $(if ($shOk -and $shAll -and -not $lbx) { '（三個一樣）' } elseif ($shOk) { '（送審和審查一樣' + $(if ($lbx) { "；${lbx}裝的不一樣" }) + '）' }) }
            for ($j = 1; $j -le $ci.Count; $j++) {
                $e = $ev[$ci[$j - 1]]; $a2 = Task-Af $e[5]; $ag = Task-Ax $e[5]; if (-not $ag) { $ag = $(if ($e[2]) { $e[2] } elseif ($e[3]) { $e[3] } else { '你' }) }
                '行動 #' + $j + '：' + $e[4] + '（' + $ag + $(if ($a2) { '，等 #' + $a2.Replace(',', '、#') }) + $(if ($wk.ContainsKey("$j")) { '，等 ' + $wk["$j"] + $(if ($wm.ContainsKey("$j")) { '（到了：' + $wr["$j"] + '）' } elseif ($wp.ContainsKey("$j")) { '（' + $(if ($wpn["$j"]) { $wpn["$j"] } else { $wpr["$j"] }) + '；' + (Note-Ago $wp["$j"]) + '）' }) }) + $(if ($dn.ContainsKey("$j")) { '，做完了' + $(if ($dp["$j"]) { '，驗證過：' + $dp["$j"] }) }) + '）'
            }
            for ($j = 1; $j -le $mi.Count; $j++) { $e = $ev[$mi[$j - 1]]; '會議 #' + $j + '：' + $e[4] + '（' + ([string]$e[5]).Replace(',', '、') + '；回了 ' + $rp[$j] + '/' + $mg[$j] + $(if ($mst.ContainsKey("$j")) { '；第 ' + $mst["$j"] + ' 步' }) + $(if ($me.ContainsKey("$j")) { '；已結論' }) + '）'
                if ($mo.ContainsKey("$j")) { for ($x = 1; $x -le $mo["$j"].Count; $x++) { '  做法 ' + $x + '：' + $mo["$j"][$x - 1] + $(if ($mrc["$j"] -ceq "$x") { '（主管建議）' }) } } }
            foreach ($e in $ev) { if ($e[1] -cmatch '^(reply|fyi|notice)\z') { '  ' + (Note-Ago $e[0]) + ' ' + $(if ($e[2]) { $e[2] } elseif ($e[3]) { $e[3] } else { '你' }) + $(if ($e[1] -cne 'reply') { '（' + $e[1] + '）' }) + '：' + $e[4] }
                elseif ($e[1] -ceq 'hc') { '  ' + (Note-Ago $e[0]) + ' ' + $e[5] + ' → ' + $(if ($e[3]) { $e[3] } else { $e[2] }) + '（hc）：' + $e[4] } }   # (Card-Hc: an hc message, from extra to the tab that got it)
            continue
        }
        $hide = $mode -ceq 'status' -and $pv
        $o = '{"id": ' + $id + ', "title": ' + (Task-Q $(if ($hide) { '（私人）' } else { $ti })) + ', "channel": ' + (Task-Qn $ch) + ', "state": ' + (Task-Q $st) + ', "agents": [' + ((@($sa.ToArray()) | ForEach-Object { Task-Q $_ }) -join ', ') + '], "tabs": [' + ((@($sb.ToArray()) | ForEach-Object { Task-Q $_ }) -join ', ') + '], "since": ' + $since + '000, "at": ' + $ev[$n - 1][0] + '000, "last": ' + $(if ($last -ge 0 -and -not $hide) { & $tev $last } else { 'null' }) + ', "said": ' + $(if ($sd -ge 0 -and -not $hide) { & $tev $sd } else { 'null' }) + ', "pages": [' + $(if ($hide) { '' } else { $pgs.ToArray() -join ', ' }) + '], "private": ' + $(if ($pv) { 'true' } else { 'false' }) + ', "asks": [' + ((@($ak.ToArray()) | ForEach-Object { Task-Q $_ }) -join ', ') + '], "acts": ['
        if (-not $hide) { $o += (@(for ($j = 1; $j -le $ci.Count; $j++) { $e = $ev[$ci[$j - 1]]; $ag = Task-Ax $e[5]; '{"k": ' + $j + ', "text": ' + (Task-Q $e[4]) + ', "agent": ' + (Task-Qn $(if ($ag) { $ag } else { $e[2] })) + ', "after": [' + (Task-Af $e[5]).Replace(',', ', ') + '], "done": ' + $(if ($dn.ContainsKey("$j")) { 'true' } else { 'false' }) + ', "proof": ' + (Task-Qn $dp["$j"]) + ', "at": ' + $e[0] + '000, "wait": ' + (& $wj $j) + ', "now": ' + $nw[$j] + '}' }) -join ', ') }
        $o += '], "meets": ['
        if (-not $hide) { $o += (@(for ($j = 1; $j -le $mi.Count; $j++) { $e = $ev[$mi[$j - 1]]; '{"m": ' + $j + ', "topic": ' + (Task-Q $e[4]) + ', "with": [' + ((@(([string]$e[5]).Split(',')) | ForEach-Object { Task-Q $_ }) -join ', ') + '], "open": ' + $(if ($me.ContainsKey("$j")) { 'false' } else { 'true' }) + ', "at": ' + $e[0] + '000, "replies": ' + $rp[$j] + ', "step": ' + $(if ($mst.ContainsKey("$j")) { $mst["$j"] } else { 'null' }) + ', "members": [' + ((@($xi = 0; foreach ($x in ([string]$e[5]).Split(',')) { $xi++; $t = $mr["$j,$xi"]; '{"agent": ' + (Task-Q $x) + ', "replied": ' + $(if ($null -ne $t) { 'true, "at": ' + $ev[$t][0] + '000, "text": ' + (Task-Q $ev[$t][4]) } else { 'false, "at": null, "text": null' }) + '}' })) -join ', ') + '], "options": [' + ((@(if ($mo.ContainsKey("$j")) { for ($x = 1; $x -le $mo["$j"].Count; $x++) { '{"n": ' + $x + ', "text": ' + (Task-Q $mo["$j"][$x - 1]) + ', "recommended": ' + $(if ($mrc["$j"] -ceq "$x") { 'true' } else { 'false' }) + '}' } })) -join ', ') + '], "conclusion": ' + $(if ($me.ContainsKey("$j")) { Task-Q $ev[$me["$j"]][4] } else { 'null' }) + '}' }) -join ', ') }
        $o += '], "asking": ' + $(if ($qa -ge 0) { '{"at": ' + $ev[$qa][0] + '000, "to": ' + (Task-Q $ev[$qa][5]) + '}' } else { 'null' })
        $shRd = @($lvO | Where-Object { $lvH[$_] -ceq 'read' }); $shAll = $shRd.Count -and -not @($shRd | Where-Object { $(if ($lvF[$_]) { Task-Eqk $lvF[$_] $lvFT[$_] $hr $htr } else { Task-Eqk $lvS[$_] $lvT[$_] $hr $htr }) -cne 'true' }).Count; $shOk = (Task-Eqk $hs $hts $hr $htr) -ceq 'true'
        $o += ', "shas": {"sent": ' + (Task-Qn (Task-Bare $hs)) + ', "sent_tree": ' + (Task-Qn $hts) + ', "sent_kind": ' + $(if ($hs) { Task-Q (Task-Kd $hs) } else { 'null' }) + ', "sent_how": ' + $(if ($hs) { Task-Q $(if ($hhs -ceq 'read') { 'read' } else { 'reported' }) } else { 'null' }) + ', "reviewed": ' + (Task-Qn (Task-Bare $hr)) + ', "reviewed_tree": ' + (Task-Qn $htr) + ', "reviewed_kind": ' + $(if ($hr) { Task-Q (Task-Kd $hr) } else { 'null' }) + ', "reviewed_how": ' + $(if ($hr) { Task-Q $(if ($hhr -ceq 'read') { 'read' } else { 'reported' }) } else { 'null' }) + ', "live": [' + (@(foreach ($lvm in $lvO) { '{"machine": ' + (Task-Qn $lvm) + ', "kind": ' + (Task-Q (Task-Kd $lvS[$lvm])) + ', "sha": ' + (Task-Q (Task-Bare $lvS[$lvm])) + ', "tree": ' + (Task-Qn $lvT[$lvm]) + ', "from": ' + (Task-Qn $lvF[$lvm]) + ', "how": ' + (Task-Q $(if ($lvH[$lvm] -ceq 'read') { 'read' } else { 'reported' })) + ', "same": ' + $(if ($lvF[$lvm]) { Task-Eqk $lvF[$lvm] $lvFT[$lvm] $hr $htr } else { Task-Eqk $lvS[$lvm] $lvT[$lvm] $hr $htr }) + '}' }) -join ', ') + '], "ok": ' + $(if ($shOk) { 'true' } else { 'false' }) + ', "same": ' + $(if ($shOk -and $shAll) { 'true' } else { 'false' }) + '}'
        $o += ', "stuck": ' + $(if ($hide) { 'null' } else { Task-Qn $sw })
        if ($mode -ceq 'show') { $o += ', "goal": ' + (Task-Qn $go) + ', "goal_card": ' + $(if ($gc) { '{"owner": ' + (Task-Q $gv[0]) + ', "due": ' + $gd + '000, "when": ' + (Task-Q $gv[3]) + '}' } else { 'null' }) + ', "proof": ' + (Task-Qn $lp) + ', "verify": ' + (Task-Qn $ve) + ', "why": ' + (Task-Qn $wy) + ', "bounds": ' + (Task-Qn $bd) + ', "thread": [' + ((@(for ($i = 0; $i -lt $n; $i++) { if ($ev[$i][1] -cne 'prog') { & $tev $i } })) -join ', ') + ']' }   # (progress: on its wait only)
        $o + '}'
    }
}
function Task-Text([string]$s, [string]$use, [int]$max = $PendMax) { # one line (TAB, CR, LF made spaces), trimmed, 1 to max bytes (PendMax: a title)
    $s = ($s -replace "[`t`r`n]", ' ').Trim(' ')
    if (-not $s) { Die-C usage $use }
    if ($Utf8.GetByteCount($s) -gt $max) { Die-C too-long "太長（最多 $max bytes）" }
    $s
}
function Task-Add([string]$f, [string]$kind, [string]$text, [string]$extra, [string]$ag, [string]$tb, [string]$at = '', [string]$pf = '') { # one line at the end of the task's file ($script:TaskAt its time; -at: a time the caller already used; pf: a 7th column, the --proof of a done)
    $script:TaskAt = if ($at) { $at } else { [string]([DateTimeOffset]::UtcNow.ToUnixTimeSeconds()) }
    try { [IO.File]::AppendAllText($f, "$($script:TaskAt)`t$kind`t$ag`t$tb`t$text`t$extra$(if ($pf) { "`t$pf" })`n", $Utf8) } catch { Die-C no-write "寫不進 $f" }
}
$script:ProofHow = '要附查得到的證據：commit（repo@sha 也行）、#號碼（PR、CI 那一輪，owner/repo#PR 也行）、網址、或檔案路徑（截圖、CI 日誌；別台的寫 機器:/路徑），例如 --proof "跑了 X，看到 Y：abc1234 CI 綠"'
$script:ProofBlock = $false   # false: a proof short of evidence is said (提醒), not refused (t6f, t18: one day of warnings first) (as unix/kit's PROOF_BLOCK)
function Proof-No([string]$m) { if ($script:ProofBlock) { Die-C usage $m }; if (-not $script:WarnOff) { [Console]::Error.WriteLine("kit: 提醒（之後會擋下）：$m") } }   # (as unix/kit's proof_no; WarnOff: a call whose stderr is not shown)
function Proof-Shas([string]$pf) { # its words that look like a commit (7 to 40 hex, a digit and a letter in it) (as unix/kit's proof_shas)
    @([regex]::Matches($pf, '[0-9A-Za-z]+') | ForEach-Object { $_.Value } | Where-Object { $_.Length -ge 7 -and $_.Length -le 40 -and $_ -cmatch '^[0-9a-f]+\z' -and $_ -match '[0-9]' -and $_ -cmatch '[a-f]' })
}
function Proof-Ev([string]$pf) { # empty: usage; else Proof-No unless it points at something someone can check: a commit, #N, a URL or
    # <machine>:/path (its form only), a file here (/a/b, ~/a, and on Windows C:/a: it has to be there); a tab on another machine's: checked
    # there, before it was sent (as unix/kit's proof_ev)
    if (-not ($pf -replace "[ `t`r`n]", '')) { Die-C usage ('標做完要附驗證：--proof "跑了什麼、看到什麼"；' + $script:ProofHow) }
    if (Far-Tab ([string]$env:KIT_TAB)) { return }
    $ok = @(Proof-Shas $pf).Count -gt 0 -or $pf -match '#[0-9]+|[A-Za-z0-9._-]:/'
    $t = ' ' + ($pf -replace '[（），。、；：「」]', ' ')            # (fullwidth punctuation around a file: a space)
    $rx = if ($script:OnWindows) { '[\s(](~/|/[^/\s]+/|[A-Za-z]:/)[^\s]*' } else { '[\s(](~/|/[^/\s]+/)[^\s]*' }
    foreach ($m in [regex]::Matches($t, $rx)) {
        $ok = $true
        $f = $m.Value.Substring(1); if ($f.StartsWith('~/')) { $f = Join-Path $HOME $f.Substring(2) }
        for ($q = 0; $q -lt 2 -and -not (Test-Path -LiteralPath $f); $q++) { $f = $f -replace '[).,;:]\z', '' }
        if (-not (Test-Path -LiteralPath $f)) { Proof-No "--proof 裡的檔案找不到：$f（證據要是真的在的檔案；別台的寫 機器:/路徑）"; return }
    }
    if (-not $ok) { Proof-No ('只寫一句話不算驗證：' + $script:ProofHow) }
}
$script:DropMin = 10   # a drop's reason: bytes left once the lazy words and punctuation are out (as unix/kit)
$script:DropHow = '寫為什麼不做、別人看得懂能判斷的，例如 --why "跟 #3 重複，那邊做了" 或 --why "需求取消：站長 12/9 在 #herdr 說不要了"'
function Task-Why([string]$wy, [string]$use) { # a drop's reason, else usage: one line of at most PendMax bytes, at least DropMin once 不做、算了 and the like and the punctuation are out (as unix/kit's task_why)
    if (-not ($wy -replace "[ `t`r`n]", '')) { Die-C usage ('收掉要寫原因：kit task act N K drop --why "為什麼不做"；' + $script:DropHow) }
    $t = $wy -creplace "[ `t`r`n.,!?;~。，、！？；～…「」（）]", '' -creplace '不做了*|不用了*|不需要了*|沒必要|不必要|算了|先不|不重要|沒空|太忙|跳過|略過|之後再說|以後再說|再說|不想|沒差', '' -replace 'skip|wontfix|n/*a|none|nope', ''
    if ($Utf8.GetByteCount($t) -lt $script:DropMin) { Die-C usage "原因太短或太空泛：「$wy」。$($script:DropHow)" }
    Task-Text $wy $use
}
function Task-Proof([string]$pf, [string]$use) { # the --proof of a done (one line, 1 to PendMax bytes), else usage (nothing written yet); a commit in it
    # CI here knows: one green is enough, else red or still running: Proof-No (its evidence: Proof-Ev, where the command was typed) (as unix/kit's task_proof)
    if (-not ($pf -replace "[ `t`r`n]", '')) { Die-C usage ('標做完要附驗證：--proof "跑了什麼、看到什麼"；' + $script:ProofHow) }
    $e = Join-Path $TaskDir 'events.tsv'; $g = $false; $b = @()
    if (Test-Path -LiteralPath $e -PathType Leaf) {
        $ci = @([IO.File]::ReadAllLines($e, $Utf8) | ForEach-Object { , ($_ -split "`t") } | Where-Object { $_.Count -ge 4 -and $_[1] -ceq 'ci' })
        foreach ($s in Proof-Shas $pf) {
            $t = ''; $q = $false
            foreach ($c in $ci) { if ($c[2].StartsWith($s, [StringComparison]::Ordinal)) { if ($c[3] -cin 'ok', 'fail') { $t = $c[3] } elseif ($c[3] -cin 'queued', 'running') { $q = $true } } }
            if ($t -ceq 'ok') { $g = $true } elseif ($t -ceq 'fail') { $b += "$s CI 是紅的" } elseif ($q) { $b += "$s CI 還在跑（等它：--wait ci:$s）" }
        }
    }
    if (-not $g -and $b.Count) { Proof-No ('還不能標做完：' + ($b -join '、') + '；綠了再標') }
    Task-Text $pf $use
}
function Task-Asks { # @(id, time, N) of every ask line in the task files (as unix/kit's task_asks)
    foreach ($n in @(Task-Ids)) { foreach ($l in [IO.File]::ReadAllText((Join-Path $TaskDir "$n.tsv"), $Utf8).Split("`n")) { $c = $l.Split("`t"); if ($c.Count -ge 6 -and $c[1] -ceq 'ask' -and $c[0] -cmatch '^[0-9]+\z') { , @($c[5], [long]$c[0], [string]$n) } } }
}
function Task-Here([string]$n, [string]$tab) { # @(number, file) of task N (one that is there), else of the task TAB's tab.tsv says (none, or not there: $null)
    if ($n) { return Task-N $n }
    if (-not $tab) { return $null }
    $n = if (Far-Tab $tab) { [string]$env:KIT_TAB_TASK } else { Tab-Get (Tab-Dir $tab) 'task' }; if ($n -cnotmatch '^[0-9]+\z') { return $null }   # (a tab on another machine: its tab.tsv's, Task-Far)
    $f = Join-Path $TaskDir "$n.tsv"
    if (-not (Test-Path -LiteralPath $f -PathType Leaf) -or (Get-Item -LiteralPath $f).Length -eq 0) { return $null }
    , @($n, $f)
}
function Task-AgentTab([string]$ag) { # the first tab (by name) bound to that agent (kit tab bind, kit open --agent); none: AG itself when
    # it is a tab (a tab's id here, or <machine>/<tab>), else '' (as unix/kit's task_agent_tab)
    $d = Join-Path $KitConf 'tabs'
    if (-not $ag) { return '' }
    $o = $ag; $ag = Addr-Here $ag
    if (Test-Path -LiteralPath $d -PathType Container) {
        $n = [string[]]@(Get-ChildItem -LiteralPath $d -Directory | ForEach-Object { $_.Name }); [Array]::Sort($n, [StringComparer]::Ordinal)
        foreach ($x in $n) { if ((Tab-Get (Tab-Dir $x) 'agent') -ceq $ag) { return $x } }
    }
    if ($ag -cne $o) { return $ag }   # (<this machine>/<tab>: that tab here)
    if ((Far-Tab $ag) -or ($ag -cmatch '^[A-Za-z0-9_][A-Za-z0-9._-]*\z' -and (Test-Path -LiteralPath (Join-Path (Tab-Dir $ag) 'tab.tsv') -PathType Leaf))) { return $ag }
    ''
}
function Far-Tab([string]$n) { $n.Length -le 128 -and $n -cmatch '^[A-Za-z0-9_][A-Za-z0-9._-]*/[A-Za-z0-9_][A-Za-z0-9._-]*\z' }   # <machine>/<tab>: a tab on another machine (as unix/kit's far_tab)
function Addr-Here([string]$a) { # each <this machine>/<tab> as <tab>, its name here (as unix/kit's addr_here)
    $m = (This-Machine) + '/'; ($a.Split(',') | ForEach-Object { if ($_.StartsWith($m, [StringComparison]::Ordinal) -and $_.Length -gt $m.Length) { $_.Substring($m.Length) } else { $_ } }) -join ','
}
function Task-Who([string]$n) { (Valid-Name $n) -or (Far-Tab $n) }   # an agent's name, or a tab on another machine (--to, --agent)
function Task-AskMet([string]$n, [string]$f, [string]$tx, $ht, [string]$ans = '') { # this tab replied on card N (file F): its actions waiting ask:<this agent | <machine>/<tab> | tab>
    # met (answered, the reply as the note), woken: kit event ask, this card only (as unix/kit's task_ask_met)
    $u = $ht[0]; if ($u.Contains('/')) { $u = $u.Substring($u.LastIndexOf('/') + 1) }
    $W = @{}
    foreach ($l in [IO.File]::ReadAllLines($f, $Utf8)) { $e = $l.Split("`t"); if ($e.Count -lt 6 -or $e[0] -cnotmatch '^[0-9]+\z') { continue }
        $j = $e[5].Split('|')[0]
        if ($e[1] -ceq 'wait') { $W[$j] = if ($e[4].StartsWith('ask:', [StringComparison]::Ordinal)) { $e[4].Substring(4) } else { '' } } elseif ($e[1] -cin 'met', 'actdone') { $W.Remove($j) } }
    $done = @{}
    foreach ($x in $W.Values) { if (-not $x -or $done.ContainsKey($x) -or -not ($x -ceq $ht[1] -or $x -ceq $ht[0] -or $x -ceq $u)) { continue }; $done[$x] = 1
        $nt = if ([Text.Encoding]::UTF8.GetByteCount($tx) -le 200) { $tx } else { '回覆在卡上' }   # (an event's note is short)
        $q = $script:Quiet; $script:Quiet = $true; $old = @($env:KIT_EVENT_CARD, $env:KIT_EVENT_ACTS, $env:KIT_EVENT_PROG); $env:KIT_EVENT_CARD = $n
        if ($ans) { $env:KIT_EVENT_ACTS = $ans; $rr = 'answered' } else { $env:KIT_EVENT_PROG = '1'; $rr = 'progress' }   # --answers K: those met; else progress (as unix/kit's)
        try { $null = Cmd-Event @('ask', $x, $rr, '--note', $nt) } catch { } finally { $env:KIT_EVENT_CARD = $old[0]; $env:KIT_EVENT_ACTS = $old[1]; $env:KIT_EVENT_PROG = $old[2]; $script:Quiet = $q } }
}
function Task-ReviewMet([string]$n, [string]$f, [string]$tx, [string]$from) { # what was just said on card N (file F) names exactly one sha an open action here waits
    # review:<it> for (7 to 40 hex, either one a prefix of the other) and says it passed or not: kit event review <it> ok|fail (the words its note),
    # this card only; the line to say, else '' (as unix/kit's task_review_met; #152 action 30)
    $o = New-List object; foreach ($c in @(Task-Open $f)) { if ($c[2].StartsWith('review:', [StringComparison]::Ordinal)) { $o.Add($c) } }
    if ($o.Count -eq 0) { return '' }
    $K = @{}
    foreach ($m in [regex]::Matches($tx, '[0-9A-Za-z]+')) { $h = $m.Value.ToLowerInvariant(); if ($h.Length -lt 7 -or $h.Length -gt 40 -or $h -cmatch '[^0-9a-f]') { continue }
        foreach ($c in $o) { $w = $c[2].Substring(7); if ($w.StartsWith($h, [StringComparison]::Ordinal) -or $h.StartsWith($w, [StringComparison]::Ordinal)) { $K[$w] = 1 } } }
    if ($K.Count -ne 1) { return '' }                                    # (two different ones named: which passed is not clear, none sent)
    $k = @($K.Keys)[0]
    if ($tx -cmatch '^(\[[^\]]*\] )?巡邏：') { return '' }   # kit's own patrol, not a verdict (as unix/kit)
    $t = if ($tx -match '嗎|？|\?') { $tx.Replace('可以', '') } else { $tx }   # a question's 可以 is asked, not said (as unix/kit)
    $r = if ($t -cmatch '要改|不給過|不過|沒過|退回|不行|不可以|沒通過|不通過|未通過') { 'fail' } elseif ($t -match '給過|通過|可以|lgtm') { 'ok' } else { '' }   # (not 過了: 過了預計時間)
    if (-not $r) { return '' }
    foreach ($l in [IO.File]::ReadAllLines($f, $Utf8)) { $e = $l.Split("`t"); if ($e.Count -lt 6 -or $e[0] -cnotmatch '^[0-9]+\z' -or $e[1] -cne 'set' -or $e[5] -cne 'reviewed') { continue }
        $x = $e[4].Split(' ')[0]; if ($x.StartsWith($k, [StringComparison]::Ordinal) -or $k.StartsWith($x, [StringComparison]::Ordinal)) { return '' } }
    $sv = @($script:JsonOut, $script:Quiet, $script:WarnOff, $script:DieThrow, $env:KIT_EVENT_FROM, $env:KIT_EVENT_CARD); $script:JsonOut = $false; $script:Quiet = $true; $script:WarnOff = $true; $script:DieThrow = $true
    $env:KIT_EVENT_FROM = $from; $env:KIT_EVENT_CARD = $n
    try { $null = Cmd-Event @('review', $k, $r, '--note', (Office-Cut $tx 200)) } catch { return '' } finally { $script:JsonOut = $sv[0]; $script:Quiet = $sv[1]; $script:WarnOff = $sv[2]; $script:DieThrow = $sv[3]; $env:KIT_EVENT_FROM = $sv[4]; $env:KIT_EVENT_CARD = $sv[5] }
    $w = (@(foreach ($c in $o) { if ($c[2] -ceq "review:$k") { "$(if ($c[1]) { $c[1] } else { '你' })（行動 $($c[0])）" } }) -join '、')
    "記下審查：$($k.Substring(0, [Math]::Min(8, $k.Length))) $(if ($r -ceq 'ok') { '給過' } else { '要改' }) → 叫醒 $w"
}
function Tab-State([string]$n) { # live (its tab runs something not a shell), shell (only its shell), gone (kit binds no tab to it, hc knows none: exit 3, 4); no hc, or hc can't tell: live (as unix/kit's tab_state)
    if (-not @(Get-Command hc -CommandType Application -ErrorAction SilentlyContinue).Count) { return 'live' }
    $t = Task-AgentTab $n; if (-not $t) { $t = Addr-Here $n }
    $o = Hc-Out @('get', $t, '--json'); if ($script:HcRc -in 3, 4) { return 'gone' } elseif ($script:HcRc -ne 0) { return 'live' }
    $g = $null; try { $g = $o | ConvertFrom-Json } catch { }
    $fg = if ($g) { $g.PSObject.Properties['foreground'] } else { $null }   # (strict mode: a missing property throws)
    $nm = if ($fg -and $fg.Value -and $fg.Value.PSObject.Properties['name']) { [string]$fg.Value.name } else { '' }
    if ($nm -match '^-?(zsh|bash|sh|dash|fish|pwsh|pwsh\.exe|powershell|powershell\.exe|cmd\.exe)$') { 'shell' } else { 'live' }
}
function Task-Reach([string]$n) { # $false when N is a bare tab id (t2, t1d) hc here does not know (no hc: $true); $script:KrHint "，是不是 <machine>/N？"
    # when a connected machine has it. Agent and role names, <machine>/<tab>: $true (as unix/kit's task_reach)
    $script:KrHint = ''
    if ($n -cnotmatch '^t[0-9]' -or $n.Contains('/')) { return $true }
    if (-not @(Get-Command hc -CommandType Application -ErrorAction SilentlyContinue).Count) { return $true }
    if (Task-AgentTab $n) { return $true }
    $null = Hc-Out @('get', $n, '--json'); if ($script:HcRc -eq 0) { return $true }
    $j = Hc-Json @('machine', 'ls', '--json')
    foreach ($m in @(if ($j) { $j.machines })) {
        if ($m.state -ne 'connected' -or "$($m.name)" -notmatch '^[A-Za-z0-9._-]+$') { continue }
        $null = Hc-Out @('get', "$($m.name)/$n", '--json'); if ($script:HcRc -eq 0) { $script:KrHint = "，是不是 $($m.name)/${n}？"; break }
    }
    $false
}
function Task-Shell([string]$n) { # $true when N's tab (a tab id, <machine>/<tab>, an agent's tab) runs only a shell, no agent to do what it is given;
    # not found, no hc: $false (as unix/kit's task_shell)
    if (-not (Has-Command 'hc')) { return $false }
    $t = $n; if ($n -cnotmatch '^t[0-9]' -and -not $n.Contains('/')) { $t = Task-AgentTab $n; if (-not $t) { return $false } }
    $j = Hc-Json @('get', $t, '--json'); if (-not $j -or -not $j.PSObject.Properties['foreground'] -or -not $j.foreground -or -not $j.foreground.PSObject.Properties['name']) { return $false }   # (StrictMode: a reply with no foreground, as a far tab's)
    ("$($j.foreground.name)".ToLowerInvariant() -creplace '\.exe\z', '') -cin 'bash', '-bash', 'zsh', '-zsh', 'sh', 'dash', 'fish', 'nu', 'pwsh', 'powershell', 'cmd'
}
function Task-Repo { # this folder's git repo's name, as a channel name (none: '') (as unix/kit's task_repo)
    $top = "$(@(Git-Q rev-parse --show-toplevel) -join '')".Trim()
    if ($LASTEXITCODE -eq 0 -and $top) { ((([IO.Path]::GetFileName($top.TrimEnd('/', '\'))).ToLowerInvariant() -creplace '[^a-z0-9-]', '-') -creplace '-+', '-').Trim('-') } else { '' }
}
function Task-Chan { # this folder's channel: the first (by name) whose repos= has its git repo (KIT_REPO: that repo, from Task-Far on
    # another machine), else the repo's name (none: '') (as unix/kit's task_chan)
    $r = [string]$env:KIT_REPO; if (-not (Valid-Name $r)) { $r = Task-Repo }
    if (-not $r) { return '' }
    foreach ($c in @(Chan-Conf)) { if (",$($c[1]),".Contains(",$r,")) { return $c[0] } }
    $r
}
function Office-Get([string]$k) { # office.conf's KEY= value (as unix/kit's office_get)
    $f = Join-Path $KitConf 'office.conf'
    if (Test-Path -LiteralPath $f -PathType Leaf) { foreach ($l in [IO.File]::ReadAllText($f, $Utf8).Split("`n")) { if ($l.EndsWith("`r")) { $l = $l.Substring(0, $l.Length - 1) }; if ($l.StartsWith("$k=", [StringComparison]::Ordinal)) { return $l.Substring($k.Length + 1) } } }
    ''
}
function Task-Far($a) { # @(what it printed, tab, agent): kit A (task ..., office say ...) on office.conf's tasks= machine (kit task --on: that one) over hc exec, as this tab (as unix/kit's task_far)
    $m = if ($script:TaskOn) { $script:TaskOn } else { Office-Get 'tasks' }; $me = Office-Get 'machine'
    if ($m -cnotmatch '^[A-Za-z0-9_][A-Za-z0-9._-]*\z') { Die-C usage "office.conf 的 tasks= 只能是 hc 的機器名稱：$m" }
    if (-not $me) { Die-C usage "office.conf 有 tasks=${m}，還要寫 machine=<${m} 的 hc 叫這台什麼>" }
    if ($me -cnotmatch '^[A-Za-z0-9_][A-Za-z0-9._-]*\z') { Die-C usage "office.conf 的 machine= 只能是 hc 的機器名稱：$me" }
    $hc = @(Get-Command hc -CommandType Application -ErrorAction SilentlyContinue)
    if ($hc.Count -eq 0) { Die-C unreachable "任務卡在 ${m}，這台沒有 hc：沒寫到" }
    $ht = Here-Tab; $tk = if ($ht[0]) { Tab-Get (Tab-Dir $ht[0]) 'task' } else { '' }; $rp = Task-Repo
    $v = New-List; foreach ($x in @('exec', '--on', $m, '--timeout', '60', '--env', 'KIT_TASKS_HERE=1')) { $v.Add($x) }
    $ft = if ($ht[0]) { $ht[0] } else { ([string]$env:USERNAME) -replace '[^A-Za-z0-9._-]', '_' }   # no tab here (a script): its user, so the card says who wrote it, not 你
    if ($ft -and $ft -cnotmatch '^[.-]') { $v.Add('--env'); $v.Add("KIT_TAB=$me/$ft") }
    if ($ht[1]) { $v.Add('--env'); $v.Add("KIT_AGENT=$($ht[1])") }
    if ($tk) { $v.Add('--env'); $v.Add("KIT_TAB_TASK=$tk") }
    if ($rp) { $v.Add('--env'); $v.Add("KIT_REPO=$rp") }              # this folder's git repo: its channel worked out there
    $v.Add('--'); $v.Add('kit'); foreach ($x in @($a)) { $v.Add([string]$x) }
    $psi = New-Object Diagnostics.ProcessStartInfo; $psi.FileName = $hc[0].Source; $psi.Arguments = (@($v.ToArray() | ForEach-Object { Ctx-Arg $_ }) -join ' ')
    $psi.UseShellExecute = $false; $psi.CreateNoWindow = $true; $psi.RedirectStandardInput = $true; $psi.RedirectStandardOutput = $true; $psi.RedirectStandardError = $true
    $psi.StandardOutputEncoding = $Utf8; $psi.StandardErrorEncoding = $Utf8
    $o = ''; $e = ''; $r = -1
    try { $p = [Diagnostics.Process]::Start($psi); $p.StandardInput.Close(); $er = $p.StandardError.ReadToEndAsync(); $o = $p.StandardOutput.ReadToEnd(); $p.WaitForExit(); $e = $er.Result; $r = $p.ExitCode } catch { $e = "$_" }
    $o = $o.TrimEnd("`r", "`n")
    if ($r -eq 0 -or ($r -eq 1 -and $e -cmatch '(?m)^kit: ')) {        # it ran there (kit's own error: kit: ...)
        if ($e) { [Console]::Error.Write($e) }
        if ($r -eq 0) { return , @($o, $ht[0], $ht[1]) }
        if ($o) { [Console]::Out.WriteLine($o) }
        exit 1
    }
    $x = ($e -replace "`r?`n", ' '); if ($x.Length -gt 300) { $x = $x.Substring(0, 300) }
    Die-C unreachable ("連不到放任務卡的 ${m}（hc exec 結束碼 ${r}" + $(if ($x) { "：$x" }) + '）：這次沒寫到，這台也沒記')
}
function Task-On([string]$t) { if (Far-Tab $t) { $m = Office-Get 'machine'; if ($m) { return " --on $m" } }; '' }   # " --on <this machine>" for a tab on another machine (its kit task runs here then) (as unix/kit's task_on)
function Task-Make([string]$tx, [string]$ch) { # @(number, file, channel): a new task with its new line (CHANNEL: a valid name, else this folder's
    # git repo's, else none) (as unix/kit's task_make)
    if (-not $ch) { $ch = Task-Chan }                                 # the git repo of this folder, as a channel name
    try { Ensure-Dir $TaskDir } catch { }
    if (-not (Test-Path -LiteralPath $TaskDir -PathType Container)) { Die-C no-write "寫不進 $TaskDir" }
    $ids = @(Task-Ids); $n = if ($ids.Count -gt 0) { [long]$ids[0] + 1 } else { 1 }; $f = ''
    for ($k = 0; $k -lt 100; $k++, $n++) {                           # taken at the same time: the next one
        $f = Join-Path $TaskDir "$n.tsv"
        try { (New-Object IO.FileStream $f, ([IO.FileMode]::CreateNew), ([IO.FileAccess]::Write)).Dispose(); break } catch { $f = '' }
    }
    if (-not $f) { Die-C no-write "寫不進 $TaskDir" }
    $ht = Here-Tab
    Task-Add $f 'new' $tx $ch $ht[1] $ht[0]
    , @("$n", $f, $ch)
}
function Office-Boss { # @(name, valid): the supervisor's agent name, office.conf's boss= (default boss) (as unix/kit's office_boss)
    $b = ''; $f = Join-Path $KitConf 'office.conf'
    if (Test-Path -LiteralPath $f -PathType Leaf) {
        foreach ($l in [IO.File]::ReadAllText($f, $Utf8).Split("`n")) { if ($l.EndsWith("`r")) { $l = $l.Substring(0, $l.Length - 1) }; if ($l.StartsWith('boss=', [StringComparison]::Ordinal)) { $b = $l.Substring(5); break } }
    }
    if (-not $b) { $b = 'boss' }
    , @($b, (Valid-Name $b))
}
function Office-Dup([string]$ti, [string]$tb) { # the card opened with the same sentence, not done or done in the last 30 minutes (TB: said from
    # that tab too) -> its number, the newest (as unix/kit's office_dup)
    $now = [DateTimeOffset]::UtcNow.ToUnixTimeSeconds()
    foreach ($id in @(Task-Ids)) {
        $t = $false; $fr = -not $tb; $dn = 0L
        foreach ($l in [IO.File]::ReadAllLines((Join-Path $TaskDir "$id.tsv"), $Utf8)) {
            $e = $l.Split("`t"); if ($e.Count -lt 5 -or $e[0] -cnotmatch '^[0-9]+\z') { continue }
            $x6 = if ($e.Count -gt 5) { $e[5] } else { '' }
            if ($e[1] -ceq 'new') { $t = $e[4] -ceq $ti }
            elseif ($e[1] -ceq 'from' -and $e[3] -ceq $tb) { $fr = $true }
            elseif ($e[1] -ceq 'done' -or ($e[1] -ceq 'set' -and $x6 -ceq 'state' -and $e[4] -ceq 'done')) { $dn = [long]$e[0] }
            elseif ($e[1] -ceq 'set' -and $x6 -ceq 'state') { $dn = 0L }
        }
        if ($t -and $fr -and ($dn -eq 0 -or $now - $dn -lt 1800)) { return [string]$id }
    }
    ''
}
function Office-Cut([string]$s, [int]$m = 80) { # its first M (80) bytes, not cutting a character in two (as unix/kit's office_cut)
    $b = $Utf8.GetBytes($s); if ($b.Length -le $m) { return $s }
    $p = $m; while ($p -gt 0 -and ($b[$p] -band 0xC0) -eq 0x80) { $p-- }
    $Utf8.GetString($b, 0, $p)
}
# ---------- kit channel: a channel is a project, the repos it covers and its members (as unix/kit's; README: kit channel) ----------
function Chan-Conf { # @(name, repos, agents, lead) of each channel office.conf names, by name (a key twice: the first) (as unix/kit's chan_conf)
    $f = Join-Path $KitConf 'office.conf'; $v = New-Dict 'string'; $names = New-List
    if (Test-Path -LiteralPath $f -PathType Leaf) {
        foreach ($l in [IO.File]::ReadAllText($f, $Utf8).Split("`n")) { if ($l.EndsWith("`r")) { $l = $l.Substring(0, $l.Length - 1) }
            if ($l -cmatch '^channel\.([a-z0-9][a-z0-9-]*)\.(repos|agents|lead)=(.*)\z') { $k = "$($Matches[1]) $($Matches[2])"
                if (-not $v.ContainsKey($k)) { $v[$k] = $Matches[3]; if (-not $names.Contains($Matches[1])) { $names.Add($Matches[1]) } } } }
    }
    $n = [string[]]$names.ToArray(); [Array]::Sort($n, [StringComparer]::Ordinal)
    foreach ($x in $n) { , @($x, [string](Dict-Get $v "$x repos" ''), [string](Dict-Get $v "$x agents" ''), [string](Dict-Get $v "$x lead" '')) }
}
function Chan-Put([string]$n, [string]$rp, [string]$ag, [string]$ld) { # office.conf's channel.NAME lines (the other lines kept as they are; no LD: no lead= line) (as unix/kit's chan_put)
    $f = Join-Path $KitConf 'office.conf'; $p = "channel.$n."
    # shortcut: two kits changing channels at the same moment may lose one change; a lock if that ever matters
    $t = if (Test-Path -LiteralPath $f -PathType Leaf) { [IO.File]::ReadAllText($f, $Utf8) } else { '' }
    $ls = @(if ($t) { foreach ($l in $t.TrimEnd("`n").Split("`n")) { $c = $l.TrimEnd("`r"); if (-not ($c.StartsWith("${p}repos=", [StringComparison]::Ordinal) -or $c.StartsWith("${p}agents=", [StringComparison]::Ordinal) -or $c.StartsWith("${p}lead=", [StringComparison]::Ordinal))) { $l } } }) + @("${p}repos=$rp", "${p}agents=$ag") + @(if ($ld) { "${p}lead=$ld" })
    try { Ensure-Dir $KitConf; Write-Text $f (($ls -join "`n") + "`n") } catch { Die-C no-write "寫不進 $f" }
}
function Chan-List([string]$mode, [string]$who) { # each channel office.conf names or a task has (done ones too), by name; tasks: how many in
    # each state; WHO: only the channels it is a member of (an agent may be in several) (as unix/kit's chan_list)
    $cf = @{}; $all = New-List; $cnt = New-Dict 'int'; $sts = 'new', 'doing', 'review', 'verify', 'done'; $boss = (Office-Boss)[0]
    foreach ($c in @(Chan-Conf)) { $cf[$c[0]] = $c; $all.Add($c[0]) }
    foreach ($l in @(Task-Cards 'chan' @(Task-Ids))) { $x = ([string]$l).Split("`t"); if ($x[0]) { if (-not $all.Contains($x[0])) { $all.Add($x[0]) }; $k = "$($x[0]) $($x[1])"; $cnt[$k] = 1 + (Dict-Get $cnt $k 0) } }
    $n = [string[]]$all.ToArray(); [Array]::Sort($n, [StringComparer]::Ordinal)
    foreach ($c in $n) {
        $r = if ($cf.ContainsKey($c) -and $cf[$c][0] -ceq $c) { $cf[$c] } else { $null }
        $rp = @(if ($r) { $r[1].Split(',') | Where-Object { $_ } }); $ag = @(if ($r) { $r[2].Split(',') | Where-Object { $_ } })
        if ($who -and $ag -cnotcontains $who) { continue }
        $ld = if (-not $r) { '' } elseif ($r[3]) { $r[3].Split(',')[0] } else { $r[2].Split(',')[0] }; if (-not $ld) { $ld = $boss }   # (as Chan-Lead)
        if ($mode -ceq 'json') { '{"name": ' + (Json-S $c) + ', "repos": ' + (Json-Arr $rp) + ', "agents": ' + (Json-Arr $ag) + ', "configured": ' + $(if ($r) { 'true' } else { 'false' }) + ', "tasks": {' + (@(foreach ($s in $sts) { "`"$s`": $(Dict-Get $cnt "$c $s" 0)" }) -join ', ') + '}, "lead": ' + (Json-S $ld) + ', "lead_tab": ' + (Json-OrNull (Task-AgentTab $ld)) + '}' }   # lead_tab: the lead's tab, as kit finds it
        else {
            $t = @(foreach ($s in $sts) { $v = Dict-Get $cnt "$c $s" 0; if ($v) { "$s $v" } }) -join '、'
            '#' + $c + $(if ($r) { '　repo：' + $(if ($rp.Count) { $rp -join '、' } else { '（沒有）' }) + '　成員：' + $(if ($ag.Count) { $ag -join '、' } else { '（沒有）' }) } else { '（還沒設定）' }) + '　負責：' + $ld + '　任務：' + $(if ($t) { $t } else { '沒有' })
        }
    }
}
# A channel's talk: its own log, <notes>/channels/<name>.tsv, lines as a task's: say, reply (extra: the message's id), nudge, deliver
# (kit channel say: where the say went, agent and tab its to, text sent|queued|failed, extra the message's id; the newest counts) (as unix/kit's CHAN_AWK)
$script:ChanDir = Join-Path $NoteDir 'channels'
function Chan-Read([string]$c) { # @(messages @(time, kind, agent, tab, text, extra, for), answered ids, nudges by id, last nudge by id, deliveries by id @(to, tab, state)) of that channel's log (ids: strings)
    $f = Join-Path $ChanDir "$c.tsv"; $ms = New-List 'object'; $an = @{}; $nn = @{}; $nl = @{}; $dv = @{}
    if (Test-Path -LiteralPath $f -PathType Leaf) {
        foreach ($l in [IO.File]::ReadAllLines($f, $Utf8)) {
            $e = $l.Split("`t"); if ($e.Count -lt 5 -or $e[0] -cnotmatch '^[0-9]+\z') { continue }
            $x = if ($e.Count -gt 5) { $e[5] } else { '' }; $k = [long]0; [void][long]::TryParse($x, [ref]$k); $k = [string]$k
            if ($e[1] -ceq 'nudge') { $nn[$k] = 1 + $(if ($nn.ContainsKey($k)) { $nn[$k] } else { 0 }); $nl[$k] = [long]$e[0]; continue }
            if ($e[1] -ceq 'deliver') { $dv[$k] = @($e[2], $e[3], $e[4]); continue }
            if ($e[1] -cnotin 'say', 'reply') { continue }
            $ms.Add(@($e[0], $e[1], $e[2], $e[3], $e[4], $x, $(if ($e.Count -gt 6) { $e[6] } else { '' }))); if ($e[1] -ceq 'reply') { $an[$k] = $true }   # (7th: --for)
        }
    }
    , @($ms.ToArray(), $an, $nn, $nl, $dv)
}
function Chan-Send([string]$t, [string]$text, [string]$key) { # sent (it was idle: typed now), queued (busy: typed when its turn ends), failed (no such
    # tab, hc not there or did not take it) (as unix/kit's chan_send)
    if (-not (Has-Command 'hc')) { return 'failed' }
    $g = Hc-Get $t; if (-not $g.pid) { return 'failed' }                # (no pid: the tab is gone)
    if (-not (Tell-Send $t $text $key)) { return 'failed' }
    if ($g.status -cin 'working', 'busy') { 'queued' } else { 'sent' }
}
function Chan-By($m) { if ($m[2]) { $m[2] } else { $m[3] } }   # who said it: its agent, else its tab ('': you)
function Chan-Lead([string]$c) { # who answers in that channel: its lead=, else the first of its agents=, else the supervisor (as unix/kit's chan_lead)
    foreach ($x in @(Chan-Conf)) { if ($x[0] -ceq $c) { $l = $(if ($x[3]) { $x[3] } else { $x[2] }).Split(',')[0]; if ($l) { return $l } } }
    (Office-Boss)[0]
}
function Chan-Msg([string]$c, [string]$id) { # @(time, kind, agent, tab, text, extra) of that message (not there: not_found) (as unix/kit's chan_msg)
    if ($id -cnotmatch '^[0-9]+\z') { Die-C usage "訊息編號只能是數字：$id" }
    $ms = (Chan-Read $c)[0]
    if ($id.Length -gt 9 -or [long]$id -lt 1 -or [long]$id -gt $ms.Count) { Die-C not_found "頻道 #$c 沒有訊息 #$id（打 kit channel show $c 看有哪些）" }
    , $ms[[long]$id - 1]
}
function Chan-Reply([string]$c, [string]$id, [string]$tx, $m) { # @(its id, tab, sent): a reply line to message ID (M: Chan-Msg's), its asker told over hc (as unix/kit's chan_reply)
    Ensure-Dir $ChanDir; $ht = Here-Tab; Task-Add (Join-Path $ChanDir "$c.tsv") 'reply' $tx $id $ht[1] $ht[0]
    $n = (Chan-Read $c)[0].Count; $t = if ($m[3]) { $m[3] } else { Task-AgentTab $m[2] }; $ok = $false
    if ($t -ceq $ht[0]) { $t = '' }
    if ($t) {
        $w = if ($ht[1]) { $ht[1] } elseif ($ht[0]) { $ht[0] } else { '使用者' }
        if ((Has-Command 'hc') -and (Tell-Send $t "[#$c] $w 回你的 #${id}：$tx" "chan:${c}:$n")) { $ok = $true } else { Warn "沒送到 ${t}（回答已經記在 #$c 了）" }
    }
    , @($n, $t, $ok)
}
function Cmd-Channel($rest) { # kit channel list|set|join|leave|say|reply|show ... (as unix/kit's cmd_channel)
    $use = '用法：kit channel list [--agent agent] [--json] | kit channel set <頻道> [--repo repo]... [--agent agent]... [--lead agent] [--json] | kit channel join|leave <頻道> --agent agent... [--json] | kit channel say <頻道> "一句話" [--file 路徑]... [--for 格子] [--json] | kit channel reply <頻道> <訊息編號> "回答" [--json] | kit channel show <頻道> [--limit 則數] [--json]'
    $rest = @($rest | Where-Object { $null -ne $_ }); $sub = if ($rest.Count -gt 0) { [string]$rest[0] } else { '' }
    $rest = @(if ($rest.Count -gt 1) { $rest[1..($rest.Count - 1)] })
    $json = $false; foreach ($a in $rest) { if ([string]$a -ceq '--') { break }; if ([string]$a -ceq '--json') { $json = $true; $script:JsonOut = $true; break } }
    if (-not $env:KIT_TASKS_HERE -and (Office-Get 'tasks')) {          # the channels live with the cards: kit channel there
        $r = Task-Far (@('channel', $sub) + $rest); if ($r[0]) { [Console]::Out.WriteLine($r[0]) }
        return
    }
    $pos = New-List; $rp = New-List; $ag = New-List; $who = ''; $ld = ''; $lg = $false; $ra = $false; $dd = $false; $lim = 50; $fl = New-List; $fo = ''
    for ($i = 0; $i -lt $rest.Count; $i++) {
        $a = [string]$rest[$i]; $sa = "${sub}:$a"; $v = if ($i + 1 -lt $rest.Count) { [string]$rest[$i + 1] } else { '' }
        if (-not $dd) {
            if ($a -ceq '--json') { continue }
            if ($sa -cin 'say:--', 'reply:--') { $dd = $true; continue }   # after --: words (they may start with -)
            if ($sa -ceq 'say:--file') {
                if (-not $v -or -not (Test-Path -LiteralPath $v -PathType Leaf)) { Die-C not_found "沒有這個檔（或讀不了）：$v" }
                if ($v -match "[`t`n`r\x1f]") { Die-C usage "檔名不能有 tab、換行：$v" }
                $i++; $fl.Add($(if ([IO.Path]::IsPathRooted($v)) { $v } else { [IO.Path]::Combine((Get-Location).ProviderPath, $v) })); continue
            }
            if ($sa -ceq 'say:--for') {                                   # passed on for another tab: who said it
                if ($i + 1 -ge $rest.Count -or -not ((Task-Who $v) -or ($v -cmatch '^([A-Za-z0-9_][A-Za-z0-9._-]*)?\z' -and $v.Length -le 64))) { Die-C usage "--for 只能是格子、機器/格子或 agent 名稱：$v" }; $i++; $fo = $v; continue
            }
            if ($sa -ceq 'set:--repo') { if (-not (Valid-Name $v)) { Die-C usage "repo 名稱只能有小寫英文字母、數字、-（git repo 資料夾的名字）：$v" }; $i++; if (-not $rp.Contains($v)) { $rp.Add($v) }; $ra = $true; continue }
            if ($sa -ceq 'set:--lead') { if (-not (Task-Who $v)) { Die-C usage "agent 只能是 agent 名稱、格子或 機器/格子：$v" }; $i++; $ld = $v; $lg = $true; continue }
            if ($sa -ceq 'show:--limit') { if ($v -cnotmatch '^[0-9]+\z') { Die-C usage "--limit 只能是數字：$v" }; if ($v.Length -gt 6) { Die-C usage "--limit 太大：$v" }; $i++; $lim = [int]$v; continue }
            if ($sa -cin 'list:--agent', 'set:--agent', 'join:--agent', 'leave:--agent') {
                if (-not (Task-Who $v)) { Die-C usage "agent 只能是 agent 名稱、格子或 機器/格子：$v" }; $i++
                if ($sub -ceq 'list') { $who = $v } else { if (-not $ag.Contains($v)) { $ag.Add($v) }; $ra = $true }; continue   # (list: the last one)
            }
            if ($a.StartsWith('-')) { Die-C usage $use }
        }
        $pos.Add($a)
    }
    $p = $pos.ToArray(); $np = $p.Count; $nm = if ($np) { $p[0] } else { '' }
    if ($sub -ceq 'list') {
        if ($np -ne 0) { Die-C usage $use }
        $out = @(Chan-List $(if ($json) { 'json' } else { 'line' }) $who)
        if ($json) { Out-Json ('{"channels": [' + ($out -join ', ') + ']}') } elseif ($out.Count -gt 0) { foreach ($l in $out) { Say $l } } else { Say '（沒有頻道）' }
        return
    }
    if ($sub -cnotin 'set', 'join', 'leave', 'say', 'reply', 'show') { Die-C usage $use }
    if ($np -lt $(switch ($sub) { 'say' { 2 } 'reply' { 3 } default { 1 } }) -or ($sub -cnotin 'say', 'reply' -and $np -ne 1)) { Die-C usage $use }
    if (-not (Valid-Name $nm)) { Die-C usage "頻道名稱只能有小寫英文字母、數字、-：$nm" }
    if ($sub -ceq 'say') {                                               # a question in the channel: kept, then to the one who answers
        $tx = Task-Text ($p[1..($np - 1)] -join ' ') $use $TaskMax; $cl = Chan-Lead $nm
        Ensure-Dir $ChanDir; $ht = Here-Tab; Task-Add (Join-Path $ChanDir "$nm.tsv") 'say' $tx (($fl.ToArray() -join [char]31) + $(if ($fo) { "`t$fo" })) $ht[1] $ht[0]   # (--for: a 7th field)
        $id = (Chan-Read $nm)[0].Count; $ok = $false; $lt = ''; $x = 'failed'   # x: the lead's delivery
        $to = New-List; $to.Add($cl)                                     # the lead; with --file the members too
        if ($fl.Count) { foreach ($c in @(Chan-Conf)) { if ($c[0] -ceq $nm) { foreach ($v in $c[2].Split(',')) { if ($v -and -not $to.Contains($v)) { $to.Add($v) } } } } }
        foreach ($a in $to) {
            $t = Task-AgentTab $a
            if (-not $t) { if ($a -ceq $cl) { Warn "負責 #${nm} 的 ${cl} 沒有格子：記下了，沒送（kit tab bind，或 kit channel set ${nm} --lead …）" } else { Warn "#${nm} 的 ${a} 沒有格子：沒送" }; continue }
            if ($a -ceq $cl) { $lt = $t }
            if ($t -ceq $ht[0]) { continue }                             # not to itself
            $w = @(foreach ($f in $fl) {                                 # each file over hc put; the sentence says where it landed there
                $pp = ''; if (Has-Command 'hc') { try { $pp = [string]((@(& hc put $t $f 2>$null) -join "`n") | ConvertFrom-Json).path } catch { $pp = '' } }
                if ($pp) { $pp } else { Warn "沒把 $(Split-Path -Leaf $f) 送到 ${t}（hc put）" } })
            $cs = Chan-Send $t ("[#${nm}] " + $(if ($ht[1]) { $ht[1] } elseif ($ht[0]) { $ht[0] } else { '使用者' }) + $(if ($fo) { "（代 ${fo}）" }) + " 問：${tx}" + $(if ($w.Count) { '（附檔：' + ($w -join '、') + '）' }) + "（回：kit channel reply ${nm} ${id} '…'）") "chan:${nm}:$id"
            if ($cs -cne 'failed') { if ($a -ceq $cl) { $ok = $true } } else { Warn "沒送到 ${t}（已經記在 #${nm} 了）" }
            if ($a -ceq $cl) { $x = $cs }
        }
        $ag = $cl; $t = $lt; $cf = Join-Path $ChanDir "$nm.tsv"; Task-Add $cf 'deliver' $x $id $cl $lt   # where it went (kept: show --json's delivered)
        $ob = Office-Boss
        if ($x -ceq 'failed' -and -not ($ht[1] + $ht[0]) -and $ob[1] -and $ob[0] -cne $cl) {   # yours and the lead did not get it: to the supervisor now, not at the patrol
            $ag = $ob[0]; $t = Task-AgentTab $ob[0]
            $x = if ($t) { Chan-Send $t "[#${nm}] 站長問：${tx}（負責的 ${cl} 沒收到，請你回或轉給人；回：kit channel reply ${nm} ${id} '…'）" "chan:${nm}:$id" } else { 'failed' }
            Task-Add $cf 'deliver' $x $id $ob[0] $t
        }
        if ($json) { Out-Json ('{"channel": ' + (Json-S $nm) + ', "id": ' + $id + ', "lead": ' + (Json-S $cl) + ', "sent": ' + $(if ($ok) { 'true' } else { 'false' }) + ', "delivered": {"to": ' + (Json-S $ag) + ', "tab": ' + (Json-OrNull $t) + ', "state": "' + $x + '"}}') }
        else { Say ("記在 #${nm}（訊息 #${id}），負責的是 ${cl}" + $(if ($ok) { "，送到了（${lt}" + $(if ($x -ceq 'queued') { '，對方在忙，排隊中' }) + '）' } else { '，沒送到' }) + $(if ($ag -cne $cl) { if ($x -ceq 'failed') { "，也沒送到主管 $ag" } else { "，改送主管 ${ag}（${t}）" } })) }
        return
    }
    if ($sub -ceq 'reply') {
        $tx = Task-Text ($p[2..($np - 1)] -join ' ') $use $TaskMax; $m = Chan-Msg $nm $p[1]; $id = [string][long]$p[1]
        $r = Chan-Reply $nm $id $tx $m
        if ($json) { Out-Json ('{"channel": ' + (Json-S $nm) + ', "id": ' + $r[0] + ', "reply_to": ' + $id + ', "tab": ' + (Json-OrNull $r[1]) + ', "sent": ' + $(if ($r[2]) { 'true' } else { 'false' }) + '}') }
        else { Say ("回了 #${nm} 的 #${id}（訊息 #$($r[0])）" + $(if ($r[1]) { if ($r[2]) { "，告訴了 $($r[1])" } else { '，沒送到' } })) }
        return
    }
    if ($sub -ceq 'show') {
        $cl = Chan-Lead $nm; $cr = Chan-Read $nm; $ms = $cr[0]; $an = $cr[1]; $dv = $cr[4]; $out = New-List
        for ($i = [math]::Max(0, $ms.Count - $lim); $i -lt $ms.Count; $i++) {
            $m = $ms[$i]; $k = [string]($i + 1); $by = Chan-By $m; $rt = ''; if ($m[1] -ceq 'reply') { $z = [long]0; [void][long]::TryParse($m[5], [ref]$z); $rt = [string]$z }
            $fs = @(if ($m[1] -ceq 'say' -and $m[5]) { $m[5].Split([char]31) })   # a say line: its files (its extra: their paths, US between)
            if ($json) { $out.Add('{"id": ' + $k + ', "from": ' + (Json-OrNull $by) + ', "at": ' + $m[0] + '000, "text": ' + (Json-S $m[4]) + ', "reply_to": ' + $(if ($rt) { $rt } else { 'null' }) + ', "answered": ' + $(if ($an.ContainsKey($k)) { 'true' } else { 'false' }) + ', "files": [' + (@(foreach ($f in $fs) { '{"name": ' + (Json-S ($f -replace '.*[/\\]', '')) + ', "path": ' + (Json-S $f) + '}' }) -join ', ') + '], "delivered": ' + $(if (-not $dv.ContainsKey($k)) { 'null' } else { '{"to": ' + (Json-OrNull $dv[$k][0]) + ', "tab": ' + (Json-OrNull $dv[$k][1]) + ', "state": ' + (Json-S $(if ($an.ContainsKey($k)) { 'answered' } else { $dv[$k][2] })) + '}' }) + ', "for": ' + (Json-OrNull $m[6]) + '}') }
            else { $out.Add('#' + $k + ' ' + $(if ($by) { $by } else { '你' }) + $(if ($m[6]) { "（代 $($m[6])）" }) + '（' + (Note-Ago $m[0]) + $(if ($rt) { "，回 #$($m[5])" } elseif (-not $an.ContainsKey($k)) { '，還沒回' }) + '）：' + $m[4] + $(if ($fs.Count) { '（附檔：' + (@($fs | ForEach-Object { $_ -replace '.*[/\\]', '' }) -join '、') + '）' })) }
        }
        if ($json) { Out-Json ('{"channel": ' + (Json-S $nm) + ', "lead": ' + (Json-S $cl) + ', "lead_tab": ' + (Json-OrNull (Task-AgentTab $cl)) + ', "messages": [' + ($out.ToArray() -join ', ') + ']}') }
        else { Say "#${nm}　負責：${cl}"; if ($out.Count) { foreach ($l in $out) { Say $l } } else { Say '（還沒有人說話）' } }
        return
    }
    if ($sub -cne 'set' -and $ag.Count -eq 0) { Die-C usage $use }
    $x = $null; foreach ($c in @(Chan-Conf)) { if ($c[0] -ceq $nm) { $x = $c } }   # not set yet: $null
    $cur = New-List; if ($x) { foreach ($v in $x[2].Split(',')) { if ($v -and -not $cur.Contains($v)) { $cur.Add($v) } } }
    if (-not $lg -and $x) { $ld = $x[3] }                               # (the lead: kept unless --lead)
    $rps = @($rp)
    if ($sub -ceq 'set') { if ($ra -or -not $lg) { $cur = $ag } elseif ($x) { $rps = @($x[1].Split(',') | Where-Object { $_ }) } }   # (only --lead: the rest kept)
    elseif ($sub -ceq 'join') { $rps = @(if ($x) { $x[1].Split(',') | Where-Object { $_ } }); foreach ($v in $ag) { if (-not $cur.Contains($v)) { $cur.Add($v) } } }
    else { if (-not $x) { Die-C not_found "沒有頻道 #${nm}（打 kit channel list 看有哪些）" }; $rps = @($x[1].Split(',') | Where-Object { $_ }); foreach ($v in $ag) { [void]$cur.Remove($v) } }
    Chan-Put $nm ($rps -join ',') (@($cur) -join ',') $ld
    if ($json) { foreach ($l in @(Chan-List 'json' '')) { if (([string]$l).StartsWith("{`"name`": `"$nm`",", [StringComparison]::Ordinal)) { Out-Json $l } }; return }   # (as kit channel list --json has it)
    Say ("頻道 #${nm}：repo " + $(if ($rps.Count) { $rps -join '、' } else { '（沒有）' }) + '；成員 ' + $(if ($cur.Count) { @($cur) -join '、' } else { '（沒有）' }))
}
$script:OfficeReportMax = 16000   # bytes: kit office report
# ---------- kit office metrics: does the office keep its rules (a card for each thing), day by day (as unix/kit's; README: kit office metrics) ----------
$script:Metrics = @('commit', 'send', 'split', 'flow', 'wait', 'ci')
function Metric-Label([string]$m) { switch -CaseSensitive ($m) { 'commit' { 'commit 有寫 Task' } 'send' { 'hc send 自己標卡' } 'split' { '接卡後有講分工' } 'flow' { '開著的卡沒卡住' } 'wait' { '說在等的行動有 --wait' } 'ci' { 'CI 紅後卡上有討論' } } }
function Metric-Target([string]$m) { # kit.yaml's targets: METRIC: N (the first source that has one; 1 to 100), else 90 (as unix/kit's metric_target)
    $v = ''; foreach ($d in @(Src-Dirs)) { $v = [string](YGet (Join-Path $d 'kit.yaml') "targets.$m"); if ($v) { break } }
    if ($v -cmatch '^([1-9][0-9]?|100)\z') { [long]$v } else { [long]90 }
}
function Metric-Day { , @((Get-Date).AddDays(-1).ToString('yyyy-MM-dd'), [long][DateTimeOffset]::new((Get-Date).Date).ToUnixTimeSeconds()) }   # @(yesterday, today's midnight in Unix seconds) (this machine's day)
function Send-Log([string]$tb, [string]$r) { # this tab's hc message in $KitConf/office-sends.tsv (kit office metrics), the newest 4000 kept (as unix/kit's send_log)
    if (-not $tb) { return }; $f = Join-Path $KitConf 'office-sends.tsv'
    try { [IO.File]::AppendAllText($f, "$([DateTimeOffset]::UtcNow.ToUnixTimeSeconds())`t$tb`t$r`n", $Utf8)
        $l = [IO.File]::ReadAllLines($f, $Utf8); if ($l.Count -gt 5000) { [IO.File]::WriteAllText($f, ($l[($l.Count - 4000)..($l.Count - 1)] -join "`n") + "`n", $Utf8) } } catch { }
}
function Metric-Raw { # this machine's part of yesterday: "commit TAB sha TAB 1|0 TAB tab" each commit in the channel repos here, "send TAB tab TAB own TAB auto TAB deny" each tab (as unix/kit's metric_raw)
    $md = Metric-Day; $t = (Get-Date).ToString('yyyy-MM-dd'); $s = New-Dict 'int'
    foreach ($x in @(Commit-Repos)) {
        $o = (@(Git-Q -C $x[1] log --all --no-merges "--since=$($md[0]) 00:00" "--until=$t 00:00" '--format=%x01%H%n%B') -join "`n")
        foreach ($c in $o.Split([char]1)) { if (-not $c.Trim()) { continue }; $Cl = $c.Split("`n"); if ($s.ContainsKey($Cl[0])) { continue }; $s[$Cl[0]] = 1; $k = 0; $g = ''
            for ($i = 1; $i -lt $Cl.Count; $i++) { if ($Cl[$i] -cmatch '^Task:[ \t]*#?[0-9]+[ \t\r]*\z') { $k = 1 } elseif ($Cl[$i] -cmatch '^Herdr:[ \t]*([^ \t].*)\z') { $g = $Matches[1].TrimEnd(' ', "`t", "`r") } }
            "commit`t$($Cl[0])`t$k`t$g" }
    }
    $f = Join-Path $KitConf 'office-sends.tsv'; $o = New-List; $n = New-Dict 'long'
    if (Test-Path -LiteralPath $f -PathType Leaf) { foreach ($l in [IO.File]::ReadAllLines($f, $Utf8)) { $e = $l.Split("`t"); if ($e.Count -lt 3 -or $e[0] -cnotmatch '^[0-9]{1,12}\z' -or -not $e[1]) { continue }
        if ([long]$e[0] -lt $md[1] - 86400 -or [long]$e[0] -ge $md[1]) { continue }
        if (-not $o.Contains($e[1])) { $o.Add($e[1]); foreach ($r in 'own', 'auto', 'deny') { $n["$($e[1])`t$r"] = 0 } }
        if ($e[2] -cin 'own', 'auto', 'deny') { $k = "$($e[1])`t$($e[2])"; $n[$k] = $n[$k] + 1 } } }
    foreach ($x in $o) { "send`t$x`t$($n["$x`town"])`t$($n["$x`tauto"])`t$($n["$x`tdeny"])" }
}
function Metric-Items([string]$m, [string]$p, $lines) { # Metric-Raw's lines (another machine's: checked, not trusted) as Metric-Rows' items (as unix/kit's metric_items)
    foreach ($l in $lines) { $e = ([string]$l).Split("`t")
        if ($e[0] -ceq 'commit' -and $e.Count -eq 4 -and $e[1] -cmatch '^([0-9a-f]{40}|[0-9a-f]{64})\z' -and $e[2] -cmatch '^[01]\z' -and $e[3].Length -le 80 -and $e[3] -cmatch '^[A-Za-z0-9._/-]*\z') { "commit@$m`t$($e[2])`t1`t$($e[3])"; "commit`t$($e[2])`t1`t$($e[3])`t$($e[1])" }
        elseif ($e[0] -ceq 'send' -and $e.Count -eq 5 -and $e[1].Length -le 64 -and $e[1] -cmatch '^[A-Za-z0-9._-]+\z' -and $e[2] -cmatch '^[0-9]{0,6}\z' -and $e[3] -cmatch '^[0-9]{0,6}\z' -and $e[4] -cmatch '^[0-9]{0,6}\z') {
            $y = [long]('0' + $e[2]); $a = $y + [long]('0' + $e[3]) + [long]('0' + $e[4]); "send@$m`t$y`t$a`t$p$($e[1])"; "send`t$y`t$a`t$p$($e[1])" }
    }
}
function Metric-Lead([string]$s) { if ($s -match '^[0-9]+') { [long]$Matches[0] } else { [long]0 } }   # awk's s + 0
function Metric-Cards { # the cards' part: "metric TAB yes TAB 1 TAB who" (as unix/kit's metric_cards)
    $md = Metric-Day; $a = $md[1] - 86400; $b = $md[1]
    $st = ',' + ((@(Task-Cards 'patrol' @(Task-Ids) $false 0 '' '' 7200 @('', '', '') @('', '', (',' + (Event-Kinds)))) | ForEach-Object { , ([string]$_).Split([char]31) } | Where-Object { $_[0] -and $_[1] -cnotin 'timeup', 'unwired', 'splitx', 'assigned', 'repeat', 'held' } | ForEach-Object { "$($_[0])," }) -join '')
    foreach ($id in @(Task-Ids)) {
        $Ln = @(foreach ($l in [IO.File]::ReadAllLines((Join-Path $TaskDir "$id.tsv"), $Utf8)) { $e = $l.Split("`t"); if ($e.Count -ge 5 -and $e[0] -cmatch '^[0-9]+\z') { if ($e.Count -lt 6) { $e += '' }; , $e } })
        if ($Ln.Count -eq 0) { continue }
        $lt = -1; for ($j = 0; $j -lt $Ln.Count; $j++) { $e = $Ln[$j]; $k = $e[1]   # the last line someone talked on the card
            if (($k -cin 'reply', 'fyi', 'act' -or ($k -ceq 'meet' -and $e[4] -cne '分工') -or ($k -ceq 'meetend' -and $e[4] -cne '沒人回，照原計畫')) -and ($e[2] + $e[3]) -and -not $e[4].StartsWith('巡邏：', [StringComparison]::Ordinal)) { $lt = $j } }
        $dn = $false; $Ac = New-List 'int'; $Ad = New-Dict 'int'; $Wt = New-Dict 'int'; $Sp = New-Dict 'int'
        for ($i = 0; $i -lt $Ln.Count; $i++) { $e = $Ln[$i]; $k = $e[1]
            if ($k -ceq 'done') { $dn = $true } elseif ($k -ceq 'set' -and $e[5] -ceq 'state') { $dn = $e[4] -ceq 'done' }
            elseif ($k -ceq 'act') { $Ac.Add($i) } elseif ($k -ceq 'actdone') { $Ad["$(Metric-Lead $e[5])"] = 1 }
            elseif ($k -ceq 'wait' -and $e[5].Contains('|')) { $Wt["$(Metric-Lead $e[5].Substring(0, $e[5].IndexOf('|')))"] = 1 }
            if ([long]$e[0] -lt $a -or [long]$e[0] -ge $b) { continue }
            $y = if ($lt -gt $i) { 1 } else { 0 }
            if (($k -ceq 'take' -and ($e[2] + $e[3])) -or ($k -ceq 'new' -and $e[3])) { $w = if ($e[3]) { $e[3] } else { $e[2] }; if (-not $Sp.ContainsKey($w)) { $Sp[$w] = 1; "split`t$y`t1`t$w" } }
            elseif (($k -ceq 'notice' -and $e[4].StartsWith('事件：ci ', [StringComparison]::Ordinal) -and $e[4].Contains(' 紅')) -or ($k -ceq 'set' -and $e[5] -ceq 'event' -and $e[4].StartsWith('ci:', [StringComparison]::Ordinal))) { "ci`t$y`t1`t#$id" }
        }
        if ($dn) { continue }
        "flow`t$(if ($st.Contains(",$id,")) { 0 } else { 1 })`t1`t#$id"
        for ($j = 1; $j -le $Ac.Count; $j++) { $e = $Ln[$Ac[$j - 1]]; if ($Ad.ContainsKey("$j")) { continue }
            $hw = $Wt.ContainsKey("$j")
            if ($hw -or $e[4].Contains('等') -or $e[4].ToLowerInvariant().Contains('wait')) { $p = $e[5].IndexOf('|'); $w = if ($p -ge 0) { $e[5].Substring($p + 1) } else { '' }; if (-not $w) { $w = if ($e[3]) { $e[3] } else { $e[2] } }
                "wait`t$(if ($hw) { 1 } else { 0 })`t1`t$w" } }
    }
}
function Metric-Rows([string]$y, $items) { # items "metric TAB yes TAB all TAB who [TAB sha: counted once]" ("metric TAB -": not reached) as the lines of the day (as unix/kit's metric_rows)
    $o = New-List; $Rr = New-Dict 'string'; $s = New-Dict 'int'; $Ny = New-Dict 'long'; $Dn = New-Dict 'long'; $Lw = New-Dict 'object'; $Mc = New-Dict 'long'
    foreach ($x in $items) { $e = ([string]$x).Split("`t"); $m = $e[0]
        if (-not $Rr.ContainsKey($m)) { $o.Add($m); $Rr[$m] = ''; $Ny[$m] = 0; $Dn[$m] = 0; $Lw[$m] = New-List }
        if ($e[1] -ceq '-') { $Rr[$m] = '-'; continue }
        if ($e.Count -ge 5 -and $e[4]) { $k = "$m`t$($e[4])"; if ($s.ContainsKey($k)) { continue }; $s[$k] = 1 }
        $n1 = [long]$e[1]; $n2 = [long]$e[2]; $Ny[$m] += $n1; $Dn[$m] += $n2
        if ($n2 -gt $n1 -and $e[3]) { $k = "$m`t$($e[3])"; if (-not $Mc.ContainsKey($k)) { $Lw[$m].Add($e[3]); $Mc[$k] = 0 }; $Mc[$k] += $n2 - $n1 }
    }
    foreach ($m in $o) {
        if ($Rr[$m] -ceq '-') { "$y`t$m`t-`t-`t-`t沒量到"; continue }
        $Wl = New-List; foreach ($x in $Lw[$m]) { $Wl.Add($x) }; $w = New-List
        for ($k = 1; $k -le 5 -and $k -le $Lw[$m].Count; $k++) { $x = -1; for ($j = 0; $j -lt $Wl.Count; $j++) { if ($Wl[$j] -and ($x -lt 0 -or $Mc["$m`t$($Wl[$j])"] -gt $Mc["$m`t$($Wl[$x])"])) { $x = $j } }
            $w.Add("$($Wl[$x])×$($Mc["$m`t$($Wl[$x])"])"); $Wl[$x] = '' }
        "$y`t$m`t$($Ny[$m])`t$($Dn[$m])`t$(if ($Dn[$m]) { [long][Math]::Floor($Ny[$m] * 100 / $Dn[$m]) } else { '-' })`t$($w.ToArray() -join ',')"
    }
}
function Metrics-Take { # (the cards' machine, once a day) yesterday's numbers into $KitConf/office-metrics.tsv, then Metric-Mend (as unix/kit's metrics_take)
    $f = Join-Path $KitConf 'office-metrics.tsv'
    if ((Office-Get 'tasks') -or @(Task-Ids).Count -eq 0) { return }   # (no cards: no office)
    $md = Metric-Day
    if ((Test-Path -LiteralPath $f -PathType Leaf) -and @([IO.File]::ReadAllLines($f, $Utf8) | Where-Object { $_.Split("`t")[0] -ceq $md[0] }).Count) { return }
    $lk = "$f.lock"
    if ((Test-Path -LiteralPath $lk -PathType Container) -and ([DateTime]::UtcNow - [IO.Directory]::GetLastWriteTimeUtc($lk)).TotalMinutes -gt 10) { try { [IO.Directory]::Delete($lk) } catch { } }   # (left by a kit that died)
    if (Test-Path -LiteralPath $lk) { return }                       # another kit measures it now
    try { [void][IO.Directory]::CreateDirectory($lk) } catch { return }   # shortcut: two kits in the same moment may both measure (one more line each); mkdir's own refusal if that ever matters
    try { $rows = Metric-Take1 } finally { try { [IO.Directory]::Delete($lk) } catch { } }
    try { [IO.File]::AppendAllText($f, ($rows -join "`n") + "`n", $Utf8) } catch { Warn "寫不進 $f" }
    Metric-Mend
}
function Metric-Take1 { # Metrics-Take's lines of yesterday
    $md = Metric-Day; $me = This-Machine; $it = New-List
    foreach ($m in $script:Metrics) { $it.Add("$m`t0`t0`t") }
    $it.Add("commit@$me`t0`t0`t"); $it.Add("send@$me`t0`t0`t"); foreach ($x in @(Metric-Items $me '' @(Metric-Raw))) { $it.Add($x) }
    $ms = New-List; foreach ($c in @(Chan-Conf)) { foreach ($g in $c[2].Split(',')) { if ($g -cmatch '^([A-Za-z0-9._-]+)/' -and -not $ms.Contains($Matches[1])) { $ms.Add($Matches[1]) } } }
    $ma = $ms.ToArray(); [Array]::Sort($ma, [StringComparer]::Ordinal)
    $hc = @(Get-Command hc -CommandType Application -ErrorAction SilentlyContinue)
    foreach ($m in $ma) {
        if ($m -ceq $me) { continue }
        $o = $null
        if ($hc.Count) {
            $psi = New-Object Diagnostics.ProcessStartInfo; $psi.FileName = $hc[0].Source; $psi.Arguments = (@('exec', '--on', $m, '--timeout', '30', '--', 'kit', 'office', 'metrics', '--raw') | ForEach-Object { Ctx-Arg $_ }) -join ' '
            $psi.UseShellExecute = $false; $psi.CreateNoWindow = $true; $psi.RedirectStandardInput = $true; $psi.RedirectStandardOutput = $true; $psi.RedirectStandardError = $true; $psi.StandardOutputEncoding = $Utf8
            try { $p = [Diagnostics.Process]::Start($psi); $p.StandardInput.Close(); $er = $p.StandardError.ReadToEndAsync(); $x = $p.StandardOutput.ReadToEnd(); $p.WaitForExit(); [void]$er.Result; if ($p.ExitCode -eq 0) { $o = $x } } catch { }
        }
        if ($null -ne $o) { $it.Add("commit@$m`t0`t0`t"); $it.Add("send@$m`t0`t0`t"); foreach ($x in @(Metric-Items $m "$m/" @($o.Replace("`r", '').Split("`n")))) { $it.Add($x) } }
        else { $it.Add("commit@$m`t-"); $it.Add("send@$m`t-") }
    }
    foreach ($x in @(Metric-Cards)) { $it.Add($x) }
    , @(Metric-Rows $md[0] $it.ToArray())
}
function Metric-Mend { # under target the last 2 days measured: an action on office.conf's improve_task= card (for improve_agent=), when none
    # for that metric is open there; at target the last 3 days measured (not the one before): a notice 達標 on it (as unix/kit's metric_mend)
    $f = Join-Path $KitConf 'office-metrics.tsv'
    $n = Office-Get 'improve_task'; if ($n -cnotmatch '^[0-9]{1,9}\z') { return }; $n = [string][long]$n
    $tf = Join-Path $TaskDir "$n.tsv"; if (-not (Test-Path -LiteralPath $tf -PathType Leaf) -or (Get-Item -LiteralPath $tf).Length -eq 0) { Warn "office.conf 的 improve_task=${n}：沒有這張卡，改善的行動沒加"; return }
    $ag = Office-Get 'improve_agent'; $i = 0
    $rs = @(if (Test-Path -LiteralPath $f -PathType Leaf) { foreach ($l in [IO.File]::ReadAllLines($f, $Utf8)) { $e = $l.Split("`t"); if ($e.Count -lt 6) { $e += @('') * (6 - $e.Count) }; $i++; [pscustomobject]@{ d = $e[0]; i = $i; e = $e } } })
    $rows = @($rs | Sort-Object { $_.d }, { $_.i } | ForEach-Object { , $_.e })   # by day (kept in order within one)
    foreach ($m in $script:Metrics) {
        $t = Metric-Target $m; $l = Metric-Label $m; $Pc = New-List 'long'; $Wh = New-List
        foreach ($e in $rows) { if ($e[1] -ceq $m -and $e[3] -cmatch '^[0-9]+\z' -and [long]$e[3] -gt 0) { $Pc.Add((Metric-Lead $e[4])); $Wh.Add($e[5]) } }
        $k = $Pc.Count
        if ($k -ge 2 -and $Pc[$k - 1] -lt $t -and $Pc[$k - 2] -lt $t) {
            $op = New-Dict 'int'; $c = 0
            foreach ($x in [IO.File]::ReadAllLines($tf, $Utf8)) { $e = $x.Split("`t"); if ($e.Count -lt 2) { continue }
                if ($e[1] -ceq 'act') { $c++; if ($e.Count -ge 5 -and $e[4].StartsWith("$l 只有 ", [StringComparison]::Ordinal)) { $op["$c"] = 1 } } elseif ($e[1] -ceq 'actdone' -and $e.Count -ge 6) { [void]$op.Remove("$(Metric-Lead $e[5])") } }
            if ($op.Count) { continue }                                  # (one open already)
            $w = if ($Wh[$k - 1]) { $Wh[$k - 1].Replace(',', '、') } else { '沒分到格' }
            $q = $script:Quiet; $dt = $script:DieThrow; $script:Quiet = $true; $script:DieThrow = $true
            try { [void](Cmd-Task (@('act', $n, "$l 只有 $($Pc[$k - 1])%（目標 $t%），主要是 ${w}：補機制") + @(if ($ag) { '--agent', $ag }))) } catch { Warn "任務 #${n} 加不了改善的行動（${l}）" }
            finally { $script:Quiet = $q; $script:DieThrow = $dt }
        } elseif ($k -ge 3 -and $Pc[$k - 1] -ge $t -and $Pc[$k - 2] -ge $t -and $Pc[$k - 3] -ge $t -and ($k -eq 3 -or $Pc[$k - 4] -lt $t)) {
            $ht = Here-Tab; Task-Add $tf 'notice' "達標：$l 連 3 天到目標（$($Pc[$k - 1])%，目標 $t%）" '' $ht[1] $ht[0]
        }
    }
}
function Metrics-Show([string]$mode, [int]$days) { # text|json|line: office-metrics.tsv for people, as JSON, or the morning report's line (yesterday's) (as unix/kit's metrics_show)
    $f = Join-Path $KitConf 'office-metrics.tsv'; $yd = (Metric-Day)[0]
    $Vr = New-Dict 'object'; $Ds = New-List; $Mo = New-Dict 'object'; $Un = New-Dict 'int'; $Ul = New-Dict 'object'
    if (Test-Path -LiteralPath $f -PathType Leaf) { foreach ($l in [IO.File]::ReadAllLines($f, $Utf8)) { $r = $l.Split("`t"); if ($r.Count -lt 5) { continue }; if ($r.Count -lt 6) { $r += '' }
        if (-not $Ds.Contains($r[0])) { $Ds.Add($r[0]) }; $Vr["$($r[0])`t$($r[1])"] = $r
        $p = $r[1].IndexOf('@'); if ($p -ge 0) { $x = $r[1].Substring($p + 1); $k = "$($r[0])`t$($r[1].Substring(0, $p))"; if (-not $Mo.ContainsKey($k)) { $Mo[$k] = New-List }; $Mo[$k].Add($x)
            if ($r[2] -ceq '-' -and -not $Un.ContainsKey("$($r[0])`t$x")) { $Un["$($r[0])`t$x"] = 1; if (-not $Ul.ContainsKey($r[0])) { $Ul[$r[0]] = New-List }; $Ul[$r[0]].Add($x) } } } }
    $dl = $Ds.ToArray(); [Array]::Sort($dl, [StringComparer]::Ordinal); $nd = $dl.Count; $d = if ($nd) { $dl[$nd - 1] } else { '' }; $f0 = [Math]::Max(0, $nd - $days)
    $gv = { param($x, $m, $c) $r = $Vr["$x`t$m"]; if ($r) { $r[$c] } else { '' } }
    $ok = { param($x, $m) $Vr.ContainsKey("$x`t$m") -and $Vr["$x`t$m"][3] -cmatch '^[0-9]+\z' -and [long]$Vr["$x`t$m"][3] -gt 0 }
    $q = { param($s) '"' + $s.Replace('\', '\\').Replace('"', '\"') + '"' }
    if ($mode -ceq 'line') { if (-not $d -or $d -cne $yd) { return }; $o = New-List; $h = $false
        foreach ($m in $script:Metrics) { if (-not (& $ok $d $m)) { continue }; $h = $true; if ((Metric-Lead (& $gv $d $m 4)) -lt (Metric-Target $m)) { $o.Add("$(Metric-Label $m) $(& $gv $d $m 4)%") } }
        if ($h) { if ($o.Count) { "昨天的指標沒到目標：$($o.ToArray() -join '、')（kit office metrics 看）" } else { '昨天的指標都到目標了' } }; return }
    if ($mode -ceq 'json') {
        $js = New-List
        foreach ($m in $script:Metrics) { $k = $Vr.ContainsKey("$d`t$m") -and (& $gv $d $m 3) -cmatch '^[0-9]+\z'; $p = & $ok $d $m; $t = Metric-Target $m
            $mi = @(if ($k -and (& $gv $d $m 5)) { foreach ($x in (& $gv $d $m 5).Split(',')) { if ($x -cmatch '^(.*)×([0-9]+)\z') { '{"who": ' + (& $q $Matches[1]) + ', "n": ' + [long]$Matches[2] + '}' } else { '{"who": ' + (& $q $x) + ', "n": 0}' } } })
            $mc = @(if ($d -and $Mo.ContainsKey("$d`t$m")) { foreach ($x in $Mo["$d`t$m"]) { $y = "$m@$x"; $k2 = (& $gv $d $y 3) -cmatch '^[0-9]+\z'
                '{"machine": ' + (& $q $x) + ', "yes": ' + $(if ($k2) { [long](& $gv $d $y 2) } else { 'null' }) + ', "all": ' + $(if ($k2) { [long](& $gv $d $y 3) } else { 'null' }) + ', "pct": ' + $(if (& $ok $d $y) { Metric-Lead (& $gv $d $y 4) } else { 'null' }) + '}' } })
            $tr = @(for ($j = $f0; $j -lt $nd; $j++) { '{"date": ' + (& $q $dl[$j]) + ', "pct": ' + $(if (& $ok $dl[$j] $m) { Metric-Lead (& $gv $dl[$j] $m 4) } else { 'null' }) + '}' })
            $js.Add('{"name": ' + (& $q $m) + ', "label": ' + (& $q (Metric-Label $m)) + ', "yes": ' + $(if ($k) { Metric-Lead (& $gv $d $m 2) } else { 'null' }) + ', "all": ' + $(if ($k) { [long](& $gv $d $m 3) } else { 'null' }) + ', "pct": ' + $(if ($p) { Metric-Lead (& $gv $d $m 4) } else { 'null' }) + ', "target": ' + $t + ', "ok": ' + $(if ($p) { if ((Metric-Lead (& $gv $d $m 4)) -ge $t) { 'true' } else { 'false' } } else { 'null' }) + ', "miss": [' + ($mi -join ', ') + '], "machines": [' + ($mc -join ', ') + '], "trend": [' + ($tr -join ', ') + ']}')
        }
        $um = @(if ($d -and $Ul.ContainsKey($d)) { foreach ($x in $Ul[$d]) { & $q $x } })
        '{"date": ' + $(if ($d) { & $q $d } else { 'null' }) + ', "days": ' + $days + ', "metrics": [' + ($js.ToArray() -join ', ') + '], "unmeasured": [' + ($um -join ', ') + ']}'; return }
    if (-not $d) { '（還沒有量過：放卡片的那台跑 kit office patrol、report 或 metrics 時，每天量一次前一天的）'; return }
    "辦公室指標（$d 的）"
    foreach ($m in $script:Metrics) { $t = Metric-Target $m; $lb = Metric-Label $m
        if (-not (& $ok $d $m)) { "${lb}：沒有資料（目標 $t%）" }
        else { $c = & $gv $d $m 4; $x = (& $gv $d $m 5).Replace(',', '、'); "${lb}：$c%（$(& $gv $d $m 2)/$(& $gv $d $m 3)），目標 $t%" + $(if ((Metric-Lead $c) -ge $t) { '，到了' } else { '，沒到' + $(if ($x) { "：$x" }) }) }
        $t = @(if ($Mo.ContainsKey("$d`t$m")) { foreach ($x in $Mo["$d`t$m"]) { $y = "$m@$x"; "$x " + $(if (& $ok $d $y) { "$(& $gv $d $y 4)%（$(& $gv $d $y 2)/$(& $gv $d $y 3)）" } elseif ((& $gv $d $y 2) -ceq '-') { '沒量到' } else { '沒有資料' }) } })
        if ($t.Count) { '  各台：' + ($t -join '、') }
        '  近 ' + ($nd - $f0) + ' 天：' + (@(for ($j = $f0; $j -lt $nd; $j++) { $dl[$j].Substring(5) + ' ' + $(if (& $ok $dl[$j] $m) { "$(& $gv $dl[$j] $m 4)%" } else { '-' }) }) -join '、') }
    if ($Ul.ContainsKey($d)) { '沒量到：' + ($Ul[$d].ToArray() -join '、') + '（連不到那台，不算 0）' }
}
# ---------- the office's goal numbers: office.conf's goals=<machine>:<path> and goal.<key>=<max> <owner> <label>; kit office patrol
# reads them at most once in 5 minutes into $KitConf/office-goals.tsv, opens a goal card over the max, closes it 2 hours back at
# or under it; kit office metrics shows them first (as unix/kit's; README: kit office metrics) ----------
function Goal-Conf { # @(key, max, owner, label) of each goal.<key>= line of office.conf (a key twice: the first; no label, a bad max: skipped) (as unix/kit's goal_conf)
    $f = Join-Path $KitConf 'office.conf'; $s = New-Dict 'int'
    if (-not (Test-Path -LiteralPath $f -PathType Leaf)) { return }
    foreach ($l in [IO.File]::ReadAllText($f, $Utf8).Split("`n")) { if ($l.EndsWith("`r")) { $l = $l.Substring(0, $l.Length - 1) }
        if ($l -cnotmatch '^goal\.([A-Za-z0-9_]+)=(.*)\z') { continue }; $k = $Matches[1]; $v = $Matches[2]
        if ($s.ContainsKey($k)) { continue }; $s[$k] = 1
        $F = @($v.Trim(" `t") -split '[ \t]+' | Where-Object { $_ })
        if ($F.Count -lt 3 -or $F[0] -cnotmatch '^(0|[1-9][0-9]*)(\.[0-9]+)?\z') { continue }
        , @($k, $F[0], $F[1], ($F[2..($F.Count - 1)] -join ' ')) }
}
function Goals-Read([string]$g) { # the goals file's text (this machine or none: read here, the path from home; else hc exec cat there); $null: not read (as unix/kit's goals_read)
    $p = $g.IndexOf(':'); $m = if ($p -ge 0) { $g.Substring(0, $p) } else { '' }; $pa = $g.Substring($p + 1)
    if ($m -and $m -cnotmatch '^[A-Za-z0-9_][A-Za-z0-9._-]*\z') { return $null }
    if (-not $m -or $m -ceq (This-Machine)) { if (-not [IO.Path]::IsPathRooted($pa)) { $pa = Join-Path $HOME $pa }; try { return [IO.File]::ReadAllText($pa, $Utf8) } catch { return $null } }
    if (-not (Has-Command 'hc')) { return $null }
    $o = Hc-Out @('exec', '--on', $m, '--timeout', '20', '--', 'cat', $pa); if ($script:HcRc -eq 0) { $o } else { $null }
}
function Goals-Check { # (kit office patrol on the cards' machine) the goal numbers read again, 5 minutes after the last; cards opened, closed (as unix/kit's goals_check)
    $f = Join-Path $KitConf 'office-goals.tsv'; $g = Office-Get 'goals'
    if (-not $g -or (Office-Get 'tasks')) { return }
    $now = if ($env:KIT_NOW -cmatch '^[0-9]+\z') { [long]$env:KIT_NOW } else { [DateTimeOffset]::UtcNow.ToUnixTimeSeconds() }   # KIT_NOW: the tests' clock only
    $Gv = New-Dict 'string'; $Gs = New-Dict 'string'; $Gc = New-Dict 'string'; $last = 0; $at = ''
    if (Test-Path -LiteralPath $f -PathType Leaf) { foreach ($l in [IO.File]::ReadAllLines($f, $Utf8)) { $e = $l.Split("`t"); if ($e.Count -lt 4) { $e += @('') * (4 - $e.Count) }
        if ($e[0] -ceq 'at') { if ($e[1] -cmatch '^[0-9]+\z') { $last = [long]$e[1] }; $at = $e[2] } else { $Gv[$e[0]] = $e[1]; $Gs[$e[0]] = $e[2]; $Gc[$e[0]] = $e[3] } } }
    if ($now - $last -lt 300) { return }
    $lk = "$f.lock"
    if ((Test-Path -LiteralPath $lk -PathType Container) -and ([DateTime]::UtcNow - [IO.Directory]::GetLastWriteTimeUtc($lk)).TotalMinutes -gt 10) { try { [IO.Directory]::Delete($lk) } catch { } }   # (left by a kit that died)
    if (Test-Path -LiteralPath $lk) { return }                       # another patrol reads it now
    try { [void][IO.Directory]::CreateDirectory($lk) } catch { return }
    try {
        $raw = "$(Goals-Read $g)".Replace("`r", '').Replace("`n", '')  # not read: the numbers kept, nothing opened or closed; again in 5 minutes
        $num = { param($k) $x = [regex]::Match($raw, '"' + [regex]::Escape($k) + '"[ \t]*:[ \t]*(-?[0-9]+(\.[0-9]+)?)'); if ($x.Success) { $x.Groups[1].Value } else { '' } }
        $dbl = { param($x) [double]::Parse($x, [Globalization.CultureInfo]::InvariantCulture) }
        $ch = Office-Get 'goals_channel'; if (-not (Valid-Name $ch)) { $ch = 'herdr' }
        $rows = New-List; $rows.Add("at`t$now`t$(if ($raw) { & $num 'at' } else { $at })`t")
        foreach ($c in @(Goal-Conf)) { $k = $c[0]; $mx = $c[1]; $ow = $c[2]; $lb = $c[3]
            $s = [string](Dict-Get $Gs $k ''); $cd = [string](Dict-Get $Gc $k ''); $a = ''
            if ($cd) { $st = ''; $tf = Join-Path $TaskDir "$cd.tsv"   # (its card done by hand: a new one when over again)
                if (Test-Path -LiteralPath $tf -PathType Leaf) { foreach ($x in [IO.File]::ReadAllLines($tf, $Utf8)) { $e = $x.Split("`t"); if ($e.Count -lt 2) { continue }
                    if ($e[1] -ceq 'new') { $st = 'open' } elseif ($e[1] -ceq 'done' -or ($e[1] -ceq 'set' -and $e.Count -ge 6 -and $e[5] -ceq 'state')) { $st = if ($e[1] -ceq 'done' -or $e[4] -ceq 'done') { '' } else { 'open' } } } }
                if (-not $st) { $cd = '' } }
            if (-not $raw) { $v = [string](Dict-Get $Gv $k '') }
            elseif (($v = & $num $k) -and (& $dbl $v) -gt (& $dbl $mx)) { $s = ''; if (-not $cd) { $a = 'open' } }
            elseif ($v) { if (-not $s) { $s = "$now" }; if ($cd -and $now - [long]$s -ge 7200) { $a = 'close' } }
            $q = $script:Quiet; $dt = $script:DieThrow; $script:DieThrow = $true
            try {
                if ($a -ceq 'open') {
                    $tn = $null; try { $tn = Task-Make "目標超標：$lb $v（上限 $mx）" $ch } catch { }
                    if ($tn) { $cd = $tn[0]; $script:Quiet = $true
                        try { [void](Cmd-Task @('goal', $cd, '--owner', $ow, '--due', '23:59', '--when', "$lb 連續 2 小時 ≤ $mx")) } catch { Warn "任務 #${cd} 的目標卡沒設好（負責 ${ow}）" }
                        $script:Quiet = $q; Say "目標超標：$lb $v（上限 $mx）→ 開了任務 #${cd}，負責 $ow" }
                } elseif ($a -ceq 'close') {
                    $script:Quiet = $true; $ok = $true
                    try { [void](Cmd-Task @('done', $cd, '目標數字回到上限內 2 小時，kit 自動結卡', '--proof', "$lb 從 $(Wait-Hm $s) 起 ≤ $mx（現在 $v；$f）", '--all')) } catch { $ok = $false }
                    $script:Quiet = $q; if ($ok) { Say "$lb 從 $(Wait-Hm $s) 起 ≤ ${mx}：任務 #${cd} 做完了"; $cd = '' }
                }
            } finally { $script:Quiet = $q; $script:DieThrow = $dt }
            $rows.Add("$k`t$v`t$s`t$cd") }
        try { [IO.File]::WriteAllText("$f.tmp", ($rows.ToArray() -join "`n") + "`n", $Utf8); Move-Item -LiteralPath "$f.tmp" -Destination $f -Force } catch { Warn "寫不進 $f" }
    } finally { try { [IO.Directory]::Delete($lk) } catch { } }
}
function Goals-Show([string]$mode) { # text|json: the goal numbers last read (office-goals.tsv) for office.conf's goal.<key>= lines (none: nothing, JSON's items empty) (as unix/kit's goals_show)
    $f = Join-Path $KitConf 'office-goals.tsv'; $Gv = New-Dict 'string'; $Gc = New-Dict 'string'; $at = ''
    if (Test-Path -LiteralPath $f -PathType Leaf) { foreach ($l in [IO.File]::ReadAllLines($f, $Utf8)) { $e = $l.Split("`t"); if ($e.Count -lt 4) { $e += @('') * (4 - $e.Count) }
        if ($e[0] -ceq 'at') { $at = $e[2] } else { $Gv[$e[0]] = $e[1]; $Gc[$e[0]] = $e[3] } } }
    $dbl = { param($x) [double]::Parse($x, [Globalization.CultureInfo]::InvariantCulture) }
    $i = 0
    foreach ($c in @(Goal-Conf)) { $v = [string](Dict-Get $Gv $c[0] ''); $cd = [string](Dict-Get $Gc $c[0] ''); $ok = if (-not $v) { $null } else { (& $dbl $v) -le (& $dbl $c[1]) }
        $i++
        if ($mode -ceq 'json') { $(if ($i -gt 1) { ', ' }) + '{"key": ' + (Json-S $c[0]) + ', "label": ' + (Json-S $c[3]) + ', "value": ' + $(if ($v) { $v } else { 'null' }) + ', "max": ' + $c[1] + ', "ok": ' + $(if ($null -eq $ok) { 'null' } elseif ($ok) { 'true' } else { 'false' }) + ', "owner": ' + (Json-S $c[2]) + ', "card": ' + $(if ($cd) { $cd } else { 'null' }) + ', "at": ' + $(if ($at) { "${at}000" } else { 'null' }) + '}'; continue }
        if ($i -eq 1) { '目標數字（' + $(if ($at) { "$(Wait-Hm $at) 量" } else { '還沒量到' }) + '）' }
        "$($c[3])：$(if ($v) { $v } else { '沒量到' })，上限 $($c[1])$(if ($null -eq $ok) { '' } elseif ($ok) { '，到了' } else { '，沒到' })，負責 $($c[2])$(if ($cd) { "，任務 #$cd" })" }
}
$script:RcaMin = if ($env:KIT_RCA_MIN) { [int]$env:KIT_RCA_MIN } else { 3 }; $script:RcaAge = if ($env:KIT_RCA_AGE) { [long]$env:KIT_RCA_AGE } else { 14400 }   # (as unix/kit's RCA_MIN, RCA_AGE)
function Rca-Check($out) { # cards stuck in one channel (not yours to decide) RcaMin or more, each RcaAge or longer: a card for the supervisor to find the common cause (as unix/kit's rca_check)
    $ob = Office-Boss; if (-not $ob[1]) { return }
    $f = Join-Path $TaskDir 'rca.tsv'; $now = [DateTimeOffset]::UtcNow.ToUnixTimeSeconds()
    $rl = @(if (Test-Path -LiteralPath $f -PathType Leaf) { [IO.File]::ReadAllLines($f, $Utf8) | ForEach-Object { , $_.Split("`t") } })
    $rc = @{}; foreach ($r in $rl) { if ($r.Count -ge 2) { $rc[$r[1]] = 1 } }
    $wn = @{ idle = '很久沒有動靜'; act = '派了的行動沒人動'; overdue = '等的事過了預計時間'; meet = '會議等回覆'; user = '站長問的還沒回'; no_agent = '派給叫不到的格'; unreachable = '派給叫不到的格'; goal_overdue = '目標過了期限' }
    $ch = @{}; $n = @{}; $ids = @{}; $old = @{}; $ws = @{}; $wc = @{}; $seen = @{}; $wd = @{}
    foreach ($x in $out) { $c = ([string]$x).Split([char]31); if (-not $c[0] -or $rc.ContainsKey($c[0]) -or $c[1] -cin 'ask', 'timeup', 'unwired', 'splitx', 'assigned', 'repeat' -or $now - [long]$c[2] -lt $script:RcaAge) { continue }
        if (-not $ch.ContainsKey($c[0])) { $l = ''; try { $l = @([IO.File]::ReadAllLines((Join-Path $TaskDir "$($c[0]).tsv"), $Utf8))[0] } catch { }; $p = ([string]$l).Split("`t"); $ch[$c[0]] = if ($p.Count -ge 6) { $p[5] } else { '' } }
        $k = $ch[$c[0]]; $w = if ($wn.ContainsKey($c[1])) { $wn[$c[1]] } else { $c[1] }
        if (-not $seen.ContainsKey("$k`t$($c[0])")) { $seen["$k`t$($c[0])"] = 1; $n[$k] = [int]$n[$k] + 1; $ids[$k] = "$($ids[$k])$(if ($ids[$k]) { ' ' })#$($c[0])" }
        if (-not $wc.ContainsKey("$k`t$w")) { $wc["$k`t$w"] = 0; $ws[$k] = "$($ws[$k])$(if ($ws[$k]) { '、' })$w" }
        if (-not $wd.ContainsKey("$k`t$w`t$($c[0])")) { $wd["$k`t$w`t$($c[0])"] = 1; $wc["$k`t$w"]++ }
        if (-not $old.ContainsKey($k) -or [long]$c[2] -lt $old[$k]) { $old[$k] = [long]$c[2] }
    }
    $ks = [string[]]@($n.Keys | Where-Object { $n[$_] -ge $script:RcaMin }); [Array]::Sort($ks, [StringComparer]::Ordinal)
    foreach ($k in $ks) {
        $z = (@($ws[$k].Split('、') | ForEach-Object { "$_ $($wc["$k`t$_"]) 張" }) -join '、')
        $last = @($rl | Where-Object { $_[0] -ceq $k }); if ($last.Count) { $r = $last[-1]
            $d = ''; try { foreach ($l in [IO.File]::ReadAllLines((Join-Path $TaskDir "$($r[1]).tsv"), $Utf8)) { $e = $l.Split("`t"); if ($e.Count -ge 2 -and ($e[1] -ceq 'done' -or ($e[1] -ceq 'set' -and $e.Count -ge 6 -and $e[5] -ceq 'state' -and $e[4] -ceq 'done'))) { $d = $e[0] } } } catch { }
            if (-not $d -or $now - [long]$d -lt 43200) { continue } }   # its card open, or done less than 12 hours ago
        $h = [int]($script:RcaAge / 3600)
        $tm = Task-Make "根因：$(if ($k) { "#$k 的 " })$($n[$k]) 張卡卡住超過 $h 小時（$z）" $k; $ht = Here-Tab
        Task-Add $tm[1] 'act' "找共同的根因、改成機制：$($ids[$k])（$z），最久 $(Note-Ago ([string]$old[$k]))。寫出為什麼一直卡（缺什麼程式、規則、派工、人），改掉讓下次不會再卡，做完 --proof 附改了什麼；只是一張張催不算" "|$($ob[0])" $ht[1] $ht[0]
        [IO.File]::AppendAllText($f, "$k`t$($tm[0])`t$now`n", $Utf8)
        $q0 = $script:Quiet; $script:Quiet = $true; $k0 = $script:TaskKey; $script:TaskKey = "task:$($tm[0]):rca"
        try { Cmd-Task @('say', [string]$tm[0], '--to', $ob[0], "巡邏：$(if ($k) { "#$k 的 " })$($n[$k]) 張卡卡住超過 $h 小時（$z），開了這張找共同的根因（不是一張張催）") } catch { } finally { $script:Quiet = $q0; $script:TaskKey = $k0 }
        Say "開了任務 #$($tm[0]) 找根因：$(if ($k) { "#$k " })$($n[$k]) 張卡（$z）"
    }
}
$script:TakeAge = if ($env:KIT_TAKE_AGE) { [long]$env:KIT_TAKE_AGE } else { 14400 }   # (as unix/kit's TAKE_AGE)
$script:HeldIdle = if ($env:KIT_HELD_IDLE) { [long]$env:KIT_HELD_IDLE } else { 1800 }   # (as unix/kit's HELD_IDLE)
function Held-Nudge($hd) { # each owner whose tab stopped HeldIdle or longer with actions not waiting: told which; told twice: the supervisor (as unix/kit's held_nudge)
    if (-not @($hd).Count -or -not (Has-Command 'hc')) { return }
    $ob = Office-Boss; $boss = if ($ob[1]) { $ob[0] } else { '' }; $now = [DateTimeOffset]::UtcNow.ToUnixTimeSeconds(); $f = Join-Path $TaskDir 'held.tsv'
    $rows = @($hd | ForEach-Object { , ([string]$_).Split([char]31) }); $owners = [string[]]@($rows | ForEach-Object { $_[3] } | Select-Object -Unique); [Array]::Sort($owners, [StringComparer]::Ordinal)
    $kept = @(if (Test-Path -LiteralPath $f -PathType Leaf) { [IO.File]::ReadAllLines($f, $Utf8) | Where-Object { $owners -ccontains $_.Split("`t")[0] } })   # (one that holds none now: from 0 again)
    if (Test-Path -LiteralPath $f -PathType Leaf) { [IO.File]::WriteAllText($f, $(if ($kept.Count) { ($kept -join "`n") + "`n" } else { '' }), $Utf8) }
    foreach ($o in $owners) {
        $t = Task-AgentTab $o; if (-not $t) { $t = Addr-Here $o }
        $g = Hc-Get $t; if ([string]$g.status -cnotin 'done', 'idle' -or [string]$g.ms -cnotmatch '^[0-9]+\z') { continue }   # (Hc-Get: a reply missing a field is no error under StrictMode)
        $sm = [long]([long]$g.ms / 1000); if ($now - $sm -lt $script:HeldIdle) { continue }
        $l = 0; $c = 0; foreach ($r in $kept) { $p = $r.Split("`t"); if ($p[0] -ceq $o) { $l = [long]$p[1]; $c = [int]$p[2] } }
        if ($now - $l -lt 3600) { continue }                            # (once an hour)
        $mine = @($rows | Where-Object { $_[3] -ceq $o }); $n = $mine.Count
        $x = (@($mine | Select-Object -First 5 | ForEach-Object { "#$($_[0]) 行動 $($_[2])：$($_[4])" }) -join '；') + $(if ($n -gt 5) { "；還有 $($n - 5) 項" })
        [IO.File]::AppendAllText($f, "$o`t$now`t$($c + 1)`n", $Utf8); $m = [long][Math]::Floor(($now - $sm) / 60)
        if ($c -ge 2 -and $boss -and $o -cne $boss) {
            $bt = Task-AgentTab $boss; if (-not $bt) { $bt = $boss }
            [void](Tell-Send $bt "巡邏：$o 停了 $m 分，手上 $n 項沒在等東西的行動，叫了兩次沒動：請改派或收卡（$x）" "held:boss:$o"); Say "$o 停著叫不動：交給 $boss（$n 項）"
        } else {
            [void](Tell-Send $t "巡邏：你停了 $m 分，卡上還有 $n 項派給你、沒在等東西的行動：$x。做完 kit task act N K done --proof 標掉，不做的 kit task act N K drop --why `"為什麼不做`" 收掉（會通知派的格），要等的掛 --wait" "held:$o"); Say "叫醒 ${o}：停了 $m 分，$n 項沒在等東西"
        }
    }
}
function Boss-Take { # each card not done that no tab has on it TakeAge after it was opened: the supervisor takes it and is told (as unix/kit's boss_take)
    $ob = Office-Boss; if (-not $ob[1]) { return }
    if (-not (Test-Path -LiteralPath $TaskDir -PathType Container)) { return }
    $now = [DateTimeOffset]::UtcNow.ToUnixTimeSeconds()
    $ids = @(Get-ChildItem -LiteralPath $TaskDir -File | Where-Object { $_.Name -cmatch '^[0-9]+\.tsv\z' } | ForEach-Object { [long]$_.Name.Substring(0, $_.Name.Length - 4) } | Sort-Object)
    foreach ($id in $ids) { $f = Join-Path $TaskDir "$id.tsv"; $s = ''; $d = $false; $on = @{}
        foreach ($l in [IO.File]::ReadAllLines($f, $Utf8)) { $e = $l.Split("`t"); if ($e.Count -lt 5 -or $e[0] -cnotmatch '^[0-9]+\z') { continue }
            if ($e[1] -ceq 'new') { $s = $e[0] } elseif ($e[1] -ceq 'done' -or ($e[1] -ceq 'set' -and $e.Count -ge 6 -and $e[5] -ceq 'state')) { $d = $e[1] -ceq 'done' -or $e[4] -ceq 'done' }
            elseif ($e[1] -cin 'take', 'off', 'from') { $w = if ($e[2]) { $e[2] } else { '@' + $e[3] }; if ($e[1] -ceq 'off') { $on.Remove($w) } else { $on[$w] = 1 } } }
        if ($on.Count -or $d -or -not $s -or $now - [long]$s -lt $script:TakeAge) { continue }
        $t = Task-AgentTab $ob[0]; Task-Add $f 'take' '' '' $ob[0] $t; if ($t) { Task-TakeTab $t "$id" }
        $q0 = $script:Quiet; $script:Quiet = $true; $k0 = $script:TaskKey; $script:TaskKey = "task:${id}:boss"
        try { Cmd-Task @('say', "$id", '--to', $ob[0], "巡邏：這張卡 $(Note-Ago $s)開的，到現在都沒有人接，交給主管接：派給該做的格，或不做了收掉") } catch { } finally { $script:Quiet = $q0; $script:TaskKey = $k0 }
        Say "任務 #$id $(Note-Ago $s)開的，沒人接：交給 $($ob[0])"
    }
}
function Cmd-Office($rest) { # kit office say "一句話" [--channel C] [--tab TAB] [--json] | kit office report ["text" | --file F] [--json] | kit office patrol [--nudge] [--idle MIN] [--json] | kit office metrics [--days N] [--json] [--raw] | kit office mine [--clear ID | --cleared] [--json] (as unix/kit's cmd_office)
    $use = '用法：kit office say "一句話" [--channel 頻道] [--tab 格子] [--json] | kit office report ["早報" | --file 檔案] [--json] | kit office patrol [--nudge] [--idle 分鐘] [--json] | kit office metrics [--days 天數] [--json] | kit office mine [--clear 編號 | --cleared] [--json]'
    $rest = @($rest | Where-Object { $null -ne $_ }); $sub = if ($rest.Count -gt 0) { [string]$rest[0] } else { '' }
    $rest = @(if ($rest.Count -gt 1) { $rest[1..($rest.Count - 1)] })
    $json = $false; foreach ($a in $rest) { if ([string]$a -ceq '--') { break }; if ([string]$a -ceq '--json') { $json = $true; $script:JsonOut = $true; break } }
    $raw = $false; foreach ($a in $rest) { if ([string]$a -ceq '--') { break }; if ("${sub}:$a" -ceq 'metrics:--raw') { $raw = $true } }   # --raw: this machine's part (asked by the cards' machine), not forwarded
    if (($sub -cin 'say', 'report', 'mine' -or ($sub -ceq 'metrics' -and -not $raw)) -and -not $env:KIT_TASKS_HERE -and (Office-Get 'tasks')) {   # the cards (and the supervisor) are on another machine
        $fw = New-List; $fl = ''                                         # --file: read here; --tab t3: <this machine>/t3 there
        for ($i = 0; $i -lt $rest.Count; $i++) {
            $a = [string]$rest[$i]
            if ($a -cin '--file', '--tab') {
                if ($i + 1 -ge $rest.Count) { Die-C usage $use }; $v = [string]$rest[++$i]
                if ($a -ceq '--file') { if (-not (Test-Path -LiteralPath $v -PathType Leaf)) { Die-C not_found "讀不到 $v" }; $fl = ([IO.File]::ReadAllText((Resolve-Path -LiteralPath $v).ProviderPath, $Utf8)).TrimEnd("`r", "`n"); if (-not $fl) { $fl = ' ' } }
                else { if (-not (Far-Tab $v)) { $v = "$(Office-Get 'machine')/$v" }; $fw.Add('--tab'); $fw.Add($v) }
                continue
            }
            if ($a -ceq '--') { for (; $i -lt $rest.Count; $i++) { $fw.Add([string]$rest[$i]) }; break }
            $fw.Add($a)
        }
        if ($fl) { foreach ($a in $fw) { if ($a -cne '--json') { Die-C usage $use } }; $fw.Add('--'); $fw.Add($fl) }   # --file and words: usage, as here; its text last
        $r = Task-Far (@('office', $sub) + $fw.ToArray()); if ($r[0]) { [Console]::Out.WriteLine($r[0]) }
        return
    }
    $ch = ''; $tb = ''; $fl = ''; $nudge = $false; $idle = [long]120; $days = 7; $w = New-List
    for ($i = 0; $i -lt $rest.Count; $i++) {
        $a = [string]$rest[$i]; $sa = "${sub}:$a"
        if ($sa -cin 'say:--json', 'patrol:--json', 'report:--json', 'metrics:--json', 'metrics:--raw') { continue }
        if ($sub -ceq 'mine') { Die-C usage 'kit office mine 要在放卡片的那台跑（office.conf 沒有 tasks= 的那台）' }   # shortcut: only forwarded (the cards are on the Mac); the whole of it as unix/kit's office_mine if a Windows ever keeps the cards
        if ($sa -ceq 'metrics:--days') { if ($i + 1 -ge $rest.Count) { Die-C usage $use }; $v = [string]$rest[++$i]; if ($v -cnotmatch '^([1-9][0-9]?|[12][0-9][0-9]|3[0-5][0-9]|36[0-5])\z') { Die-C usage "--days 只能是 1 到 365：$v" }; $days = [int]$v; continue }
        if ($sa -ceq 'patrol:--nudge') { $nudge = $true; continue }
        if ($sa -cin 'say:--tab', 'report:--file') { if ($i + 1 -ge $rest.Count) { Die-C usage $use }; $v = [string]$rest[++$i]; if ($a -ceq '--tab') { $tb = $v } else { $fl = $v }; continue }
        if ($sa -cin 'say:--channel', 'patrol:--idle') {
            if ($i + 1 -ge $rest.Count) { Die-C usage $use }
            $v = [string]$rest[++$i]
            if ($a -ceq '--idle') { if ($v -cnotmatch '^[0-9]+\z') { Die-C usage "--idle 只能是數字（分鐘）：$v" }; if ($v.Length -gt 6) { Die-C usage "--idle 太大：$v" }; $idle = [long]$v } else { $ch = $v }
            continue
        }
        if ($sa -cin 'say:--', 'report:--') { for ($i++; $i -lt $rest.Count; $i++) { $w.Add([string]$rest[$i]) }; break }   # after --: words (they may start with -)
        if ($a.StartsWith('-')) { Die-C usage $use }
        if ($sub -cnotin 'say', 'report') { Die-C usage $use }
        $w.Add($a)
    }
    switch -CaseSensitive ($sub) {
        'report' {                                                       # the supervisor's morning report: kept in kit, the office reads it (as unix/kit)
            $f = Join-Path $TaskDir 'report.txt'; $tx = $w.ToArray() -join ' '
            if ($fl -or $tx) {                                           # write: line 1 "time TAB agent TAB tab", then the text
                if ($fl -and $tx) { Die-C usage $use }
                if ($fl) { if (-not (Test-Path -LiteralPath $fl -PathType Leaf)) { Die-C not_found "讀不到 $fl" }; $tx = [IO.File]::ReadAllText((Resolve-Path -LiteralPath $fl).ProviderPath, $Utf8) }
                $tx = ((@($tx.Replace("`r", '').Split("`n") | ForEach-Object { $_.TrimEnd() })) -join "`n").TrimEnd("`n")
                if (-not ($tx -replace '[ \n\t]', '')) { Die-C usage $use }
                if ($Utf8.GetByteCount($tx) -gt $OfficeReportMax) { Die-C too-long "早報太長（最多 $OfficeReportMax bytes）" }
                try { Ensure-Dir $TaskDir } catch { }; $ht = Here-Tab
                try { Write-Text "$f.tmp" "$([DateTimeOffset]::UtcNow.ToUnixTimeSeconds())`t$($ht[1])`t$($ht[0])`n$tx`n"; Move-Over "$f.tmp" $f } catch { Die-C no-write "寫不進 $f" }
                if (-not $json) { Say '早報記下了（kit office report 看）'; return }
            }
            Metrics-Take; $mt = Metrics-Show 'line' 7                   # (once a day: yesterday's numbers)
            $cr = @(Commit-Rate | ForEach-Object { , ([string]$_).Split("`t") } | Where-Object { $_.Count -eq 3 })   # yesterday's commits that name a card, each repo
            $cj = (@($cr | ForEach-Object { '{"repo": ' + (Json-S $_[0]) + ', "task": ' + [long]$_[1] + ', "all": ' + [long]$_[2] + '}' })) -join ', '
            $ct = (@($cr | ForEach-Object { "$($_[0]) $([long]$_[1])/$([long]$_[2])" })) -join '、'
            $dl = @(Drop-List); $dj = (@($dl | ForEach-Object { '{"id": ' + $_[0] + ', "k": ' + $_[1] + ', "text": ' + (Json-S $_[2]) + ', "why": ' + (Json-S $_[3]) + ', "by": ' + (Json-S $_[4]) + '}' })) -join ', '   # yesterday's dropped actions and why
            $sr = Split-Rate; $sj = if ($sr) { '{"talked": ' + $sr[0] + ', "all": ' + $sr[1] + '}' } else { 'null' }   # yesterday's split-work meetings: answered / all
            if (-not (Test-Path -LiteralPath $f -PathType Leaf) -or (Get-Item -LiteralPath $f).Length -eq 0) {
                if ($json) { Out-Json ('{"at": null, "agent": null, "tab": null, "text": null, "commits": [' + $cj + '], "split": ' + $sj + ', "metrics": ' + (Json-OrNull $mt) + ', "dropped": [' + $dj + ']}') } else { Say '（還沒有早報）'; if ($ct) { Say "昨天的 commit 有對到任務卡：$ct" }; if ($sr) { Say "昨天開工的卡有講分工：$($sr[0])/$($sr[1])" }; if ($dl.Count) { Say '昨天收掉沒做的行動（原因合不合理，不合理就重開）：'; foreach ($d in $dl) { Say "  #$($d[0]) 行動 $($d[1])：$($d[2])（$($d[4]) 收的；$($d[3])）" } }; if ($mt) { Say $mt } }
                return
            }
            $l = [IO.File]::ReadAllText($f, $Utf8); $p = $l.IndexOf("`n"); $h = @($(if ($p -ge 0) { $l.Substring(0, $p) } else { $l }).Split("`t")); while ($h.Count -lt 3) { $h += '' }
            $body = $(if ($p -ge 0) { $l.Substring($p + 1) } else { '' }).TrimEnd("`n"); $at = if ($h[0] -cmatch '^[0-9]+\z') { $h[0] } else { '0' }
            if ($json) { Out-Json ('{"at": ' + $at + '000, "agent": ' + (Json-OrNull $h[1]) + ', "tab": ' + (Json-OrNull $h[2]) + ', "text": ' + (Json-S $body) + ', "commits": [' + $cj + '], "split": ' + $sj + ', "metrics": ' + (Json-OrNull $mt) + ', "dropped": [' + $dj + ']}') }
            else { Say ("早報（$(Note-Ago $at)" + $(if ($h[1]) { "，$($h[1])" }) + $(if ($h[2]) { " $($h[2])" }) + '）'); foreach ($x in $body.Split("`n")) { Say $x }; if ($ct) { Say "昨天的 commit 有對到任務卡：$ct" }; if ($sr) { Say "昨天開工的卡有講分工：$($sr[0])/$($sr[1])" }; if ($dl.Count) { Say '昨天收掉沒做的行動（原因合不合理，不合理就重開）：'; foreach ($d in $dl) { Say "  #$($d[0]) 行動 $($d[1])：$($d[2])（$($d[4]) 收的；$($d[3])）" } }; if ($mt) { Say $mt } }
        }
        'metrics' {                                                      # kit office metrics: the office's rules, day by day
            if ($raw) { foreach ($x in @(Metric-Raw)) { [Console]::Out.WriteLine($x) }; return }
            Metrics-Take
            if ($json) { $x = [string](Metrics-Show 'json' $days); Out-Json ($x.Substring(0, $x.Length - 1) + ', "goals": [' + (@(Goals-Show 'json') -join '') + ']}') } else { foreach ($x in @(Goals-Show 'text') + @(Metrics-Show 'text' $days)) { Say $x } }
        }
        'say' {
            $tx = Task-Text ($w.ToArray() -join ' ') $use
            if ($ch -and -not (Valid-Name $ch)) { Die-C usage "頻道名稱只能有小寫英文字母、數字、-：$ch" }
            if ($tb -and -not (Far-Tab $tb) -and -not ($tb -cmatch '^[A-Za-z0-9_][A-Za-z0-9._-]*\z' -and $tb.Length -le 64)) { Die-C usage "格子只能是這台的格子編號或 機器/格子：$tb" }
            $ob = Office-Boss; if (-not $ob[1]) { Die-C usage "office.conf 的 boss= 只能有小寫英文字母、數字、-：$($ob[0])" }
            $ti = Office-Cut $tx; $dn = Office-Dup $ti $tb
            if ($dn) {                                                   # the same said again (a relaunch that fails each minute, #94): on that card, no new one, no meeting
                $ht = Here-Tab; Task-Add (Join-Path $TaskDir "$dn.tsv") 'reply' $tx '' $ht[1] $ht[0]
                if ($json) { Out-Json ('{"id": ' + $dn + ', "again": true, "from": ' + (Json-OrNull $tb) + '}') }
                else { Say "記在任務 #${dn}（同一句話，卡還開著或 30 分鐘內才收），沒開新卡" }
                return
            }
            $tn = Task-Make $ti $ch; $n = $tn[0]; $ht = Here-Tab
            Task-Add $tn[1] 'reply' $tx '' $ht[1] $ht[0]                 # the whole sentence: the first thing said on it
            if ($tb) { $ag = if (Far-Tab $tb) { '' } else { [string](Tab-Get (Tab-Dir $tb) 'agent') }; Task-Add $tn[1] 'from' '' '' $ag $tb }   # 開成任務 from a tab: in the card's tabs (like take, its state left new; its tab.tsv left as it is)
            $t = Task-AgentTab $ob[0]; $ok = $false
            if ($t) {
                Task-Add $tn[1] 'notice' "交給主管 $($ob[0])（${t}）" $ob[0] $ht[1] $ht[0]
                $key = "task:${n}:$($script:TaskAt):$(@([IO.File]::ReadAllLines($tn[1], $Utf8)).Count)"
                if ((Has-Command 'hc') -and (Tell-Send $t ('[#' + $(if ($tn[2]) { "$($tn[2]) #" }) + $n + '] 新的一句話：' + $tx + $(if ($tx -match '[。！？]$') { '' } else { '。' }) + "照辦公室流程：問清楚（kit pending add --task $n --choice …）、寫目標和怎麼驗（kit task set $n goal|verify …）、拆行動派工（kit task act $n … --agent …；kit task say $n --to …）。") $key)) { $ok = $true }
                else { Warn "沒送到 ${t}（已經記在任務 #${n} 了）" }
            } else { Task-Add $tn[1] 'notice' '還沒有主管格（office.conf 的 boss=）' '' $ht[1] $ht[0] }
            if ($json) { Out-Json ('{"id": ' + $n + ', "boss": ' + (Json-S $ob[0]) + ', "tab": ' + (Json-OrNull $t) + ', "sent": ' + $(if ($ok) { 'true' } else { 'false' }) + ', "from": ' + (Json-OrNull $tb) + '}') }
            else {
                Say "開了任務 #${n}：$ti"
                if ($t) { Say ("交給主管 $($ob[0])（${t}）" + $(if ($ok) { '，送到了' } else { '，沒送到' })) } else { Say '還沒有主管格（office.conf 的 boss=）' }
            }
        }
        'patrol' {
            Metrics-Take                                                 # (once a day: yesterday's numbers)
            if ($json) { $script:Quiet = $true }                         # --json: only the JSON, not what the wakes and nudges say (warnings still on stderr)
            Goals-Check                                                  # (the goal numbers: at most once in 5 minutes)
            Pend-Expire; Pend-AutoCheck                                  # (a question's --default whose time came, a --check that passes: answered)
            $out = @(Task-Cards 'patrol' @(Task-Ids) $false 0 '' '' ($idle * 60) @('', '', '') @('', '', (',' + (Event-Kinds))))
            $uw = New-List
            foreach ($x in $out) {
                $c = ([string]$x).Split([char]31)
                if ($c[1] -ceq 'unwired' -and -not $uw.Contains($c[2])) { $uw.Add($c[2]) }
                if ($c[1] -cne 'timeup') { continue }                         # a time waited for came: met, woken
                $f = Join-Path $TaskDir "$($c[0]).tsv"; $ht = Here-Tab; Task-Add $f 'met' '' "$($c[2])|time" $ht[1] $ht[0]
                $who = if ($c[3]) { $c[3] } elseif ($c[4]) { $c[4] } else { '你' }
                $wk = Task-Wake1 $c[0] $f $c[3] $c[4] "事件：time $(Wait-Hm $c[7]) 到了 → 叫醒 $who（行動 $($c[2])）" ('[#' + $(if ($c[6]) { "$($c[6]) #" }) + $c[0] + "] 等的時間到了（$(Wait-Hm $c[7])）→ 行動 #$($c[2])：$($c[5])") $ht "task:$($c[0]):act:$($c[2])"
                Say ("任務 #$($c[0]) 行動 #$($c[2]) 等的時間到了：叫醒 " + $(if ($c[3]) { $c[3] } elseif ($wk[0]) { $wk[0] } else { '你' }) + $(if (-not $wk[1]) { '（沒送到）' }))
            }
            Split-Close $out                                                 # split work no one answered: closed
            Split-Due -Late                                                  # a split due ten minutes, its taker never stopped (no Stop hook): opened as that tab
            $rj = New-List                                               # the same thing done 3 times: an action 做成機制 for who took the card (once) (as unix/kit's)
            foreach ($x in $out) { $c = ([string]$x).Split([char]31); if ($c[1] -cne 'repeat') { continue }
                $f = Join-Path $TaskDir "$($c[0]).tsv"; $ht = Here-Tab
                Task-Add $f 'act' "做成機制：$($c[3])" "|$($c[4])" $ht[1] $ht[0]; Task-Add $f 'notice' "巡邏：同一件事做了 $($c[2]) 次：$($c[3]) → 加了行動『做成機制』" '' $ht[1] $ht[0]
                $rj.Add('{"id": ' + $c[0] + ', "text": ' + (Json-S $c[3]) + ', "count": ' + $c[2] + '}')
                Say "任務 #$($c[0]) 同一件事做了 $($c[2]) 次：$($c[3])→ 加了行動『做成機制』" }
            $as = @($out | Where-Object { ([string]$_).Split([char]31)[1] -ceq 'assigned' })
            $hd = @($out | Where-Object { ([string]$_).Split([char]31)[1] -ceq 'held' })
            $out = @($out | Where-Object { ([string]$_).Split([char]31)[1] -cnotin 'timeup', 'unwired', 'splitx', 'assigned', 'repeat', 'held' })
            $tsx = @{}                                                   # an action given to a name no agent answers: who it went to can't be woken
            foreach ($x in $as) { $c = ([string]$x).Split([char]31); if (-not $tsx.ContainsKey($c[8])) { $tsx[$c[8]] = Tab-State $c[8] }
                if ($tsx[$c[8]] -cne 'live') { $c[1] = if ($tsx[$c[8]] -ceq 'gone') { 'unreachable' } else { 'no_agent' }; $out += ,($c -join [string][char]31) } }
            Rca-Check $out                                               # the same channel stuck on 3 cards or more: a card to find the root cause
            Boss-Take                                                    # a card no one took in 4 hours: the supervisor takes it
            Held-Nudge $hd                                               # a tab stopped half an hour with actions not waiting for anything: woken
            $co = New-List 'object'                                      # channel questions no one answered: @(channel, id, since, text, nudged within idle, nudges, ago, who asked) (as unix/kit's)
            if (Test-Path -LiteralPath $ChanDir -PathType Container) {
                $cn = [string[]]@(Get-ChildItem -LiteralPath $ChanDir -File -Filter '*.tsv' | ForEach-Object { $_.Name.Substring(0, $_.Name.Length - 4) } | Where-Object { Valid-Name $_ }); [Array]::Sort($cn, [StringComparer]::Ordinal)
                $now = [DateTimeOffset]::UtcNow.ToUnixTimeSeconds()
                $dc = @{}                                                # the cards done: their [#ch #N] posts are no one's to answer (as unix/kit's)
                foreach ($x in @(Task-Ids)) { $d = $false; $f = Join-Path $TaskDir "$x.tsv"; if (-not (Test-Path -LiteralPath $f -PathType Leaf)) { continue }
                    foreach ($l in [IO.File]::ReadAllLines($f, $Utf8)) { $e = $l.Split("`t"); if ($e.Count -lt 5) { continue }
                        if ($e[1] -ceq 'done') { $d = $true } elseif ($e[1] -ceq 'set' -and $e.Count -ge 6 -and $e[5] -ceq 'state') { $d = $e[4] -ceq 'done' } }
                    if ($d) { $dc["$x"] = 1 } }
                foreach ($c in $cn) { $cr = Chan-Read $c
                    for ($i = 0; $i -lt $cr[0].Count; $i++) { $m = $cr[0][$i]; $k = [string]($i + 1)
                        $w = if (Chan-By $m) { $idle * 60 } else { 600 }   # you asked (no agent, no tab): ten minutes, as on a card; an agent: idle
                        $cm = [regex]::Match($m[4], '^\[#[^\] ]+ #([0-9]+)\]')
                        if ($m[1] -ceq 'say' -and -not $cr[1].ContainsKey($k) -and $now - [long]$m[0] -ge $w -and -not ($cm.Success -and $dc.ContainsKey($cm.Groups[1].Value))) {
                            $co.Add(@($c, $k, $m[0], $m[4], $(if ($cr[3].ContainsKey($k) -and $now - $cr[3][$k] -lt $w) { '1' } else { '0' }), [string]$(if ($cr[2].ContainsKey($k)) { $cr[2][$k] } else { 0 }), (Note-Ago $m[0]), (Chan-By $m))) } } }
            }
            $uk = [string[]]$uw.ToArray(); [Array]::Sort($uk, [StringComparer]::Ordinal)   # (not $us: names ignore case, $US is the separator Task-Cards reads)
            if ($json) { Out-Json ('{"stuck": [' + (@($out | ForEach-Object { $c = ([string]$_).Split([char]31); '{"id": ' + $c[0] + ', "why": "' + $c[1] + '", "since": ' + $c[2] + '000, "text": ' + (Json-S $c[3]) + $(if ($c[1] -ceq 'overdue') { ', "k": ' + $c[9] + ', "wait": ' + (Json-S $c[10]) + ', "over": ' + $c[11] }) + ', "nudged": ' + $c[6] + ', "escalated": ' + $(if ($c[1] -cnotin 'ask', 'meet' -and [int]$c[6] -ge 2) { 'true' } else { 'false' }) + '}' }) + @(foreach ($c in $co) { '{"id": null, "why": "channel", "since": ' + $c[2] + '000, "text": ' + (Json-S $c[3]) + ', "channel": ' + (Json-S $c[0]) + ', "msg": ' + $c[1] + ', "lead": ' + (Json-S (Chan-Lead $c[0])) + ', "nudged": ' + $c[5] + ', "escalated": ' + $(if ([int]$c[5] -ge 2) { 'true' } else { 'false' }) + '}' }) -join ', ') + '], "unwired": ' + (Json-Arr $uk) + ', "repeats": [' + ($rj.ToArray() -join ', ') + ']}') }
            else {
                if ($out.Count -eq 0 -and $co.Count -eq 0) { Say '（沒有卡住的任務）' }
                else { foreach ($x in $out) { $c = ([string]$x).Split([char]31); Say ('#' + $c[0] + ' ' + $c[4] + '（' + $c[7] + '起）：' + $c[3]) }
                    foreach ($c in $co) { Say "#$($c[0]) 的問題 #$($c[1]) 還沒回（$($c[6])起，負責 $(Chan-Lead $c[0])）：$($c[3])" } }
                if ($uk.Count -gt 0) { Say ('還沒接上的事件：' + ($uk -join '、') + '（有行動在等，kit event 卻從沒收過這種）') }
            }
            if ($nudge) {
                foreach ($c in $co) {                                    # a channel question: to its lead; nudged twice already: to the supervisor
                    if ($c[4] -cne '0') { continue }
                    $cl = Chan-Lead $c[0]; $to = $cl; $w = "巡邏：#$($c[0]) 的問題還沒回：$($c[3])（回：kit channel reply $($c[0]) $($c[1]) '…'）"
                    if ([int]$c[5] -ge 2 -and ($ob = Office-Boss)[1]) { $to = $ob[0]; $w = "巡邏：#$($c[0]) 的問題 #$($c[1]) 提醒 $cl $($c[5]) 次都沒動（$($c[3])），請改派或決定" }
                    $ht = Here-Tab; Task-Add (Join-Path $ChanDir "$($c[0]).tsv") 'nudge' $w $c[1] $ht[1] $ht[0]   # (kept first: counted even when not sent)
                    $t = Task-AgentTab $to
                    if ($t -and (Has-Command 'hc') -and (Tell-Send $t $w "chan:$($c[0]):$($c[1])" ([string]($idle * 60)))) { Say "#$($c[0]) 的問題 #$($c[1])：提醒 $to（$t）" } else { Warn "#$($c[0]) 的問題 #$($c[1])：沒送到 $to" }
                }
                foreach ($x in $out) {
                    $c = ([string]$x).Split([char]31); if ($c[5] -cne '0' -or $c[1] -ceq 'ask') { continue }   # ask: it waits on you, not on the taker: listed, not nudged
                    $script:TaskKey = "task:$($c[0]):patrol"; $script:TellTtl = [string]($idle * 60)
                    if ($c[1] -ceq 'meet') {                             # a meeting: its question again, to the ones not replied
                        $tn = Task-N $c[0]; $ht = Here-Tab; $ag = $c[8].Substring($c[8].IndexOf('|') + 1)
                        Task-Add $tn[1] 'notice' "巡邏：$($c[4])，現在卡在哪？" $ag $ht[1] $ht[0]; $ms = Task-MeetSend $tn[0] $tn[1] $c[3] $ag $ht
                        Say "任務 #$($tn[0]) 會議 #$($c[8].Split('|')[0]) 再問一次：$($c[3])"; foreach ($l in $ms[1]) { Say $l }
                    } elseif ($c[1] -cin 'unreachable', 'no_agent', 'goal_overdue' -and ($ob = Office-Boss)[1]) {   # who it went to can't be woken, a goal card past its due: the supervisor
                        Cmd-Task @('say', $c[0], '--to', $ob[0], "巡邏：$($c[4])，現在卡在哪？")
                    } elseif ($c[1] -cin 'act', 'overdue' -and $c[8] -and (Tab-State $c[8]) -cne 'live' -and ($ob = Office-Boss)[1]) {   # (its owner can't be woken)
                        Cmd-Task @('say', $c[0], '--to', $ob[0], "巡邏：$($c[4])，現在卡在哪？")
                    } elseif ([int]$c[6] -ge 2 -and ($ob = Office-Boss)[1]) {   # nudged twice already, nothing else on the card since: to the supervisor
                        Cmd-Task @('say', $c[0], '--to', $ob[0], "巡邏：#$($c[0]) 提醒 $(if ($c[8]) { $c[8] } else { '接的人' }) $($c[6]) 次都沒動（$($c[4])：$($c[3])），請改派或決定")
                    } elseif ($c[1] -cin 'act', 'overdue', 'user' -and $c[8]) { Cmd-Task @('say', $c[0], '--to', $c[8], "巡邏：$($c[4])，現在卡在哪？") }   # an action: to whose it is; your question: to whom it went
                    else { Cmd-Task @('say', $c[0], "巡邏：$($c[4])，現在卡在哪？") }   # the takers, through kit task say
                    $script:TaskKey = ''; $script:TellTtl = ''
                }
            }
        }
        default { Die-C usage $use }
    }
}
function Task-TakeTab([string]$id, [string]$n) { # the tab's tab.tsv says task N (N empty: none; a tab on another machine: its kit does that)
    if (Far-Tab $id) { return }
    $t = Tab-Dir $id
    try { Ensure-Dir $t; if (-not (Test-Path -LiteralPath (Join-Path $t 'tab.tsv') -PathType Leaf)) { Tab-Write $t @("agent`t", "made`t$([DateTimeOffset]::UtcNow.ToUnixTimeSeconds())") }; Tab-Set $t 'task' $n }
    catch { Warn "寫不進 $t/tab.tsv" }
}
function Task-N([string]$s) { # @(number, file) of that task (digits only; one that is there)
    if ($s -cnotmatch '^[0-9]+\z') { Die-C usage "任務編號只能是數字：$s" }
    if ($s.Length -gt 9) { Die-C not_found "沒有任務 #${s}（打 kit task list 看有哪些）" }
    $n = [string][long]$s; $f = Join-Path $TaskDir "$n.tsv"
    if (-not (Test-Path -LiteralPath $f -PathType Leaf) -or (Get-Item -LiteralPath $f).Length -eq 0) { Die-C not_found "沒有任務 #${n}（打 kit task list 看有哪些）" }
    , @($n, $f)
}
function Task-Split([string]$n, [string]$f) { # the line for people, else '': this tab started card N in a channel with other members: a split-work
    # meeting is due (a splitdue line), not sent yet; Split-Due opens it at this tab's next stopcheck, else patrol after ten minutes (as unix/kit's task_split; t1cy, #140)
    $ht = Here-Tab; if (-not $ht[0]) { return '' }
    $out = @(Task-Cards 'tabs' @($n)); $ch = if ($out.Count -gt 0) { [string]$out[0] } else { '' }; if (-not $ch) { return '' }
    $a = @(Split-Members $ch $ht[1]); if ($a.Count -eq 0) { return '' }
    foreach ($l in [IO.File]::ReadAllLines($f, $Utf8)) { $e = $l.Split("`t"); if ($e.Count -lt 5 -or $e[0] -cnotmatch '^[0-9]+\z') { continue }
        if (($e[1] -ceq 'meet' -and $e[4] -ceq '分工') -or ($e[1] -ceq 'set' -and $e.Count -gt 5 -and $e[5] -ceq 'event') -or $e[1] -ceq 'splitdue') { return '' }
        elseif ($e[1] -ceq 'act' -and $e.Count -gt 5 -and $e[5] -cmatch '\|.') { return '' } }
    Task-Add $f 'splitdue' '' '' $ht[1] $ht[0]
    "這一輪停下來時還沒派人，就在 #$ch 開分工會議（問 $($a -join '、')）；先派好（kit task act $n `"…`" --agent …）就不開會，只在 #$ch 說誰做什麼"
}
function Split-Members([string]$ch, [string]$me) { $a = New-List; foreach ($x in @(Chan-Conf)) { if ($x[0] -ceq $ch) { foreach ($g in ([string]$x[2]).Split(',')) { if ($g -and $g -cne $me -and -not $a.Contains($g) -and $a.Count -lt 6) { $a.Add($g) } } } }; $a.ToArray() }   # who a split meeting asks (up to 6)
function Split-Open([string]$n, [string]$f, $ht) { # card N's due split, as the tab that took it (HT): a meeting 分工, or (an action naming who does it) the channel
    # hears who does what, or none; then splitend but for the meeting (as unix/kit's split_open)
    $out = @(Task-Cards 'tabs' @($n)); $ch = if ($out.Count -gt 0) { [string]$out[0] } else { '' }
    $a = if ($ch) { @(Split-Members $ch $ht[1]) } else { @() }
    $ti = ''; $held = $false; $made = New-List
    foreach ($l in [IO.File]::ReadAllLines($f, $Utf8)) { $e = $l.Split("`t"); if ($e.Count -lt 5 -or $e[0] -cnotmatch '^[0-9]+\z') { continue }
        $x6 = if ($e.Count -gt 5) { $e[5] } else { '' }
        if (($e[1] -ceq 'meet' -and $e[4] -ceq '分工') -or ($e[1] -ceq 'set' -and $x6 -ceq 'event')) { $held = $true }
        elseif ($e[1] -ceq 'act' -and $x6 -cmatch '\|(.+)\z') { $made.Add("$($e[4])（$($Matches[1])）") }
        if ($e[1] -ceq 'new' -or ($e[1] -ceq 'set' -and $x6 -ceq 'title')) { $ti = $e[4] } }
    if (-not $ch -or $a.Count -eq 0 -or $held) { Task-Add $f 'splitend' '' '' $ht[1] $ht[0]; return }
    Ensure-Dir $ChanDir
    if ($made.Count -gt 0) { $m = $made.ToArray() -join '、'; Task-Add $f 'splitend' $m '' $ht[1] $ht[0]; Task-Add (Join-Path $ChanDir "$ch.tsv") 'say' "[#$ch #$n] 開工：$ti。分工：$m" '' $ht[1] $ht[0]; return }
    $ag = $a -join ','
    Task-Add $f 'meet' '分工' $ag $ht[1] $ht[0]; [void](Task-MeetSend $n $f '分工' $ag $ht)
    Task-Add (Join-Path $ChanDir "$ch.tsv") 'say' "[#$ch #$n] 開工：$ti。請回自己接哪塊：kit task act $n `"…`" --agent <你>，或 kit task say $n --kind reply 回意見" '' $ht[1] $ht[0]
}
function Split-Due([string]$tab, [switch]$Late) { # the splits due not opened yet, card not done: TAB's (its stopcheck); -Late (patrol): any ten minutes old, as the tab that took it (as unix/kit's split_due)
    $now = [DateTimeOffset]::UtcNow.ToUnixTimeSeconds()
    foreach ($id in @(Task-Ids)) { $f = Join-Path $TaskDir "$id.tsv"; $d = 0L; $dn = $false; $who = $null
        foreach ($l in [IO.File]::ReadAllLines($f, $Utf8)) { $e = $l.Split("`t"); if ($e.Count -lt 5 -or $e[0] -cnotmatch '^[0-9]+\z') { continue }
            $x6 = if ($e.Count -gt 5) { $e[5] } else { '' }
            if ($e[1] -ceq 'splitdue') { $d = [long]$e[0]; $who = @($e[3], $e[2]) }
            elseif ($e[1] -ceq 'splitend' -or ($e[1] -ceq 'meet' -and $e[4] -ceq '分工')) { $d = 0L }
            elseif ($e[1] -ceq 'done') { $dn = $true } elseif ($e[1] -ceq 'set' -and $x6 -ceq 'state') { $dn = $e[4] -ceq 'done' } }
        if ($d -eq 0 -or $dn) { continue }
        if ($(if ($Late) { $now - $d -ge 600 } else { $tab -and $who[0] -ceq $tab })) { try { Split-Open "$id" $f $who } catch { } }
    }
}
function Split-Chan([string]$c, [string]$n, [string]$tx) { # Task-Split's line for card N in channel C answered TX (its taker told over hc) (as unix/kit's split_chan)
    if (-not $c) { return }; $ms = (Chan-Read $c)[0]; $k = 0
    for ($i = 0; $i -lt $ms.Count; $i++) { if ($ms[$i][1] -ceq 'say' -and ([string]$ms[$i][4]).StartsWith("[#$c #$n] 開工：", [StringComparison]::Ordinal)) { $k = $i + 1 } }
    if ($k) { [void](Chan-Reply $c "$k" $tx $ms[$k - 1]) }
}
function Split-Close($out) { # each "id US splitx US m US channel" (Task-Cards: a meeting 分工 no one answered in 10 minutes): closed 沒人回，照原計畫, its channel line said so too (as unix/kit's split_close)
    foreach ($x in $out) { $c = ([string]$x).Split([char]31); if ($c.Count -lt 4 -or $c[1] -cne 'splitx') { continue }
        $ht = Here-Tab; Task-Add (Join-Path $TaskDir "$($c[0]).tsv") 'meetend' '沒人回，照原計畫' $c[2] $ht[1] $ht[0]; Meet-Unqueue $c[0] (Join-Path $TaskDir "$($c[0]).tsv") $c[2]; Split-Chan $c[3] $c[0] '分工：沒人回，照原計畫'
        Say "任務 #$($c[0]) 的分工會議十分鐘沒人回：照原計畫收了" }
}
function Drop-List { # yesterday's dropped actions (this machine's day; at most 10): each @(N, K, action, reason, who) (as unix/kit's drop_list)
    $b = [long][DateTimeOffset]::new((Get-Date).Date).ToUnixTimeSeconds(); $a = $b - 86400; $m = 0
    if (-not (Test-Path -LiteralPath $TaskDir -PathType Container)) { return }
    foreach ($fi in @(Get-ChildItem -LiteralPath $TaskDir -File -Filter '*.tsv' | Where-Object { $_.Name -cmatch '^[0-9]+\.tsv\z' } | Sort-Object Name)) {
        $ax = @{}; $k = 0; $n = $fi.Name -replace '\.tsv\z', ''
        foreach ($l in [IO.File]::ReadAllLines($fi.FullName, $Utf8)) { $e = $l.Split("`t"); if ($e.Count -lt 5 -or $e[0] -cnotmatch '^[0-9]+\z') { continue }
            if ($e[1] -ceq 'act') { $k++; $ax["$k"] = $e[4] }
            elseif ($e[1] -ceq 'actdone' -and $e.Count -ge 7 -and $e[6].StartsWith('不做：', [StringComparison]::Ordinal) -and [long]$e[0] -ge $a -and [long]$e[0] -lt $b -and $m++ -lt 10) {
                , @($n, $e[5], [string]$ax[[string][long]('0' + $e[5])], $e[6].Substring(3), $(if ($e[2]) { $e[2] } else { $e[3] })) } } }
}
function Split-Rate { # @(talked, all) of yesterday's split-work meetings (Task-Split; this machine's day): the ones an agent asked answered (a reply, an action of its own); none: $null (as unix/kit's split_rate)
    $b = [long][DateTimeOffset]::new((Get-Date).Date).ToUnixTimeSeconds(); $a = $b - 86400; $n = 0; $y = 0
    if (-not (Test-Path -LiteralPath $TaskDir -PathType Container)) { return $null }
    foreach ($fi in @(Get-ChildItem -LiteralPath $TaskDir -File -Filter '*.tsv' | Where-Object { $_.Name -cmatch '^[0-9]+\.tsv\z' })) {
        $k = 0; $M = @{}; $e2 = @{}; $d = @{}
        foreach ($l in [IO.File]::ReadAllLines($fi.FullName, $Utf8)) { $e = $l.Split("`t"); if ($e.Count -lt 5 -or $e[0] -cnotmatch '^[0-9]+\z') { continue }; $x = if ($e.Count -gt 5) { $e[5] } else { '' }
            if ($e[1] -ceq 'meet') { $k++; if ($e[4] -ceq '分工' -and [long]$e[0] -ge $a -and [long]$e[0] -lt $b) { $M["$k"] = ",$x," } }
            elseif ($e[1] -ceq 'meetend') { $e2[[string][long]('0' + $x)] = 1 }
            elseif (($e[1] -ceq 'reply' -or $e[1] -ceq 'act') -and -not $e[4].StartsWith('巡邏：', [StringComparison]::Ordinal)) { foreach ($j in @($M.Keys)) { if (-not $e2.ContainsKey($j) -and (($e[2] -and $M[$j].Contains(",$($e[2]),")) -or ($e[3] -and $M[$j].Contains(",$($e[3]),")))) { $d[$j] = 1 } } } }
        $n += $M.Count; $y += @($M.Keys | Where-Object { $d.ContainsKey($_) }).Count }
    if ($n) { , @($y, $n) } else { $null }
}
function Task-MeetSend([string]$n, [string]$f, [string]$tx, [string]$ags, $ht) { # @(JSON items, lines for people): a meeting's question (AGS: a,b)
    # over hc to each agent's tab (the one it took task N in, else its bound one; not the tab this runs in), keyed by F's last line (as unix/kit's task_meet_send)
    $out = @(Task-Cards 'tabs' @($n)); $ch = if ($out.Count -gt 0) { [string]$out[0] } else { '' }
    $tk = @(if ($out.Count -gt 1) { $out[1..($out.Count - 1)] })
    $key = "task:${n}:$($script:TaskAt):$(@([IO.File]::ReadAllLines($f, $Utf8)).Count)"
    $js = New-List; $ls = New-List
    foreach ($g in $ags.Split(',')) {
        $t = ''; foreach ($x in $tk) { $c = ([string]$x).Split([char]31); if ($c[1] -ceq $g -and $c[0]) { $t = $c[0]; break } }
        if (-not $t) { $t = Task-AgentTab $g }
        $ok = $false
        if ($t -and $t -cne $ht[0]) {
            if ((Has-Command 'hc') -and (Tell-Send $t ('[#' + $(if ($ch) { "$ch #" }) + $n + '] 開會：' + $tx + $(if ($tx -match '[。！？]$') { '' } else { '。' }) + "請用 kit task say $n$(Task-On $t) --kind reply 回你的看法（一兩句，有選項就列選項和你建議哪個）。") $key)) { $ok = $true }
            else { Warn "沒送到 ${t}（已經記在任務 #${n} 了）" }
        }
        $js.Add('{"agent": ' + (Json-S $g) + ', "tab": ' + (Json-OrNull $t) + ', "sent": ' + $(if ($ok) { 'true' } else { 'false' }) + '}')
        $ls.Add("  問 $g" + $(if ($ok) { "（送給 $t）" } else { '（沒送到）' }))
    }
    , @(($js.ToArray() -join ', '), $ls.ToArray())
}
function Wait-Key([string]$kd, [string]$ky) { # the key as kept (a sha in lowercase; time: unix seconds, HH:MM the next one today or
    # tomorrow), else usage (what a sender or an agent hands kit: checked here, not trusted) (as unix/kit's wait_key)
    $bad = "不對的鍵：${kd}:${ky}（ci、scratch、review：7 到 40 位的 sha；pr、deploy：PR 號碼；ask：kit pending 的名字、agent、格子或 <機器>/<格>；on：小寫英文字母、數字、-，最多 40 個字；time：Unix 秒或 HH:MM）"
    if ($kd -cin 'ci', 'scratch', 'review') { if ($ky -cnotmatch '^[0-9a-fA-F]{7,40}\z') { Die-C usage $bad }; return $ky.ToLowerInvariant() }
    if ($kd -cin 'pr', 'deploy') { if ($ky -cnotmatch '^[1-9][0-9]{0,8}\z') { Die-C usage $bad }; return $ky }   # (deploy: that PR live, kit event pr N deployed)
    if ($kd -ceq 'ask') { if ($ky -cnotmatch '^[A-Za-z0-9_-][A-Za-z0-9._-]{0,63}\z' -and -not ((Far-Tab $ky) -and $ky.Length -le 64)) { Die-C usage $bad }; return (Addr-Here $ky) }   # (<machine>/<tab>: a tab there)
    if ($kd -ceq 'on') { if ($ky -cnotmatch '^[a-z0-9-]{1,40}\z') { Die-C usage $bad }; return $ky }   # anything else, by its name (the whole name)
    if ($kd -cne 'time') { Die-C usage "等的種類只能是 ci、scratch、pr、deploy、review、ask、on、time：$kd" }
    if ($ky -cmatch '^[0-9]{9,11}\z') { return [string][long]$ky }
    if ($ky -cnotmatch '^([01][0-9]|2[0-3]):([0-5][0-9])\z') { Die-C usage $bad }
    $nw = [DateTimeOffset]::Now; $n = $nw.ToUnixTimeSeconds()                # shortcut: the day DST changes it is an hour off
    $t = $n - [long][Math]::Floor($nw.TimeOfDay.TotalSeconds) + [long]$Matches[1] * 3600 + [long]$Matches[2] * 60
    if ($t -le $n) { $t += 86400 }
    [string]$t
}
function Wait-Spec([string]$w, [string]$eta) { # @(kind, key, eta minutes ('': none, ask's default)), else usage (as unix/kit's wait_spec)
    $i = $w.IndexOf(':'); if ($i -lt 0) { Die-C usage "--wait 要寫成 種類:鍵（ci:<sha>、pr:<號碼>、review:<sha>、ask:<名字>、on:<名字>、time:<Unix 秒或 HH:MM>）：$w" }
    $kd = $w.Substring(0, $i); $ky = Wait-Key $kd $w.Substring($i + 1)
    if (-not $eta) { $m = switch -CaseSensitive ($kd) { 'ci' { '40' } 'scratch' { '40' } 'pr' { '60' } 'review' { '180' } 'deploy' { '180' } default { '' } } }
    elseif ($eta -cnotmatch '^[0-9]+\z') { Die-C usage "--eta 只能是數字（分鐘）：$eta" }
    else {
        if ($kd -ceq 'time') { Die-C usage 'time 不用 --eta：時間到了就叫醒' }
        if ($eta.Length -gt 5 -or [long]$eta -lt 1) { Die-C usage "--eta 要 1 到 99999 分鐘：$eta" }; $m = [string][long]$eta
    }
    , @($kd, $ky, $m)
}
function Wait-Hm([string]$t) { [DateTimeOffset]::FromUnixTimeSeconds([long]$t).ToLocalTime().ToString('HH:mm') }   # HH:MM here
function Task-Wait([string]$f, [string]$k, $w, $ht) { # a wait line for action K (eta: time's own time, else now + the minutes, else none); its eta for people (as unix/kit's task_wait)
    $dl = ''; $s = ''; $now = [DateTimeOffset]::UtcNow.ToUnixTimeSeconds()
    if ($w[0] -ceq 'time') { $dl = $w[1]; $s = "，$(Wait-Hm $w[1]) 叫醒" }
    elseif ($w[2]) { $dl = [string]($now + [long]$w[2] * 60); $s = "，預計 $($w[2]) 分鐘內" }
    $n0 = [IO.Path]::GetFileNameWithoutExtension($f); Task-Unqueue $n0 $f (@("task:${n0}:act:$k") + @(Task-EvKeys $n0 $f @("$k")))   # (its old wait came, its wake still queued: not sent, #193)
    $om = ''; $mm = $false                                           # its wait before, and whether it came (as unix/kit's)
    foreach ($l in [IO.File]::ReadAllLines($f, $Utf8)) { $c = $l.Split("`t"); if ($c.Count -lt 6 -or $c[0] -cnotmatch '^[0-9]+\z') { continue }; $p0 = $c[5].Split('|')[0]
        if ($p0 -cnotmatch '^[0-9]+\z' -or [long]$p0 -ne [long]$k) { continue }; if ($c[1] -ceq 'wait') { $om = $c[4]; $mm = $false } elseif ($c[1] -ceq 'met') { $mm = $true } }
    Task-Add $f 'wait' "$($w[0]):$($w[1])" "$k|$dl" $ht[1] $ht[0] "$now"   # the line's time and the eta from one clock read
    if ($om -and $mm) { Task-Add $f 'notice' "行動 #$k 等的 $om 到了，改等 $($w[0]):$($w[1])" '' $ht[1] $ht[0] }   # (#188: what came, passed over with a new wait: seen on the card)
    if ($w[0] -ceq 'review') { Task-Add $f 'set' (Task-ShaT $w[1]) 'sent' $ht[1] $ht[0] }   # waiting for a review of it: the sha sent for review
    $e = Join-Path $TaskDir 'events.tsv'
    if ($w[0] -cin 'ci', 'scratch', 'review' -and (Test-Path -LiteralPath $e -PathType Leaf)) {   # its result came before this wait: met now, said (as unix/kit's)
        $r = ''; $rt = ''
        foreach ($l in [IO.File]::ReadAllLines($e, $Utf8)) { $c = $l.Split("`t"); if ($c.Count -ge 4 -and $c[1] -ceq $w[0] -and ($c[2].StartsWith($w[1], [StringComparison]::Ordinal) -or $w[1].StartsWith($c[2], [StringComparison]::Ordinal))) { $r = $c[3]; $rt = $c[0] } }
        if ($r -ceq 'ok' -or $r -ceq 'fail') {
            $ky = if ($w[1].Length -gt 7) { $w[1].Substring(0, 7) } else { $w[1] }
            Task-Add $f 'met' "設等待前就到了：$($w[0]) $ky $(Event-Word $r)（$(Wait-Hm $rt)）" "$k|$r" $ht[1] $ht[0]
            if ($w[0] -ceq 'review' -and $r -ceq 'ok') { Task-Add $f 'set' (Task-ShaT $w[1]) 'reviewed' $ht[1] $ht[0] }
            $s = "；已經$(Event-Word $r)了（$(Wait-Hm $rt)），不用等，現在就做" } }
    $s
}
function Task-Tree([string]$v) { if (Has-Command 'git') { $o = @(Git-Q rev-parse --verify --quiet "$v^{tree}"); if ($LASTEXITCODE -eq 0 -and $o.Count) { return [string]$o[0] } }; '' }   # its tree, git here (not known: empty)
function Task-ShaT([string]$v) { $t = Task-Tree $v; if ($t) { "$v $t" } else { $v } }   # a set sent|reviewed|live line's text: "sha tree"
function This-Machine { $m = Office-Get 'machine'; if ($m) { $m } else { Host-Short } }   # office.conf's machine=, else the host name
function Task-Sha([string]$v) { # @(sha, tree): a commit (7 to 40 hex; none: this folder's git HEAD), the whole sha when git here knows it; SHA:TREE: that tree; file:<hex>: a file's hash, no tree (as unix/kit's task_sha)
    if ($v.StartsWith('file:', [StringComparison]::Ordinal)) { $v = $v.Substring(5); if ($v -cnotmatch '^[0-9a-fA-F]+\z') { Die-C usage "file: 後面只能是十六進位：$v" }; if ($v.Length -lt 8) { Die-C usage "file: 後面至少 8 位：$v" }; return @(('file:' + $v.Substring(0, 8).ToLowerInvariant()), '') }
    $t = ''; if ($v.Contains(':')) { $t = $v.Substring($v.IndexOf(':') + 1); $v = $v.Substring(0, $v.IndexOf(':')); if ($t -cnotmatch '^[0-9a-f]+\z') { Die-C usage "tree 只能是十六進位：$t" } }
    $hg = Has-Command 'git'
    if (-not $v) { $o = @(if ($hg) { Git-Q rev-parse HEAD }); if (-not $hg -or $LASTEXITCODE -ne 0 -or $o.Count -eq 0) { Die-C no-git '這個資料夾不在 git repo 裡：給 sha（kit task set N sent <sha>）' }; $v = [string]$o[0] }
    if ($v -cnotmatch '^[0-9a-fA-F]{7,40}\z') { Die-C usage "sha 只能是 7 到 40 位的十六進位：$v" }
    $f = ''; if ($hg) { $o = @(Git-Q rev-parse --verify --quiet "$v^{commit}"); if ($LASTEXITCODE -eq 0 -and $o.Count) { $f = [string]$o[0] } }
    $v = $(if ($f) { $f } else { $v }).ToLowerInvariant(); @($v, $(if ($t) { $t } else { Task-Tree $v }))
}
function Task-Shas([string]$fd, [string]$p3, [string]$tre, [string]$fr, [string]$ff, [string]$mc, [string]$rd, [string]$hw) { # @{S1 T1 F1 FT1 Mc How} for kit task set N sent|reviewed|live (as unix/kit's task_shas)
    if (($mc -or $fr -or $rd) -and $fd -cne 'live') { Die-C usage '--machine、--from、--read 只給 live' }
    $how = $hw
    if ($rd) { if ($p3) { Die-C usage '給了 --read 就不給 sha' }; if ($ff) { Die-C usage '--read 不能跟 --file 一起' }; $how = 'read'
        $rp = [IO.Path]::Combine((Get-Location).Path, $rd)
        if (Test-Path -LiteralPath $rp -PathType Container) { $o = @(if (Has-Command 'git') { Git-Q -C $rp rev-parse --verify --quiet HEAD }); if ($LASTEXITCODE -ne 0 -or $o.Count -eq 0) { Die-C no-git "不是 git repo（或還沒有 commit）：$rd" }
            $p3 = [string]$o[0] + ':' + [string]@(Git-Q -C $rp rev-parse 'HEAD^{tree}')[0] }
        else { $ff = $rd } }
    if ($ff) { if ($p3) { Die-C usage '給了 --file 就不給 sha' }; if ($fr) { Die-C usage '--file 不能跟 --from 一起' }
        $fp = [IO.Path]::Combine((Get-Location).Path, $ff); if (-not (Test-Path -LiteralPath $fp -PathType Leaf)) { Die-C not_found "沒有這個檔（或讀不了）：$ff" }
        try { $hb = [Security.Cryptography.SHA256]::Create().ComputeHash([IO.File]::ReadAllBytes($fp)) } catch { Die-C not_found "沒有這個檔（或讀不了）：$ff" }
        $p3 = 'file:' + (-join ($hb[0..3] | ForEach-Object { $_.ToString('x2') })) }
    $a = Task-Sha $p3; $r = @{ S1 = $a[0]; T1 = $(if ($tre) { $tre } else { $a[1] }); F1 = ''; FT1 = ''; Mc = $mc }
    if ($fr) { $b = Task-Sha $fr; if ($b[0].StartsWith('file:')) { Die-C usage "--from 只能是 commit：$fr" }; $r.F1 = $b[0]; $r.FT1 = $b[1] }
    if ($fd -ceq 'live' -and -not $r.Mc) { $r.Mc = This-Machine }
    $r.How = $how; $r
}
function Task-AskWho([string]$n, [string]$f, [string]$k, $w, $ht) { # action K waits ask:<a tab or agent>: that one told who waits for its reply on what (as unix/kit's task_askwho)
    if ($w[0] -cne 'ask' -or (Test-Path -LiteralPath (Join-Path $PendDir $w[1]))) { return }
    $t = Task-AgentTab $w[1]
    if (-not $t) { if ($w[1] -cmatch '^t[0-9][0-9a-z]*\z') { $t = $w[1] } else { return } }
    if ($t -ceq $ht[0]) { return }
    $x = ''; $j = 0; foreach ($l in [IO.File]::ReadAllLines($f, $Utf8)) { $c = $l.Split("`t"); if ($c.Count -ge 5 -and $c[0] -cmatch '^[0-9]+\z' -and $c[1] -ceq 'act') { $j++; if ("$j" -ceq $k) { $x = $c[4]; break } } }
    $out = @(Task-Cards 'tabs' @($n)); $ch = if ($out.Count -gt 0) { [string]$out[0] } else { '' }
    $who = if ($ht[1]) { $ht[1] } elseif ($ht[0]) { $ht[0] } else { '有人' }
    [void](Task-Wake1 $n $f '' $t "告訴 $($w[1])：行動 #$k 在等它回" ('[#' + $(if ($ch) { "$ch #" }) + $n + "] $who 在等你回（行動 #$k）：$x（回答時：kit task say $n --kind reply --answers $k `"…`"；只回進度不加 --answers）") $ht "task:${n}:ask:$k")
}
function Task-Wake1([string]$n, [string]$f, [string]$ag, [string]$t, [string]$notice, [string]$msg, $ht, [string]$key) { # @(tab, sent): on task N a notice line
    # (extra AG), then MSG over hc to T (empty: the tab bound to AG), queued under KEY, 6 hours at most (as unix/kit's task_wake1)
    if (-not $t -and $ag) { $t = Task-AgentTab $ag }
    Task-Add $f 'notice' $notice $ag $ht[1] $ht[0]
    $ok = $false
    if ($t) {
        if ((Has-Command 'hc') -and (Tell-Send $t $msg $key '21600')) { $ok = $true } else { Warn "沒送到 ${t}（已經記在任務 #${n} 了）" }
    }
    , @($t, $ok)
}
# ---------- kit event: the one inlet for what an action waits for (as unix/kit's; README: kit event) ----------
function Event-Word([string]$r) { switch -CaseSensitive ($r) { 'ok' { '綠' } 'fail' { '紅' } default { $r } } }   # for people
function Event-Kinds { # the kinds ever sent, a,b, (as unix/kit's event_kinds)
    $f = Join-Path $TaskDir 'events.tsv'; $k = New-List
    if (Test-Path -LiteralPath $f -PathType Leaf) { foreach ($l in [IO.File]::ReadAllLines($f, $Utf8)) { $c = $l.Split("`t"); if ($c.Count -ge 2 -and $c[1] -and -not $k.Contains($c[1])) { $k.Add($c[1]) } } }
    @($k.ToArray() | ForEach-Object { "$_," }) -join ''
}
function Event-Card([string]$kd, [string]$ky, [string]$tk, [string]$note) { # the card an event no action waited for is about (as unix/kit's event_card); none: ''
    $m = [regex]::Match($note, '(?s).*[Tt]ask: *([0-9]+)'); $fromNote = if ($m.Success) { $m.Groups[1].Value } else { '' }
    foreach ($c in @($tk, $fromNote)) {
        if ($c -cnotmatch '^[0-9]{1,9}\z') { continue }
        $c = [string][long]$c; $f = Join-Path $TaskDir "$c.tsv"
        if ((Test-Path -LiteralPath $f -PathType Leaf) -and (Get-Item -LiteralPath $f).Length -gt 0) { return $c }
    }
    foreach ($c in @(Task-Ids)) {
        foreach ($l in [IO.File]::ReadAllLines((Join-Path $TaskDir "$c.tsv"), $Utf8)) {
            $e = $l.Split("`t"); if ($e.Count -lt 5 -or -not ($e[1] -ceq 'wait' -or ($e[1] -ceq 'set' -and $e.Count -ge 6 -and $e[5] -ceq 'event')) -or -not $e[4].StartsWith("${kd}:", [StringComparison]::Ordinal)) { continue }
            $x = $e[4].Substring($kd.Length + 1)
            if ($(if ($kd -cin 'ci', 'scratch', 'review') { $x.StartsWith($ky, [StringComparison]::Ordinal) -or $ky.StartsWith($x, [StringComparison]::Ordinal) } else { $x -ceq $ky })) { return [string]$c }
        }
    }
    ''
}
function Act-List([string]$s) { # @(its action numbers, each once, comma-joined, the first 10; $false: a word that is not one, or more than 10) (as unix/kit's act_list)
    $o = New-List; $ok = $true
    foreach ($w in ($s -split '[,#\s]+')) {
        if (-not $w) { continue }
        if ($w -cnotmatch '^[0-9]{1,4}\z' -or [int]$w -lt 1) { $ok = $false; continue }
        $k = [string][int]$w; if ($o.Contains($k)) { continue }; if ($o.Count -ge 10) { $ok = $false } else { $o.Add($k) }
    }
    , @(($o.ToArray() -join ','), $ok)
}
function Commit-Trail([string]$sha) { # @(its Task: trailer (a number), its Action: numbers (Act-List, the good ones)); git here (not known: '') (as unix/kit's commit_trail)
    if (-not (Has-Command 'git')) { return , @('', '') }
    $t = [string](@(Git-Q log -1 '--format=%(trailers:key=Task,valueonly)' $sha -- | ForEach-Object { $_ -replace '[ \r]', '' } | Where-Object { $_ -cmatch '^[0-9]{1,9}\z' }) | Select-Object -First 1)
    , @($t, (Act-List (@(Git-Q log -1 '--format=%(trailers:key=Action,valueonly)' $sha --) -join "`n"))[0])
}
function Cmd-Event($rest) { # kit event ci|scratch|pr|deploy|review|ask|on <key> <result> [--note "…"] [--task N] [--channel C] [--pr N] [--covers SHA,...] [--action K,...] [--into SHA] [--json] (as unix/kit's cmd_event)
    $use = '用法：kit event ci|scratch|pr|deploy|review|ask|on <鍵> <結果> [--note "說明"] [--task 編號] [--channel 頻道] [--pr 號碼] [--covers sha,sha] [--action 行動,行動] [--into sha] [--json]'
    $rest = @($rest | Where-Object { $null -ne $_ })
    $json = $false; foreach ($a in $rest) { if ([string]$a -ceq '--json') { $json = $true; $script:JsonOut = $true; break } }
    $pos = New-List; $note = ''; $tk = ''; $ec = ''; $pn = ''; $cv = ''; $ac = ''; $iv = ''; $ik = ''   # (checked here: $rest kept for the cards' machine)
    for ($i = 0; $i -lt $rest.Count; $i++) {
        $a = [string]$rest[$i]
        if ($a -ceq '--json') { continue }
        if ($a -cin '--note', '--task', '--channel', '--pr', '--covers', '--action', '--into') {
            if ($i + 1 -ge $rest.Count) { Die-C usage $use }; $v = [string]$rest[++$i]
            switch -CaseSensitive ($a) { '--note' { $note = $v } '--task' { $tk = $v } '--pr' { $pn = $v } '--covers' { $cv = $v } '--action' { $ac = $v } '--into' { $iv = $v } default { $ec = $v } }; continue
        }
        if ($a.StartsWith('-')) { Die-C usage $use }
        if ($pos.Count -ge 3) { Die-C usage $use }
        $pos.Add($a)
    }
    if ($pos.Count -ne 3) { Die-C usage $use }
    if ($pn) { if ($pos[0] -cne 'ci') { Die-C usage '--pr 只給 ci 事件用' }; if ($pn -cnotmatch '^[1-9][0-9]{0,8}\z') { Die-C usage "--pr 只能是 PR 號碼：$pn" } }
    $kd = [string]$pos[0]; if ($kd -cnotin 'ci', 'scratch', 'pr', 'deploy', 'review', 'ask', 'on') { Die-C usage "事件的種類只能是 ci、scratch、pr、deploy、review、ask、on：$kd" }
    $ky = Wait-Key $kd ([string]$pos[1]); $rs = [string]$pos[2]
    if ($rs -cnotmatch '^[a-z][a-z0-9_-]{0,19}\z') { Die-C usage '結果只能有小寫英文字母、數字、_、-，最多 20 個字（例如 ok、fail、merged、answered）' }
    if ($note) { $note = Task-Text $note $use }
    if ($tk) { if ($tk -cnotmatch '^[0-9]+\z') { Die-C usage "任務編號只能是數字：$tk" }; if ($tk.Length -gt 9) { Die-C usage "任務編號太長：$tk" } }
    if ($ec -and -not (Valid-Name $ec)) { Die-C usage "頻道名稱只能有小寫英文字母、數字、-：$ec" }
    $cs = @(); $cw = ''
    if ($cv) {                                                         # --covers: older commits CI did not test alone, in this run (who waits for them: woken by it)
        if ($kd -cne 'ci') { Die-C usage '--covers 只給 ci 事件用' }
        if ($cv -cnotmatch '^[0-9a-fA-F,]+\z') { Die-C usage "--covers 要 1 到 50 個 sha（用 , 隔開）：$cv" }
        $cs = @($cv.Split(',') | Where-Object { $_ } | ForEach-Object { Wait-Key 'ci' $_ }); $cw = (@($cs | ForEach-Object { $_.Substring(0, 7) })) -join '、'
        if ($cs.Count -lt 1 -or $cs.Count -gt 50) { Die-C usage "--covers 要 1 到 50 個 sha（用 , 隔開）：$cv" }
    }
    if ($iv) {                                                         # --into NEW: the branch's commit OLD became NEW (rebased, force-pushed): who waits for OLD waits for NEW (as unix/kit, #188)
        if (-not ($kd -cin 'ci', 'scratch' -and $rs -ceq 'merged')) { Die-C usage '--into 只給 ci、scratch 的 merged 用（舊 sha 換成新 sha）' }
        $ik = Wait-Key $kd $iv; if ($ik -ceq $ky) { Die-C usage "--into 跟原本的 sha 一樣：$iv" }
    }
    if ($ac) {                                                         # --action K,K: the commit's Action: (green: done), from the machine that read it
        if ($kd -cne 'ci') { Die-C usage '--action 只給 ci 事件用' }
        $al = Act-List $ac; if ($ac -cnotmatch '^[0-9,]+\z' -or -not $al[1] -or -not $al[0]) { Die-C usage "--action 只能是行動編號（用 , 隔開，最多 10 個）：$ac" }; $ac = $al[0]
    }
    $tt = ''; $ta = ''
    if ($kd -cin 'ci', 'scratch', 'review' -and (-not $tk -or ($kd -ceq 'ci' -and -not $ac))) {   # the commit's Task: N (and Action: K), when this folder's repo has it (here: the repo is here)
        $ct = Commit-Trail $ky; if (-not $tk) { $tt = $ct[0] }                      # (--task N given, as app-ci does: its Action: still read, when its Task: is that N)
        if ($ct[0] -and $kd -ceq 'ci' -and -not $ac -and (-not $tk -or [long]$tk -eq [long]$ct[0])) { $ta = $ct[1] }
    }
    if (-not $env:KIT_TASKS_HERE -and (Office-Get 'tasks')) {          # the cards are on another machine: kit event there
        $r = Task-Far (@('event') + $rest + $(if ($tt) { @('--task', $tt) }) + $(if ($ta) { @('--action', $ta) })); if ($r[0]) { [Console]::Out.WriteLine($r[0]) }
        return
    }
    if (-not $tk) { $tk = $tt }; if (-not $ac) { $ac = $ta }
    $dw = @()
    if ($kd -ceq 'pr' -and $rs -ceq 'deployed' -and -not $env:KIT_EVENT_SUB) {   # who waits for deploy:N (the release only) is woken too (as unix/kit; qt-app #50 #134)
        $dw = @(Task-Cards 'event' @(Task-Ids) $false 0 '' '' 7200 @('', '', '') @('deploy', $ky, ''))   # (some: the pr event below is not "none waited")
        $sv = @($script:JsonOut, $script:Quiet, $script:WarnOff, $script:DieThrow); $script:JsonOut = $false; $script:Quiet = $true; $script:WarnOff = $true; $script:DieThrow = $true; $env:KIT_EVENT_SUB = '1'
        try { $sa = @('deploy', $ky, 'deployed'); if ($note) { $sa += @('--note', $note) }; if ($tk) { $sa += @('--task', $tk) }; $null = Cmd-Event $sa } catch { } finally { $env:KIT_EVENT_SUB = $null; $script:JsonOut = $sv[0]; $script:Quiet = $sv[1]; $script:WarnOff = $sv[2]; $script:DieThrow = $sv[3] }
    }
    $pg = ($kd -ceq 'ci' -and $rs -cin 'queued', 'running', 'merged') -or ($kd -ceq 'scratch' -and $rs -cin 'queued', 'running', 'merged') -or [bool]$env:KIT_EVENT_PROG    # CI's progress (queued, running, merged into another run): not the end
    $nd = $kd -ceq 'pr' -and $rs -cin 'blocked', 'stale'              # a PR stuck (green but held by a label/WIP/draft, or idle): wake who waits, keep waiting
    $ht = Here-Tab
    try { Ensure-Dir $TaskDir } catch { }
    $lf = Join-Path $TaskDir 'events.tsv'
    try { [IO.File]::AppendAllText($lf, "$([DateTimeOffset]::UtcNow.ToUnixTimeSeconds())`t$kd`t$ky`t$rs`t$note`t$($ht[1])`t$($ht[0])$(if ($env:KIT_EVENT_FROM) { "`t$($env:KIT_EVENT_FROM)`t$(Host-Short)" })`n", $Utf8) } catch { Die-C no-write "寫不進 $lf" }   # an answer: where from, which machine
    $ls = @([IO.File]::ReadAllLines($lf, $Utf8))                       # kept: the newest 4000 (unwired: a kind sent once stays known a long time)
    if ($ls.Count -gt 5000) { Write-Text $lf (($ls[($ls.Count - 4000)..($ls.Count - 1)] -join "`n") + "`n") }
    $out = @(Task-Cards 'event' @(Task-Ids) $false 0 '' '' 7200 @('', '', '') @($kd, $ky, ''))
    foreach ($x in $cs) { $out += @(Task-Cards 'event' @(Task-Ids) $false 0 '' '' 7200 @('', '', '') @('ci', $x, '')) }
    if ($cs.Count) { $sn = @{}; $out = @($out | Where-Object { $c = ([string]$_).Split([char]31); $k = "$($c[0]):$($c[1])"; if ($sn.ContainsKey($k)) { $false } else { $sn[$k] = 1; $true } }) }   # (an action matched twice: once)
    if ($env:KIT_EVENT_CARD) { $out = @($out | Where-Object { ([string]$_).Split([char]31)[0] -ceq $env:KIT_EVENT_CARD }) }   # (Task-AskMet: this card only)
    if ($env:KIT_EVENT_ACTS) { $aw = ",$($env:KIT_EVENT_ACTS),"; $out = @($out | Where-Object { $aw.Contains(',' + ([string]$_).Split([char]31)[1] + ',') }) }   # (--answers K: those only)
    $pw = @{}
    if ($pn -and -not $pg) {                                           # --pr N: the PR's CI ended: who waits for pr:N is woken too (the wait stays: merged ends it)
        foreach ($x in @(Task-Cards 'event' @(Task-Ids) $false 0 '' '' 7200 @('', '', '') @('pr', $pn, ''))) { $c = ([string]$x).Split([char]31); $pw["$($c[0]):$($c[1])"] = 1; $out += $x }
    }
    $dk = if ($kd -cin 'ci', 'scratch', 'review') { $ky.Substring(0, 7) } else { $ky }; $w = Event-Word $rs
    if (-not $json) { Say "記下事件：$kd $dk $w" }
    $js = New-List; $gw = New-List; $gj = @{}
    foreach ($x in $out) {
        $c = ([string]$x).Split([char]31); $n = $c[0]; $j = $c[1]; $ag = $c[2]; $t = $c[3]; $xt = $c[4]; $ch = $c[5]
        $f = Join-Path $TaskDir "$n.tsv"
        if ($ik) {                                                     # --into: the wait moves to the new sha (a notice on the card; its result already in: met now) (as unix/kit)
            [void](Task-Wait $f $j @($kd, $ik, '60') $ht)
            Task-Add $f 'notice' "行動 #$j 等的 ${kd}:$($ky.Substring(0, 7)) 換成 $($ik.Substring(0, 7))（rebase 或 force push），改等 ${kd}:$($ik.Substring(0, 7))" '' $ht[1] $ht[0]
            $js.Add('{"id": ' + $n + ', "k": ' + $j + ', "agent": ' + (Json-OrNull $ag) + ', "tab": ' + (Json-OrNull $t) + ', "sent": false, "into": "' + $ik + '"}')
            if (-not $json) { Say ("  任務 #$n 行動 #${j}（" + $(if ($ag) { $ag } elseif ($t) { $t } else { '你' }) + "）：$xt→ 改等 $kd $($ik.Substring(0, 7))") }
            continue
        }
        if ($pg) {                                                     # progress: kept on the wait (a prog line), no thread line, no one woken
            Task-Add $f 'prog' $note "$j|$rs" $ht[1] $ht[0]
            $js.Add('{"id": ' + $n + ', "k": ' + $j + ', "agent": ' + (Json-OrNull $ag) + ', "tab": ' + (Json-OrNull $t) + ', "sent": false}')
            if (-not $json) { Say ("  任務 #$n 行動 #${j}（" + $(if ($ag) { $ag } elseif ($t) { $t } else { '你' }) + "）：$xt（記下進度）") }
            continue
        }
        Task-Add $f $(if ($nd -or $pw.ContainsKey("${n}:$j")) { 'prog' } else { 'met' }) $note "$j|$rs" $ht[1] $ht[0]
        if ($kd -ceq 'review' -and $rs -ceq 'ok') { Task-Add $f 'set' (Task-ShaT $ky) 'reviewed' $ht[1] $ht[0] }   # the sha reviewed OK, on the card
        $g = "$n`t$ag`t$t"; if (-not $gw.Contains($g)) { $gw.Add($g); $gj[$g] = New-List object }; $gj[$g].Add(@($j, $xt, $ch))
    }
    foreach ($g in $gw) {                                              # the actions of one card woken in one tab: one message (the event's key: a newer one of it replaces it)
        $c = $g.Split("`t"); $n = $c[0]; $ag = $c[1]; $t = $c[2]; $f = Join-Path $TaskDir "$n.tsv"; $ga = $gj[$g]; $ch = $ga[0][2]
        $who = if ($ag) { $ag } elseif ($t) { $t } else { '你' }
        $hn = ''; if ("${kd}:$rs" -ceq 'ci:ok') { $hn = if ($ga.Count -gt 1) { "。做完的照樣標：kit task act $n <行動> done --proof 'ci $dk 綠：<看到什麼>'" } else { "。做完了就標：kit task act $n $([string]$ga[0][0]) done --proof 'ci $dk 綠：<看到什麼>'" } }   # (#93: green, a done not forgotten)
        $wk = Task-Wake1 $n $f $ag $t "事件：$kd $dk $w → 叫醒 $who（行動 $((@($ga | ForEach-Object { $_[0] })) -join '、')）" ('[#' + $(if ($ch) { "$ch #" }) + $n + "] 等的事到了：$kd $dk $w" + $(if ($cw) { "（一起測了 $cw）" }) + $(if ($note) { "（$note）" }) + ' → 行動 ' + ((@($ga | ForEach-Object { '#' + $_[0] + '：' + $_[1] })) -join '；') + $hn) $ht "task:${n}:event:${kd}:$ky"
        foreach ($ge in $ga) {
            $js.Add('{"id": ' + $n + ', "k": ' + $ge[0] + ', "agent": ' + (Json-OrNull $ag) + ', "tab": ' + (Json-OrNull $wk[0]) + ', "sent": ' + $(if ($wk[1]) { 'true' } else { 'false' }) + '}')
            if (-not $json) { Say ("  任務 #$n 行動 #$($ge[0])（" + $(if ($ag) { $ag } elseif ($wk[0]) { $wk[0] } else { '你' }) + "）：$($ge[1])" + $(if ($wk[1]) { "（送給 $($wk[0])）" } else { '（沒送到）' })) }
        }
    }
    $md = $false
    if ("${kd}:$rs" -ceq 'ci:ok') {                                   # green: the commit's Action: K (and each --covers one's own Task:, Action:) done, as kit task act N K done
        foreach ($x in @(@($ky) + $cs)) {
            if ($x -ceq $ky) { $t = $tk; $a = $ac; $pf = 'commit' } else { $ct = Commit-Trail $x; $t = $ct[0]; $a = $ct[1]; $pf = "一起測的 $($x.Substring(0, 7))" }
            if ($t -cnotmatch '^[0-9]{1,9}\z') { continue }
            foreach ($k in @(([string]$a).Split(',') | Where-Object { $_ })) {   # (no such card or action, done already: kit task act says no, skipped)
                $sv = @($script:JsonOut, $script:Quiet, $script:WarnOff, $script:DieThrow, $env:KIT_TAB, $env:HC_TERMINAL_ID); $ok = $false
                $script:JsonOut = $false; $script:Quiet = $true; $script:WarnOff = $true; $script:DieThrow = $true; $env:KIT_TAB = $null; $env:HC_TERMINAL_ID = $null
                try { $null = Cmd-Task @('act', $t, $k, 'done', '--proof', "CI $dk 全綠（$pf 寫 Action: $k）"); $ok = $true } catch { } finally { $script:JsonOut = $sv[0]; $script:Quiet = $sv[1]; $script:WarnOff = $sv[2]; $script:DieThrow = $sv[3]; $env:KIT_TAB = $sv[4]; $env:HC_TERMINAL_ID = $sv[5] }
                if ($ok) { $md = $true; if (-not $json) { Say "  任務 #$([long]$t) 行動 #$k 做完了（commit 寫 Action: $k，CI 綠）" } }
            }
        }
    }
    $po = 'null'; $op = 'false'
    if ($js.Count -eq 0 -and $pg) { if (-not $json) { Say '  沒有行動在等：只記下來' } }   # (progress: no card, no channel)
    elseif ($js.Count -eq 0 -and ($env:KIT_EVENT_SUB -or $dw.Count -gt 0 -or $md)) { }   # (deploy from pr deployed: the pr event says it; it woke deploy:N; an Action: marked done: not "none")
    elseif ($js.Count -eq 0) {                                         # none waited: said where it belongs, not only kept
        $x = "事件：$kd $dk $w" + $(if ($note) { "（$note）" } else { ' ' }) + '— 沒有行動在等'
        if ($tk -and -not (Test-Path -LiteralPath (Join-Path $TaskDir "$([long]$tk).tsv") -PathType Leaf)) { Warn "沒有任務 #$([long]$tk)，改找別的" }
        $id = Event-Card $kd $ky $tk $note
        if ($id) {
            Task-Add (Join-Path $TaskDir "$id.tsv") 'notice' $x '' $ht[1] $ht[0]; $po = """card:$id"""
            if ($kd -ceq 'review' -and $rs -ceq 'ok') { Task-Add (Join-Path $TaskDir "$id.tsv") 'set' (Task-ShaT $ky) 'reviewed' $ht[1] $ht[0] }
            if (-not $json) { Say "  沒有行動在等：記在任務 #$id" }
        } elseif ($rs -ceq 'fail' -and $ec) {                         # a red no one waits for: a card the supervisor owns (a channel line is no one's)
            $ti = Office-Cut ($(if ($kd -ceq 'ci') { 'CI' } else { $kd }) + " 紅：$($ky.Substring(0, [Math]::Min(7, $ky.Length)))" + $(if ($note) { " $note" })); $tm = Task-Make $ti $ec; $f = $tm[1]
            Task-Add $f 'set' "${kd}:$ky" 'event' $ht[1] $ht[0]           # the next event of this key: this card (Event-Card)
            Task-Add $f 'reply' $(if ($note) { $note } else { $x }) '' $ht[1] $ht[0]
            $ob = Office-Boss; $b = if ($ob[1]) { $ob[0] } else { '' }
            if ($b) { $t = Task-AgentTab $b; Task-Add $f 'take' '' '' $b $t; if ($t) { Task-TakeTab $t $tm[0] } }
            Task-Add $f 'act' '看誰該修、派下去（CI 紅沒人在等）' "|$b" $ht[1] $ht[0]
            if ($b -and $t) {                                          # as kit office say
                $key = "task:$($tm[0]):$($script:TaskAt):$(@([IO.File]::ReadAllLines($f, $Utf8)).Count)"
                if (-not ((Has-Command 'hc') -and (Tell-Send $t ('[#' + $(if ($tm[2]) { "$($tm[2]) #" }) + $tm[0] + "] 沒人在等的紅：${ti}。看誰該修、派下去（kit task act $($tm[0]) … --agent …；kit task say $($tm[0]) --to …）。") $key))) { Warn "沒送到 ${t}（已經記在任務 #$($tm[0]) 了）" }
            }
            $po = """card:$($tm[0])"""; $op = 'true'
            if (-not $json) { Say ("  沒有行動在等：開了任務 #$($tm[0])" + $(if ($b) { "，交給主管 $b" })) }
        } elseif ($ec) {
            if ($Utf8.GetByteCount($x) -gt $PendMax) { $x = "事件：$kd $dk $w — 沒有行動在等" }
            $q = $script:Quiet; $script:Quiet = $true
            try { Cmd-Office @('say', '--channel', $ec, '--', $x) } finally { $script:Quiet = $q }
            $po = """channel:$ec"""
            if (-not $json) { Say "  沒有行動在等：在頻道 #$ec 跟主管說了" }
        } elseif (-not $json) { Say '  沒有行動在等，也找不到相關的任務：只記下來' }
    }
    if ($json) { Out-Json ('{"kind": ' + (Json-S $kd) + ', "key": ' + (Json-S $ky) + ', "result": ' + (Json-S $rs) + ', "matched": [' + ($js.ToArray() -join ', ') + '], "posted": ' + $po + ', "opened": ' + $op + '}') }
}
# ---------- commits on a task card: kit task check-commit (git's commit-msg hook, kit sync puts it in each channel repo) (as unix/kit) ----------
function Kit-Self($a) { # what kit ARGS (this kit.ps1) prints, its lines joined; it failed: $null
    $old = $ErrorActionPreference; $ErrorActionPreference = 'Continue'
    try { $o = (& (Get-Process -Id $PID).Path -NoProfile -ExecutionPolicy Bypass -File $PSCommandPath @a 2>$null | ForEach-Object { "$_" }) -join "`n"; $rc = $LASTEXITCODE } finally { $ErrorActionPreference = $old }
    if ($rc -eq 0) { $o.Trim() } else { $null }
}
# hc send to another tab names the card: [#channel #N] in front (PreToolUse: Claude's settings.json, kit codex-guard) (as unix/kit's task_sendcheck)
function Hc-SendTag([string]$s, [string]$tag) { # each "hc send [options] ADDRESS MESSAGE": TAG put at the start of its MESSAGE (as unix/kit's HC_SEND_AWK); none: $null
    $o = New-Object Text.StringBuilder; $n = 0
    while ($true) {
        $m = [regex]::Match($s, '(^|[;&|(`\s])hc[ \t]+send[ \t]+'); if (-not $m.Success) { break }
        [void]$o.Append($s.Substring(0, $m.Index + $m.Length)); $s = $s.Substring($m.Index + $m.Length); $a = $false
        while ($true) {
            $w = [regex]::Match($s, '^[^ \t]+[ \t]+'); if (-not $w.Success) { break }
            $t = $w.Value.TrimEnd(); [void]$o.Append($w.Value); $s = $s.Substring($w.Length)
            if ($t -cmatch '^--(key|if|ttl|on|timeout)$') { $v = [regex]::Match($s, '^[^ \t]+[ \t]+'); if ($v.Success) { [void]$o.Append($v.Value); $s = $s.Substring($v.Length) }; continue }
            if (-not $t.StartsWith('-')) { $a = $true; break }
        }
        if (-not $a) { continue }
        if ($s.Length -and ($s[0] -eq [char]34 -or $s[0] -eq [char]39)) { [void]$o.Append($s[0]).Append($tag); $s = $s.Substring(1) } else { [void]$o.Append("'" + $tag + "' ") }
        $n++
    }
    if ($n) { $o.ToString() + $s } else { $null }
}
function Hc-SendAt([string]$cmd) { # the command runs hc send where a command starts, not in quotes, a heredoc's lines or a comment (as unix/kit's HC_SEND_AT)
    $q = ''; $st = $true; $b = $false; $hs = @(); $hk = 0; $np = @()
    foreach ($ln in $cmd.Split("`n")) { $s = $ln -replace '\r$', ''; $L = $s.Length
        if ($hk -lt $hs.Count) { if (($s -replace '^\t+', '') -ceq $hs[$hk]) { $hk++ }; continue }   # (in a heredoc: only its end marker)
        if (-not $q -and -not $b) { $st = $true }; $b = $false; $i = 0
        while ($i -lt $L) { $c = [string]$s[$i]
            if ($q -ceq "'") { $j = $s.IndexOf([char]39, $i); if ($j -lt 0) { break }; $i = $j + 1; $q = ''; continue }
            if ($q -ceq '"') { if ($c -ceq '\') { $i++ } elseif ($c -ceq '"') { $q = '' }; $i++; continue }
            if ($st -and ($c -ceq ' ' -or $c -ceq "`t")) { $i++; continue }
            if ($st) { $st = $false; $r = $s.Substring($i, [Math]::Min(1000, $L - $i))
                while (($m = [regex]::Match($r, '^((sudo|env|command|exec|then|do|else|[{])[ \t]+|[A-Za-z_][A-Za-z0-9_]*=("([^"\\]|\\.)*"|''[^'']*''|[^ \t;&|()"'']*)[ \t]+)')).Success) { $r = $r.Substring($m.Length) }
                if ($r -cmatch '^hc[ \t]+send[ \t]') { return $true } }
            if ($c -ceq '\') { $i++; if ($i -ge $L) { $b = $true } }
            elseif ($c -ceq "'" -or $c -ceq '"') { $q = $c }
            elseif ($c -ceq '#' -and ($i -eq 0 -or [string]$s[$i - 1] -cmatch '[ \t;&|(]')) { break }
            elseif ($c -ceq '<' -and $i + 1 -lt $L -and [string]$s[$i + 1] -ceq '<') { if ($i + 2 -lt $L -and [string]$s[$i + 2] -ceq '<') { $i += 2 }
                else { $r = $s.Substring($i + 2); $m = [regex]::Match($r, '^-?[ \t]*'); $i += 1 + $m.Length; $r = $r.Substring($m.Length)
                    $m = [regex]::Match($r, '^(''[^'']*''|"[^"]*"|[^ \t;&|<>()]+)'); if ($m.Success) { $np += ($m.Value -replace '["''\\]', ''); $i += $m.Length } } }
            elseif ($c -cmatch '[;&|(`]') { $st = $true }
            $i++ }
        if ($np.Count) { $hs = $np; $hk = 0; $np = @() } }
    $false
}
function Task-SendCheck([string]$mode, [string]$in) { # what the hook says about a Bash command that runs hc send (nothing: fine)
    if ((Str-Of 'tool_name' $in) -cne 'Bash') { return }
    $j = $null; try { $j = $in | ConvertFrom-Json } catch { return }
    $ti = $j.PSObject.Properties['tool_input']; if (-not $ti) { return }; $ti = $ti.Value; $cmd = [string]$(if ($ti.PSObject.Properties['command']) { $ti.command })
    if (-not (Hc-SendAt $cmd)) { return }
    $ht = Here-Tab
    if ($cmd.Contains('[#') -or $cmd.Contains('[無卡]') -or $cmd -cmatch '#[0-9]') { Send-Log $ht[0] 'own'; return }   # [#channel #N], [#channel] (a reply), [無卡] (said: no card), #N: fine (kept: kit office metrics)
    if (-not $ht[0]) { return }                                      # (not a tab of the office)
    $x = Kit-Self @('task', 'mine'); if ($null -eq $x) { return }    # (the cards not reachable: let through)
    $cs = @($x.Split("`n") | Where-Object { $_ } | ForEach-Object { , ([string]$_).Split("`t") })
    if ($cs.Count -eq 1) { $c = $cs[0]; $tag = '[' + $(if ($c[1]) { "#$($c[1]) " }) + "#$($c[0])]"
        $u = if ($mode -ceq 'claude') { Hc-SendTag $cmd "$tag " } else { $null }
        if ($null -ne $u) {
            $r = ''; foreach ($f in 'description', 'timeout', 'run_in_background', 'dangerouslyDisableSandbox') { $pp = $ti.PSObject.Properties[$f]
                if ($pp -and $null -ne $pp.Value) { $v = $pp.Value; $r += ", `"$f`": " + $(if ($v -is [string]) { Json-S $v } elseif ($v -is [bool]) { if ($v) { 'true' } else { 'false' } } else { "$v" }) } }
            [Console]::Out.Write('{"hookSpecificOutput": {"hookEventName": "PreToolUse", "updatedInput": {"command": ' + (Json-S $u) + $r + '}, "additionalContext": ' + (Json-S "kit 在 hc send 的訊息前補了 $tag（這格手上的卡 #$($c[0]) $($c[2])）：交代的事對到卡") + "}}`n"); Send-Log $ht[0] 'auto'; return }
        $why = "hc send 的訊息要標是哪張卡：在訊息最前面加 $tag（這格手上的卡 #$($c[0]) $($c[2])）再送"
    } elseif ($cs.Count -eq 0) { $why = 'hc send 交代事情要對到任務卡，這格手上沒有卡：先 kit task new "…" --channel <頻道> 或 kit task take N，再在訊息最前面加 [#頻道 #N]；純回覆、確認，加 [#頻道] 就好；跟卡無關的，訊息開頭寫 [無卡]' }
    else { $why = 'hc send 的訊息要標是哪張卡，這格手上有：' + (@($cs | ForEach-Object { "#$($_[0]) $($_[2])" }) -join '、') + '；在訊息最前面加 [#頻道 #N] 選一張' }
    Send-Log $ht[0] 'deny'
    [Console]::Out.Write('{"hookSpecificOutput": {"hookEventName": "PreToolUse", "permissionDecision": "deny", "permissionDecisionReason": ' + (Json-S $why) + "}}`n")
}
function Stop-Commits([string]$since, [string]$me) { # how many commits HEAD here has after SINCE with no card (Task: N, or Herdr: naming another tab: not counted) (as unix/kit's stop_commits)
    $old = $ErrorActionPreference; $ErrorActionPreference = 'Continue'
    try { $o = (& git log HEAD "--since=@$since" '--format=%x01%ct%n%B' 2>$null) -join "`n" } catch { $o = '' } finally { $ErrorActionPreference = $old }
    $c = 0
    foreach ($r in "$o".Split([char]1)) { $L = $r.Split("`n"); if (-not $r.Trim() -or -not ($L[0].Trim() -match '^[0-9]+$') -or [long]$L[0].Trim() -le [long]$since) { continue }
        $mine = $true; foreach ($l in $L) { if ($l -cmatch '^Herdr:[ \t]*([^ \t].*)$') { $mine = (($Matches[1].TrimEnd() -replace '^.*/', '') -ceq $me) } }
        if ($L | Where-Object { $_ -cmatch '^Task:[ \t]*[0-9]' }) { $mine = $false }   # (it names a card)
        if ($mine) { $c++ } }
    $c
}
function Task-CheckCommit($a) { # the message (file A[0]) names a card not done (a line Task: N); merge, revert, fixup, KIT_CI=1: let through (as unix/kit's task_check_commit)
    $a = @($a | Where-Object { $null -ne $_ })
    if ($a.Count -ne 1 -or -not (Test-Path -LiteralPath $a[0] -PathType Leaf)) { Die-C usage '用法：kit task check-commit <commit 訊息檔>' }
    if ($env:KIT_CI -ceq '1') {                                     # anyone can set it: each use kept, kit-ci.log (as unix/kit's)
        $sj = ''; foreach ($l in [IO.File]::ReadAllText((Resolve-Path -LiteralPath $a[0]).ProviderPath, $Utf8).Split("`n")) { $l = $l.TrimEnd("`r"); if ($l.Trim() -and -not $l.StartsWith('#', $Ord)) { $sj = $(if ($l.Length -gt 120) { $l.Substring(0, 120) } else { $l }); break } }
        $rp = ''; if (Has-Command 'git') { $o = @(Git-Q rev-parse --show-toplevel); if ($LASTEXITCODE -eq 0 -and $o.Count) { $rp = [string]$o[0] } }
        $tb = if ($env:KIT_TAB) { $env:KIT_TAB } else { [string]$env:HC_TERMINAL_ID }
        try { [IO.File]::AppendAllText((Join-Path $KitConf 'kit-ci.log'), "$([DateTimeOffset]::UtcNow.ToUnixTimeSeconds())`t$tb`t$([Environment]::UserName)@$(Host-Short)`t$rp`t$sj`n", (New-Object Text.UTF8Encoding $false)) } catch {}
        return }
    $n = ''; $first = $true; $acl = New-List
    foreach ($l in [IO.File]::ReadAllText((Resolve-Path -LiteralPath $a[0]).ProviderPath, $Utf8).Split("`n")) {
        if ($l -cmatch '^# -+ >8 -+$') { break }; if ($l.StartsWith('#', $Ord)) { continue }
        if ($first -and $l.Trim()) { $first = $false; if ($l -cmatch '^(Merge|Revert|fixup!|squash!|amend!) ') { return } }
        $l = $l.TrimEnd("`r"); if ($l -cmatch '^Task:[ \t]*#?([0-9]+)[ \t]*$') { $n = $Matches[1] }
        if ($l -cmatch '^Action:[ \t]*(.*)$') { $acl.Add($Matches[1]) }
    }
    if (-not $n) { $c = ''; try { $c = Task-Chan } catch { }; Die-C usage "這個 commit 沒有對到任務卡：先 kit task new `"…`" --channel $(if ($c) { $c } else { '<這個 repo 的頻道>' })，或用已有的卡（kit task list），在 commit 訊息最後加一行 Task: N" }
    $old = $ErrorActionPreference; $ErrorActionPreference = 'Continue'
    try { $o = (& (Get-Process -Id $PID).Path -NoProfile -ExecutionPolicy Bypass -File $PSCommandPath task show $n --json 2>$null | ForEach-Object { "$_" }) -join "`n"; $rc = $LASTEXITCODE } finally { $ErrorActionPreference = $old }
    if ($rc -ne 0) {
        if ($o.Contains('"code": "not_found"')) { Die-C not_found "任務卡 #$n 不存在：開新卡（kit task new `"…`"）或用已有的卡，改 commit 訊息的 Task: 那行" }
        $m = if ($o -cmatch '"message": "([^"]*)"') { $Matches[1] } else { '' }; Warn "問不到任務卡 #$n（$m），先放行"; return
    }
    $oa = ''; $oi = $o.IndexOf('"acts": [', [StringComparison]::Ordinal); if ($oi -ge 0) { $oa = $o.Substring($oi + 9); $o = $o.Substring(0, $oi) }   # (the card's own state: each action's now has one too)
    if ($o.Contains('"state": "done"')) { Die-C usage "任務卡 #$n 已經做完了：開新卡（kit task new `"…`"）或用還在做的卡，改 commit 訊息的 Task: 那行" }
    if (($acl -join '').Trim()) {                                     # Action: K (CI green: K marked done, Cmd-Event): each an action of the card, not done
        $al = Act-List ($acl -join "`n"); if (-not $al[1]) { Die-C usage "Action: 那行只能寫任務卡 #$n 的行動編號（1 到 4 位數字，用 , 或空白隔開，最多 10 個）：$($acl -join ' ')" }
        $mi = $oa.IndexOf('], "meets": [', [StringComparison]::Ordinal); if ($mi -ge 0) { $oa = $oa.Substring(0, $mi) }
        foreach ($k in @($al[0].Split(',') | Where-Object { $_ })) {
            $p = $oa.IndexOf("{`"k`": $k, `"text`": ", [StringComparison]::Ordinal)
            if ($p -lt 0) { Die-C not_found "任務卡 #$n 沒有行動 #${k}：改 commit 訊息的 Action: 那行（kit task show $n 看有哪些）" }
            $r = $oa.Substring($p); $q = $r.IndexOf(', "done": ', [StringComparison]::Ordinal)
            if ($q -ge 0 -and $r.Substring($q + 10).StartsWith('true', [StringComparison]::Ordinal)) { Die-C usage "任務卡 #$n 的行動 #$k 已經做完了：改 commit 訊息的 Action: 那行" }
        }
    }
}
function Commit-Repos { # @(name, folder) of each channel repo (kit channel's repos=) found here: ~/NAME, ~/src/NAME, ~/code/NAME, ~/git/NAME, ~/projects/NAME.
    # The cards on another machine (tasks=): its channels, asked once a day ($KitConf/cache/chan-repos) (as unix/kit's commit_repos)
    $f = Join-Path (Join-Path $KitConf 'cache') 'chan-repos'
    $rs = if (-not (Office-Get 'tasks') -or $env:KIT_TASKS_HERE) { @(foreach ($c in @(Chan-Conf)) { $c[1].Split(',') }) } else {
        if (-not (Test-Path -LiteralPath $f -PathType Leaf) -or ([DateTime]::UtcNow - [IO.File]::GetLastWriteTimeUtc($f)).TotalMinutes -ge 1440) {
            $old = $ErrorActionPreference; $ErrorActionPreference = 'Continue'
            try { $o = (& (Get-Process -Id $PID).Path -NoProfile -ExecutionPolicy Bypass -File $PSCommandPath channel list --json 2>$null | ForEach-Object { "$_" }) -join "`n" } finally { $ErrorActionPreference = $old }
            $l = @([regex]::Matches($o, '"repos": \[([^\]]*)\]') | ForEach-Object { [regex]::Matches($_.Groups[1].Value, '"([^"]*)"') | ForEach-Object { $_.Groups[1].Value } })
            try { Ensure-Dir (Split-Path -Parent $f); [IO.File]::WriteAllText($f, (($l -join "`n") + "`n"), $Utf8) } catch { }
        }
        @(if (Test-Path -LiteralPath $f -PathType Leaf) { [IO.File]::ReadAllText($f, $Utf8).Split("`n") })
    }
    $seen = @{}
    foreach ($r in $rs) {
        $r = $r.Trim(); if (-not $r -or $seen.ContainsKey($r) -or -not (Valid-Name $r)) { continue }; $seen[$r] = 1
        foreach ($b in @($UserHome, (Join-Path $UserHome 'src'), (Join-Path $UserHome 'code'), (Join-Path $UserHome 'git'), (Join-Path $UserHome 'projects'))) {
            $d = Join-Path $b $r; if (Test-Path -LiteralPath (Join-Path $d '.git')) { , @($r, $d) }
        }
    }
}
$script:CommitHook = @'
#!/bin/sh
# kit: commit-msg (kit sync put it): the commit names a task card (kit task check-commit). The hook that was here before
# kit came, commit-msg.pre-kit, runs first.
if [ -x "$0.pre-kit" ]; then "$0.pre-kit" "$@"; r=$?; if [ $r != 0 ]; then exit $r; fi; fi
if command -v kit >/dev/null 2>&1; then exec kit task check-commit "$1"; fi
if command -v kit.cmd >/dev/null 2>&1; then exec kit.cmd task check-commit "$1"; fi
exit 0
'@.Replace("`r", '')
function Commit-HooksPut { # (kit sync) the commit-msg hook of each channel repo here (core.hooksPath: there); one there already, not kit's: moved to
    # commit-msg.pre-kit (it runs first); one in git (a tracked hooks folder): left, said (as unix/kit's commit_hooks_put)
    foreach ($x in @(Commit-Repos)) {
        $r = $x[0]; $d = $x[1]
        $hd = "$(@(Git-Q -C $d config core.hooksPath) -join '')".Trim()
        if ($hd) { if ($hd.StartsWith('~/', $Ord)) { $hd = Join-Path $UserHome $hd.Substring(2) } elseif (-not [IO.Path]::IsPathRooted($hd)) { $hd = Join-Path $d $hd } }
        else { $g = "$(@(Git-Q -C $d rev-parse --git-common-dir) -join '')".Trim(); if (-not $g) { continue }; if (-not [IO.Path]::IsPathRooted($g)) { $g = Join-Path $d $g }; $hd = Join-Path $g 'hooks' }
        $h = Join-Path $hd 'commit-msg'
        if ((Test-Path -LiteralPath $h -PathType Leaf) -and ([IO.File]::ReadAllText($h) -cmatch '(?m)^# kit: commit-msg')) { continue }
        if (Test-Path -LiteralPath $h -PathType Leaf) { [void](Git-Q -C $d ls-files --error-unmatch $h); if ($LASTEXITCODE -eq 0) { Warn "$d：commit-msg 鉤子在 git 裡（$h），kit 不動它：在裡面加一行 kit task check-commit `"`$1`""; continue } }
        try {
            Ensure-Dir $hd
            if (Test-Path -LiteralPath $h) { Move-Item -LiteralPath $h -Destination "$h.pre-kit" -Force }
            [IO.File]::WriteAllText($h, $script:CommitHook + "`n", (New-Object Text.UTF8Encoding $false))
            if (-not $script:OnWindows) { & chmod +x $h }
            Say "kit：$r 的 commit 要對到任務卡（commit-msg 鉤子：$h）"
        } catch { Warn "$d：commit-msg 鉤子裝不上：$($_.Exception.Message)" }
    }
}
function Commit-Rate { # @(repo, with Task, all) of yesterday's commits (this machine's day; all branches, merges not counted) in each channel repo here,
    # worked out once a day ($TaskDir/commits-<day>.tsv) (as unix/kit's commit_rate)
    $y = (Get-Date).AddDays(-1).ToString('yyyy-MM-dd'); $t = (Get-Date).ToString('yyyy-MM-dd'); $f = Join-Path $TaskDir "commits-$y.tsv"
    if (-not (Test-Path -LiteralPath $f -PathType Leaf)) {
        $rows = New-List; $seen = @{}
        foreach ($x in @(Commit-Repos)) {
            if ($seen.ContainsKey($x[0])) { continue }; $seen[$x[0]] = 1
            $o = (@(Git-Q -C $x[1] log --all --no-merges "--since=$y 00:00" "--until=$t 00:00" '--format=%x01%B') -join "`n")
            $a = 0; $n = 0
            foreach ($c in $o.Split([char]1)) { if (-not $c) { continue }; $a++; if ($c -cmatch '(?m)^Task:[ \t]*#?[0-9]+[ \t]*\r?$') { $n++ } }
            $rows.Add("$($x[0])`t$n`t$a")
        }
        try { Ensure-Dir $TaskDir; [IO.File]::WriteAllText($f, $(if ($rows.Count) { ($rows.ToArray() -join "`n") + "`n" } else { '' }), $Utf8) } catch { }
    }
    @(if (Test-Path -LiteralPath $f -PathType Leaf) { [IO.File]::ReadAllText($f, $Utf8).Split("`n") | Where-Object { $_ } })
}
function Cmd-Task($rest) { # kit task new|list|show|say|set|take|done|act|meet|stopcheck ... (as unix/kit's cmd_task)
    $use = '用法：kit task new "一句話" [--channel 頻道 [--from-msg 訊息編號]] [--to agent] [--private] [--json] | kit task list [--all] [--find 字] [--json] | kit task show <編號> [--json] | kit task say <編號> "話" [--kind reply|fyi|notice] [--answers 行動,行動] [--page 說明頁]... [--to agent] [--on 機器] [--json] | kit task set <編號> state|channel|title|goal|verify|why|bounds <值> | kit task set <編號> sent|reviewed|live [sha|--file 檔|--read repo或檔] [--from sha] [--machine 機器] [--on 機器] | kit task take <編號> [--off] | kit task done <編號> "下次怎麼改" --proof "跑了什麼、看到什麼" [--all] | kit task goal <編號> --owner agent --due HH:MM|"YYYY-MM-DD HH:MM" --when "完成條件" | kit task act <編號> "行動" [--agent agent] [--after 行動編號]... [--wait 種類:鍵 [--eta 分鐘]] [--json] | kit task act <編號> <行動編號> --wait 種類:鍵 [--eta 分鐘] [--json] | kit task act <編號> <行動編號> done --proof "跑了什麼、看到什麼" [--json] | kit task act <編號> <行動編號> drop --why "為什麼不做" [--json] | kit task act <編號> <行動編號> --agent agent [--json] | kit task meet <編號> --with agent,agent... "題目" [--json] | kit task meet <編號> --close "結論" [--json] | kit task meet <編號> [--step 1-4] [--option "做法"]... [--recommend 第幾個] [--json] | kit task stopcheck [--hook] [--json]'
    $rest = @($rest | Where-Object { $null -ne $_ }); $sub = if ($rest.Count -gt 0) { [string]$rest[0] } else { '' }
    $rest = @(if ($rest.Count -gt 1) { $rest[1..($rest.Count - 1)] })
    $script:PG = New-List                                             # (say --page)
    if ($sub -ceq 'check-commit') { Task-CheckCommit $rest; return }
    if ($sub -ceq 'sendcheck') { $x = switch -CaseSensitive ($rest -join ' ') { '--hook' { 'claude' } '--deny' { 'deny' } default { Die-C usage '用法：kit task sendcheck --hook|--deny' } }; Task-SendCheck $x (Read-Stdin); return }
    $on = ''; $pre = New-List; for ($i = 0; $i -lt $rest.Count; $i++) {   # --on M: the cards are on M (a tab there asked you)
        if ([string]$rest[$i] -ceq '--') { for (; $i -lt $rest.Count; $i++) { $pre.Add($rest[$i]) }; break }
        if ([string]$rest[$i] -ceq '--on') { if ($i + 1 -ge $rest.Count) { Die-C usage $use }; $on = [string]$rest[++$i]; continue }
        $pre.Add($rest[$i]) }
    $rest = @($pre.ToArray())
    if ($on -and $on -cnotmatch '^[A-Za-z0-9_][A-Za-z0-9._-]*\z') { Die-C usage "--on 只能是 hc 的機器名稱：$on" }
    $json = $false; foreach ($a in $rest) { if ([string]$a -ceq '--') { break }; if ([string]$a -ceq '--json') { $json = $true; $script:JsonOut = $true; break } }
    $all = $false; $find = ''; $ch = ''; $to = ''; $priv = $false; $kind = 'reply'; $ans = ''; $off = $false; $dd = $false; $pos = New-List; $aft = New-List; $wi = ''; $cl = $false; $hook = $false; $wt = ''; $eta = ''; $fm = ''; $mst = ''; $mc = ''; $tre = ''; $fr = ''; $ff = ''; $rd = ''; $hw = ''; $mop = New-List; $mrc = ''; $pf = $null; $wy = $null; $og = ''; $od = ''; $ow = ''
    for ($i = 0; $i -lt $rest.Count; $i++) {
        $a = [string]$rest[$i]
        if (-not $dd) {
            $sa = "${sub}:$a"
            if ($sa -cin 'new:--json', 'list:--json', 'show:--json', 'say:--json', 'act:--json', 'meet:--json') { continue }
            if ($sa -ceq 'meet:--close') { $cl = $true; continue }
            if ($sa -cin 'meet:--step', 'meet:--option', 'meet:--recommend') {
                if ($i + 1 -ge $rest.Count) { Die-C usage $use }
                $v = [string]$rest[++$i]; if ($a -ceq '--step') { $mst = $v } elseif ($a -ceq '--recommend') { $mrc = $v } else { $mop.Add((Task-Text $v $use)) }; continue
            }
            if ($sa -cin 'stopcheck:--json', 'page:--json') { continue }
            if ($sa -ceq 'stopcheck:--hook') { $hook = $true; continue }
            if ($sa -cin 'list:--all', 'done:--all') { $all = $true; continue }
            if ($sa -ceq 'new:--private') { $priv = $true; continue }
            if ($sa -ceq 'take:--off') { $off = $true; continue }
            if ($sa -cin 'set:--from', 'set:--file', 'set:--read', 'set:--how') { if ($i + 1 -ge $rest.Count) { Die-C usage $use }; $v = [string]$rest[++$i]
                switch -CaseSensitive ($a) { '--from' { $fr = $v } '--file' { $ff = $v } '--read' { $rd = $v } default { if ($v -cne 'read') { Die-C usage "--how 只能是 read" }; $hw = $v } }; continue }   # (--how read: read on the machine that sends it to the cards)
            if ($sa -cin 'set:--machine', 'set:--tree') {
                if ($i + 1 -ge $rest.Count) { Die-C usage $use }; $v = [string]$rest[++$i]
                if ($a -ceq '--machine') { if ($v -cnotmatch '^[A-Za-z0-9_][A-Za-z0-9._-]*\z') { Die-C usage "--machine 只能是機器名稱：$v" }; $mc = $v } else { if ($v -cnotmatch '^[0-9a-f]+\z') { Die-C usage "tree 只能是十六進位：$v" }; $tre = $v }; continue   # (--tree: as a far set sends it)
            }
            if ($sa -cin 'done:--proof', 'act:--proof', 'act:--why', 'goal:--owner', 'goal:--due', 'goal:--when') {
                if ($i + 1 -ge $rest.Count) { Die-C usage $use }; $v = [string]$rest[++$i]
                switch -CaseSensitive ($a) { '--proof' { $pf = $v } '--why' { $wy = $v } '--owner' { $og = Addr-Here $v } '--due' { $od = $v } default { $ow = $v } }; continue
            }
            if ($sa -ceq 'say:--page') { if ($i + 1 -ge $rest.Count) { Die-C usage $use }; Page-Arg ([string]$rest[++$i]); continue }   # a page or design for the card (#180)
            if ($sa -cin 'list:--find', 'new:--channel', 'new:--from-msg', 'new:--to', 'say:--to', 'say:--kind', 'say:--answers', 'act:--agent', 'act:--after', 'act:--wait', 'act:--eta', 'meet:--with') {
                if ($i + 1 -ge $rest.Count) { Die-C usage $use }
                $v = [string]$rest[++$i]
                switch -CaseSensitive ($a) { '--answers' { if ($v -cnotmatch '^[0-9]+(,[0-9]+)*\z') { Die-C usage "--answers 只能是行動編號（幾個用 , 隔開）：$v" }; $ans = $v } '--find' { $find = $v } '--from-msg' { $fm = $v } '--with' { $wi = Addr-Here $v } '--wait' { $wt = $v } '--eta' { $eta = $v } '--channel' { $ch = $v } '--to' { $to = Addr-Here $v } '--agent' { $to = Addr-Here $v } '--after' { if ($v -cnotmatch '^[0-9]+\z') { Die-C usage "行動編號只能是數字：$v" }; $aft.Add($v) } default { $kind = $v } }; continue
            }
            if ($a -ceq '--') { $dd = $true; continue }                  # after --: words (they may start with -)
            if ($a.StartsWith('-')) { Die-C usage $use }
        }
        $pos.Add($a)
    }
    $p = $pos.ToArray(); $np = $p.Count
    $w1 = if ($np -gt 1) { $p[1..($np - 1)] -join ' ' } else { '' }; $w2 = if ($np -gt 2) { $p[2..($np - 1)] -join ' ' } else { '' }
    if ($null -ne $pf -and $sub -cne 'done' -and -not ($np -eq 3 -and $p[2] -ceq 'done')) { Die-C usage $use }   # --proof: only on a done
    if ($null -ne $wy -and -not ($np -eq 3 -and $p[2] -ceq 'drop')) { Die-C usage $use }   # --why: only on a drop
    if ($sub -ceq 'act' -and $np -eq 3 -and $p[2] -ceq 'drop' -and -not $dd) { $wyt = Task-Why ([string]$wy) $use }   # (a drop: its reason checked here, before it is sent to the cards' machine)
    if ($null -ne $pf) { Proof-Ev $pf }                                 # (its files: here, before it is sent to the cards' machine)
    if ($on -and $on -cne (Office-Get 'machine')) { $script:TaskOn = $on }   # (--on this machine itself: here)
    $far = -not $env:KIT_TASKS_HERE -and ($script:TaskOn -or (Office-Get 'tasks'))   # the cards are on another machine: kit task there
    if ($far -and $sub -cne 'stopcheck') {
        if ($sub -ceq 'set' -and $np -le 3 -and $np -ge 2 -and $p[1] -cin 'sent', 'reviewed', 'live' -and -not ($rd -and $script:TaskOn)) { $r = Task-Shas $p[1] $(if ($np -gt 2) { $p[2] } else { '' }) $tre $fr $ff $mc $rd $hw   # (the sha, its tree, a file's hash read here)
            $rest = @($p[0], $p[1], ($r.S1 + $(if ($r.T1) { ':' + $r.T1 }))); if ($r.F1) { $rest += '--from', ($r.F1 + $(if ($r.FT1) { ':' + $r.FT1 })) }; if ($p[1] -ceq 'live') { $rest += '--machine', $r.Mc }; if ($r.How) { $rest += '--how', $r.How } }
        if ($sub -ceq 'say' -and $script:PG.Count) {                     # a page here: this machine's, there
            $o = New-List; for ($k = 0; $k -lt $rest.Count; $k++) { if ([string]$rest[$k] -ceq '--page') { $k++; continue }; $o.Add([string]$rest[$k]) }
            foreach ($pp in $script:PG) { $o.Add('--page'); $o.Add($(if ($pp -cmatch '^(https?://|[a-z0-9][a-z0-9-]+:(/|[A-Za-z]:))') { $pp } else { "$(Office-Get 'machine'):$pp" })) }
            $rest = $o.ToArray()
        }
        $r = Task-Far (@('task', $sub) + $rest)                          # (new: this folder's channel worked out there, KIT_REPO)
        if ($r[0]) { [Console]::Out.WriteLine($r[0]) }
        if ($sub -cin 'take', 'done' -and $r[1] -and $np -gt 0) {      # this tab's tab.tsv here: its task (kit note, stopcheck)
            $k = [string][long]$p[0]
            if ($sub -ceq 'take' -and -not $off) { Task-TakeTab $r[1] $k } elseif ((Tab-Get (Tab-Dir $r[1]) 'task') -ceq $k) { Task-TakeTab $r[1] '' }
        }
        return
    }
    switch -CaseSensitive ($sub) {
        'new' {
            $tx = Task-Text ($p -join ' ') $use
            if ($ch -and -not (Valid-Name $ch)) { Die-C usage "頻道名稱只能有小寫英文字母、數字、-：$ch" }
            if ($to -and -not (Task-Who $to)) { Die-C usage "agent 名稱只能有小寫英文字母、數字、-（別台的格子：機器/格子）：$to" }
            if ($to -and -not (Task-Reach $to)) { Die-C usage "叫不到 ${to}：這台的 hc 沒有這一格$($script:KrHint)（別台的格子寫 機器/格子）" }
            $m = $null; if ($fm) { if (-not $ch) { Die-C usage '--from-msg 要跟 --channel 一起給（哪個頻道的訊息）' }; $m = Chan-Msg $ch $fm; $fm = [string][long]$fm }   # (checked before anything is written)
            $tm = Task-Make $tx $ch; $n = $tm[0]; $f = $tm[1]; $ht = Here-Tab
            if ($m) {                                                    # a channel's question made a card: quoted first, the channel says where it went
                Task-Add $f 'reply' ("「$($m[4])」（#${ch} 的訊息 #${fm}，" + $(if ($m[2]) { $m[2] } elseif ($m[3]) { $m[3] } else { '使用者' }) + ' 說的）') '' $ht[1] $ht[0]
                [void](Chan-Reply $ch $fm "開成任務 #${n}" $m)
            }
            if ($priv) { Task-Add $f 'set' '1' 'private' $ht[1] $ht[0] }
            $sp = ''; if ($to) { $t = Task-AgentTab $to; Task-Add $f 'take' '' '' $to $t; if ($t) { Task-TakeTab $t "$n" } } elseif (-not $fm) { $sp = Task-Split $n $f }   # (--to: the one who does it is named; --from-msg: a question kept as a card: no split meeting)
            if ($json) { Out-Json (Task-Cards 'show' @($n)) } else { Say "開了任務 #${n}：$tx"; if ($sp) { Say $sp } }
        }
        'list' {
            if ($np -ne 0) { Die-C usage $use }
            $out = @(Task-Cards $(if ($json) { 'json' } else { 'line' }) @(Task-Ids) $all 0 $find)
            if ($json) { Out-Json ('{"tasks": [' + ($out -join ', ') + ']}') } elseif ($out.Count -gt 0) { foreach ($l in $out) { Say $l } } else { Say '（沒有任務）' }
        }
        'show' {
            if ($np -ne 1) { Die-C usage $use }; $tn = Task-N $p[0]
            if ($json) { Out-Json (Task-Cards 'show' @($tn[0])) } else { foreach ($l in @(Task-Cards 'text' @($tn[0]))) { Say $l } }
        }
        'say' {
            $tn = Task-N $(if ($np -gt 0) { $p[0] } else { '' }); $tx = Task-Text $w1 $use $TaskMax
            if ($kind -cnotin 'reply', 'fyi', 'notice', 'note', 'hc') { Die-C usage "--kind 只能是 reply、fyi、notice、note、hc：$kind" }   # (note: kit note from another machine; hc: an hc message a tab got, --to who sent it (Card-Hc); both sent to no one)
            if ($to -and -not (Task-Who $to)) { Die-C usage "agent 名稱只能有小寫英文字母、數字、-（別台的格子：機器/格子）：$to" }
            if ($to -and $kind -cne 'hc' -and -not (Task-Reach $to)) { Die-C usage "叫不到 ${to}：這台的 hc 沒有這一格$($script:KrHint)（別台的格子寫 機器/格子）" }
            $ht = Here-Tab; $uq = $false
            if (-not $ht[0] -and -not $ht[1] -and $kind -cnotin 'notice', 'note', 'hc' -and -not $tx.StartsWith('巡邏：', [StringComparison]::Ordinal)) {   # you: to the one who took it (else the supervisor); the card waits for the answer
                $uq = $true
                if (-not $to) { $x = @(Task-Cards 'tabs' @($tn[0])); if ($x.Count -gt 1) { $c = ([string]$x[1]).Split([char]31); $to = if ($c[1]) { $c[1] } else { $c[0] } }; if (-not $to) { $to = (Office-Boss)[0] } }
            }
            Task-Add $tn[1] $kind $tx $to $ht[1] $ht[0]                  # kept first: a send that fails keeps it
            $pgs = @(if ($kind -cne 'notice') { Page-Union $script:PG.ToArray() (Page-Find $tx) } else { $script:PG.ToArray() })   # the pages it gives (--page) and names (說明頁 <name>): on the card (#180)
            foreach ($pp in $pgs) { if ($pp -cmatch '^https?://') { Task-Add $tn[1] 'page' $pp '' $ht[1] $ht[0] } elseif ($pp -cmatch '^([a-z0-9][a-z0-9-]+):(/|[A-Za-z]:)') { Task-Add $tn[1] 'page' $pp.Substring($Matches[1].Length + 1) $Matches[1] $ht[1] $ht[0] } else { Task-Add $tn[1] 'page' $pp '' $ht[1] $ht[0] } }
            if ($kind -ceq 'reply') { Task-AskMet $tn[0] $tn[1] $tx $ht $ans }  # its answer: an action here waiting ask:<it> is met
            $key = if ($script:TaskKey) { $script:TaskKey } else { "task:$($tn[0]):$($script:TaskAt):$(@([IO.File]::ReadAllLines($tn[1], $Utf8)).Count)" }   # hc's key: this line (the same words again are sent again); a patrol: task:N:patrol
            $rv = if ($kind -cin 'notice', 'note' -or $key.EndsWith(':patrol', [StringComparison]::Ordinal)) { '' } else { Task-ReviewMet $tn[0] $tn[1] $tx $(if ($kind -ceq 'hc') { $to } elseif ($ht[1]) { $ht[1] } else { $ht[0] }) }   # "<sha> 給過": who waits review:<sha> woken
            $sent = New-List; $fail = $false; $fb = ''
            if ($kind -cnotin 'notice', 'note', 'hc') {
                $out = @(Task-Cards 'tabs' @($tn[0])); $ch = if ($out.Count -gt 0) { [string]$out[0] } else { '' }
                $tk = @(if ($out.Count -gt 1) { $out[1..($out.Count - 1)] }); $tabs = New-List
                if ($to) {                                               # that agent's tab: the one it took it in, else its bound one
                    $t = ''; foreach ($x in $tk) { $c = ([string]$x).Split([char]31); if ($c[1] -ceq $to -and $c[0]) { $t = $c[0]; break } }
                    if (-not $t) { $t = Task-AgentTab $to }; if ($t) { $tabs.Add($t) }
                } else { foreach ($x in $tk) { $c = ([string]$x).Split([char]31); $t = $c[0]; if (-not $t) { $t = Task-AgentTab $c[1] }; if ($t -and -not $tabs.Contains($t)) { $tabs.Add($t) } } }
                if (-not $to -and $tabs.Count -eq 0) {                        # no one took it: the tab that opened it, else the supervisor (as unix/kit; t18, #105)
                    $op = ''; foreach ($l in [IO.File]::ReadAllLines($tn[1], $Utf8)) { $e = $l.Split("`t"); if ($e.Count -ge 5 -and $e[0] -cmatch '^[0-9]+\z' -and $e[1] -ceq 'new') { $op = $e[3]; break } }
                    if ($op -and $op -cne $ht[0]) { $tabs.Add($op) } else { $ob = Office-Boss; if ($ob[1] -and $ob[0]) { $t = Task-AgentTab $ob[0]; if ($t) { $tabs.Add($t) } } }
                }
                if (-not $to -and $kind -ceq 'reply' -and -not $tx.StartsWith('巡邏：', [StringComparison]::Ordinal)) {   # a reply: to the one who said something last on the card too (its last reply/fyi line not this tab's; as unix/kit; #152)
                    $qa = $null; foreach ($l in [IO.File]::ReadAllLines($tn[1], $Utf8)) { $e = $l.Split("`t"); if ($e.Count -ge 5 -and $e[0] -cmatch '^[0-9]+\z' -and $e[1] -cin 'reply', 'fyi' -and -not ($ht[0] -and $e[3] -ceq $ht[0]) -and -not (-not $ht[0] -and $ht[1] -and $e[2] -ceq $ht[1])) { $qa = $e } }
                    $t = if (-not $qa) { '' } elseif ($qa[3]) { $qa[3] } elseif ($qa[2]) { Task-AgentTab $qa[2] } else { '' }
                    if ($t -and -not $tabs.Contains($t)) { $tabs.Add($t) } }
                foreach ($t in $tabs.ToArray()) {
                    if ($t -ceq $ht[0]) { continue }                          # not to itself
                    $x = if ($uq) { "站長問：$tx（回：kit task say $($tn[0])$(Task-On $t) --kind reply '…'）" } else { $tx }
                    if ($kind -ceq 'fyi' -and -not ($x.Contains('？') -or $x.Contains('?') -or $x.Contains('不用回'))) { $x += '（通知，不用回）' }   # (the reply check leaves it, #193)
                    if ($pgs.Count -and (Far-Tab $t)) {                          # another machine's tab: the pages here sent there (hc put), its path in the words
                        foreach ($pp in $pgs) { if ($pp -cmatch '^(https?://|[a-z0-9][a-z0-9-]+:(/|[A-Za-z]:))') { continue }
                            $j = Jp (Hc-Json @('put', $t, $pp)) 'path'; if ($j) { $x += "（說明頁 $(($pp -split '[\\/]')[-1]) 在你那台：$j）" } }
                    }
                    if ((Has-Command 'hc') -and (Tell-Send $t ('[#' + $(if ($ch) { "$ch #" }) + $tn[0] + '] ' + $x) $key)) { $sent.Add($t) }
                    else { $fail = $true; Warn "沒送到 ${t}（話已經記在任務 #$($tn[0]) 了）" }
                }
                if ($uq -and $sent.Count -eq 0 -and ($ob = Office-Boss)[1] -and $ob[0] -cne $to -and ($t = Task-AgentTab $ob[0]) -and $t -cne $ht[0] -and (Has-Command 'hc') -and   # yours not delivered: the supervisor now, not at the patrol
                    (Tell-Send $t ('[#' + $(if ($ch) { "$ch #" }) + $tn[0] + "] 站長問：${tx}（${to} 沒收到，請你回或轉給人；回：kit task say $($tn[0])$(Task-On $t) --kind reply '…'）") "${key}:boss")) {
                    Task-Add $tn[1] 'notice' "沒送到 ${to}，改送主管 $($ob[0])（${t}）" $ob[0] $ht[1] $ht[0]; $fb = $ob[0]
                }
            }
            if ($json) { Out-Json ('{"id": ' + $tn[0] + ', "kind": ' + (Json-S $kind) + ', "sent": ' + $(if ($sent.Count -gt 0 -and -not $fail) { 'true' } else { 'false' }) + ', "to": [' + ((@($sent.ToArray()) | ForEach-Object { Json-S $_ }) -join ', ') + '], "asked": ' + $(if ($uq) { Json-S $to } else { 'null' }) + '}') }
            elseif ($uq) { Say ("記在任務 #$($tn[0]) 了，" + $(if ($sent.Count -gt 0) { "送給 $to 了，等 $to 回" } else { "沒送到 ${to}（" + $(if ($tabs.Count -gt 0) { 'hc 沒收' } else { '它沒有格子' }) + '）' }) + $(if ($fb) { "，改送主管 $fb" })) }
            else { Say ("記在任務 #$($tn[0]) 了" + $(if ($sent.Count -gt 0) { '（送給 ' + ($sent.ToArray() -join '、') + '）' })) }
            if (-not $json -and $rv) { Say $rv }
        }
        'set' {
            $tn = Task-N $(if ($np -gt 0) { $p[0] } else { '' }); $fd = if ($np -gt 1) { $p[1] } else { '' }
            switch -CaseSensitive ($fd) {
                'state' { if ($w2 -cnotin 'new', 'doing', 'review', 'verify', 'done') { Die-C usage "狀態只能是 new、doing、review、verify、done：$w2" }; $tx = $w2 }
                'channel' { if (-not (Valid-Name $w2)) { Die-C usage "頻道名稱只能有小寫英文字母、數字、-：$w2" }; $tx = $w2 }
                { $_ -ceq 'title' } { $tx = Task-Text $w2 $use } { $_ -cin 'goal', 'verify', 'why', 'bounds' } { $tx = Task-Text $w2 $use $TaskMax }
                { $_ -cin 'sent', 'reviewed', 'live' } { if ($np -gt 3) { Die-C usage $use }; $r = Task-Shas $fd $(if ($np -gt 2) { $p[2] } else { '' }) $tre $fr $ff $mc $rd $hw; $sha = $r.S1; $mc = $r.Mc
                    $tx = $sha; if ($r.T1 -or $r.F1 -or $r.How) { $tx += ' ' + $(if ($r.T1) { $r.T1 } else { '-' }) }; if ($r.F1 -or $r.How) { $tx += ' ' + $(if ($r.F1) { $r.F1 } else { '-' }) + ' ' + $(if ($r.FT1) { $r.FT1 } else { '-' }) }; if ($r.How) { $tx += ' ' + $r.How }   # (sha tree from from-tree how, "-": none)
                    if ($fd -ceq 'live') { $fd = "live:$mc" } }
                default { Die-C usage $use }
            }
            $ht = Here-Tab; Task-Add $tn[1] 'set' $tx $fd $ht[1] $ht[0]
            Say $(if ($fd.StartsWith('live:')) { "任務 #$($tn[0]) 的 live（${mc}）改成：$sha" } elseif ($fd -cin 'sent', 'reviewed') { "任務 #$($tn[0]) 的 $fd 改成：$sha" } else { "任務 #$($tn[0]) 的 $fd 改成：$tx" })
        }
        'take' {
            if ($np -ne 1) { Die-C usage $use }; $tn = Task-N $p[0]; $ht = Here-Tab
            if (-not $ht[0]) { Die-C no_tab '不知道是哪一格：kit task take 要在 Herdr 的格子裡跑' }
            if ($off) { Task-Add $tn[1] 'off' '' '' $ht[1] $ht[0]; if ((Tab-Get (Tab-Dir $ht[0]) 'task') -ceq $tn[0]) { Task-TakeTab $ht[0] '' }; Say "放下任務 #$($tn[0])" }
            else { Task-Add $tn[1] 'take' '' '' $ht[1] $ht[0]; Task-TakeTab $ht[0] $tn[0]; $sp = Task-Split $tn[0] $tn[1]; Say "接下任務 #$($tn[0])（這格的 task 是 $($tn[0])）"; if ($sp) { Say $sp } }
        }
        'done' {
            $tn = Task-N $(if ($np -gt 0) { $p[0] } else { '' }); $tp = Task-Proof $pf $use; $tx = Task-Text $w1 $use $TaskMax
            $ht = Here-Tab
            # an action not done: the card done, nothing wakes or lists it again (as unix/kit; qt-app, #87; #152): refused; --all: closed with it
            $bl = (@(foreach ($c in @(Task-Open $tn[1])) { "#$($c[0]) $($c[3])（$(if ($c[1]) { $c[1] } else { '沒指定給誰' })$(if ($c[2]) { "，等 $($c[2])" })）" }) -join '、')
            if ($bl -and -not $all) { Die-C usage "任務 #$($tn[0]) 還有沒做完的行動：${bl}。先標做完（kit task act $($tn[0]) K done --proof …），別格的請它標或改派（kit task act $($tn[0]) K --agent …）；真的整張不做了，加 --all 一起關" }
            Task-Add $tn[1] 'done' $tx '' $ht[1] $ht[0] '' $tp
            $uk = New-List; $uk.Add("task:$($tn[0]):patrol"); $ak = 0   # what is still queued for this card: not needed now
            foreach ($l in @([IO.File]::ReadAllLines($tn[1], $Utf8))) { $c = $l.Split("`t"); if ($c.Count -ge 5 -and $c[0] -cmatch '^[0-9]+\z') { if ($c[1] -ceq 'act') { $ak++; $uk.Add("task:$($tn[0]):act:$ak") } elseif ($c[1] -ceq 'wait' -and -not $uk.Contains("task:$($tn[0]):event:$($c[4])")) { $uk.Add("task:$($tn[0]):event:$($c[4])") } } }
            foreach ($x in @(Task-EvKeys $tn[0] $tn[1] @('all'))) { if (-not $uk.Contains($x)) { $uk.Add($x) } }   # (as the event had the key)
            Task-Unqueue $tn[0] $tn[1] $uk.ToArray()
            $out = @(Task-Cards 'tabs' @($tn[0]))                         # the tabs that took it: tab.tsv's task off
            foreach ($x in @(if ($out.Count -gt 1) { $out[1..($out.Count - 1)] })) { $t = ([string]$x).Split([char]31)[0]; if ($t -and (Tab-Get (Tab-Dir $t) 'task') -ceq $tn[0]) { Task-TakeTab $t '' } }
            Say "任務 #$($tn[0]) 做完了，記下了下次怎麼改"; if ($bl) { Say "沒做完的行動跟著關了（不會再叫醒、不會再列）：$bl" }
        }
        'goal' {                                                         # the goal card: who owns it to the end, by when, what counts as reached (as unix/kit)
            if ($np -ne 1 -or -not $og -or -not $od -or -not $ow) { Die-C usage $use }
            $tn = Task-N $p[0]
            if (-not (Task-Who $og)) { Die-C usage "agent 名稱只能有小寫英文字母、數字、-（別台的格子：機器/格子）：$og" }
            if (-not (Task-Reach $og)) { Die-C usage "叫不到 ${og}：這台的 hc 沒有這一格$($script:KrHint)（別台的格子寫 機器/格子）" }
            $x = ''
            if ($od -cmatch '^[0-2][0-9]:[0-5][0-9]\z') { $x = Wait-Key 'time' $od }   # the next one, today or tomorrow
            elseif ($od -cmatch '^[0-9]{4}-[01][0-9]-[0-3][0-9] [0-2][0-9]:[0-5][0-9]\z') { $dt0 = [DateTime]::MinValue
                if ([DateTime]::TryParseExact($od, 'yyyy-MM-dd HH:mm', [Globalization.CultureInfo]::InvariantCulture, [Globalization.DateTimeStyles]::AssumeLocal, [ref]$dt0)) { $x = [string]([DateTimeOffset]$dt0).ToUnixTimeSeconds() } }
            if (-not $x) { Die-C usage "--due 要寫 HH:MM 或 `"YYYY-MM-DD HH:MM`"：$od" }
            $t = [DateTimeOffset]::FromUnixTimeSeconds([long]$x).ToLocalTime().ToString('yyyy-MM-dd HH:mm')
            $tx = Task-Text $ow $use; $ht = Here-Tab; Task-Add $tn[1] 'set' "$og|$x|$t|$tx" 'goalcard' $ht[1] $ht[0]
            Say "任務 #$($tn[0]) 的目標卡：負責 ${og}，期限 ${t}，完成條件 $tx"
        }
        'act' {                                                          # an action; K done: wake the ones that waited for it
            $tn = Task-N $(if ($np -gt 0) { $p[0] } else { '' })
            $lines = @(foreach ($l in [IO.File]::ReadAllText($tn[1], $Utf8).Split("`n")) { $c = @($l.Split("`t")); if ($c.Count -ge 5 -and $c[0] -cmatch '^[0-9]+\z') { while ($c.Count -lt 6) { $c += '' }; , $c } })
            $acts = @($lines | Where-Object { $_[1] -ceq 'act' }); $nk = $acts.Count
            if ($eta -and -not $wt) { Die-C usage $use }
            $wsp = if ($wt) { Wait-Spec $wt $eta } else { $null }           # checked before anything is written
            if ($wsp -and $wsp[0] -ceq 'ask' -and $wsp[1] -cmatch '^t[0-9][0-9a-z]*\z' -and -not (Test-Path -LiteralPath (Join-Path $PendDir $wsp[1])) -and -not (Task-Reach $wsp[1])) {   # ask:<bare tab id> hc here does not know: never woken (t1d6, #90)
                Die-C usage "叫不到 ask:$($wsp[1])：這台的 hc 沒有這一格$($script:KrHint)（別台的格子寫 ask:機器/格子）" }
            if ($wsp -and $wsp[0] -ceq 'ask' -and -not (Test-Path -LiteralPath (Join-Path $PendDir $wsp[1])) -and -not (Task-AgentTab $wsp[1]) -and -not (@(Get-Command hc -CommandType Application -ErrorAction SilentlyContinue).Count -and $(Hc-Out @('get', $wsp[1], '--json') | Out-Null; $script:HcRc -eq 0))) {   # a key no one here sends: said, taken (t1d6, #90)
                [Console]::Error.WriteLine("kit: 提醒：ask:$($wsp[1]) 不是這台的 pending 題，也不是格或 agent：沒人跑 kit event ask $($wsp[1]) 就不會醒（題或格在別台可以不管；等站長答題，用 kit pending add --id $($wsp[1]) 掛題）") }
            if ($np -eq 2 -and $wt -and -not $dd -and $p[1] -cmatch '^[0-9]+\z') {   # K --wait: on an action there
                if ($aft.Count -gt 0 -or $to) { Die-C usage $use }
                if ($p[1].Length -gt 9 -or [long]$p[1] -lt 1 -or [long]$p[1] -gt $nk) { Die-C not_found "任務 #$($tn[0]) 沒有行動 #$($p[1])" }
                $k = [long]$p[1]
                if (@($lines | Where-Object { $_[1] -ceq 'actdone' -and $_[5] -cmatch '^[0-9]+\z' -and [long]$_[5] -eq $k }).Count -gt 0) { Die-C exists "任務 #$($tn[0]) 的行動 #$k 已經做完了" }
                $ht = Here-Tab; $s = Task-Wait $tn[1] "$k" $wsp $ht; Task-AskWho $tn[0] $tn[1] "$k" $wsp $ht
                if ($json) { Out-Json ('{"id": ' + $tn[0] + ', "k": ' + $k + '}') } else { Say "任務 #$($tn[0]) 的行動 #$k 等 $($wsp[0]):$($wsp[1])$s" }
            } elseif ($np -eq 3 -and $p[2] -cin 'done', 'drop' -and -not $dd) {
                if ($aft.Count -gt 0 -or $to -or $wt) { Die-C usage $use }
                $drop = $p[2] -ceq 'drop'                                  # (#185: a drop is an actdone whose proof is 不做：<why>, all its readers unchanged)
                if ($p[1] -cnotmatch '^[0-9]+\z') { Die-C usage "行動編號只能是數字：$($p[1])" }
                if ($p[1].Length -gt 9 -or [long]$p[1] -lt 1 -or [long]$p[1] -gt $nk) { Die-C not_found "任務 #$($tn[0]) 沒有行動 #$($p[1])" }
                $k = [long]$p[1]
                if (@($lines | Where-Object { $_[1] -ceq 'actdone' -and $_[5] -cmatch '^[0-9]+\z' -and [long]$_[5] -eq $k }).Count -gt 0) { Die-C exists "任務 #$($tn[0]) 的行動 #$k 已經做完了" }
                $tp = if ($drop) { Task-Text "不做：$wy" $use } else { Task-Proof $pf $use }; $tx = [string]$acts[$k - 1][4]
                $ht = Here-Tab
                if (Far-Tab $ht[0]) {                                       # another machine's tab (kit-relay): only an action given to it (as unix/kit)
                    $kown = Task-Ax ([string]$acts[$k - 1][5]); if (-not $kown) { $kown = [string]$acts[$k - 1][3] }
                    foreach ($l in $lines) { $g = [string]$l[5]; $gp = $g.IndexOf('|'); if ($l[1] -ceq 'give' -and $gp -gt 0 -and $g.Substring(0, $gp) -cmatch '^[0-9]+\z' -and [long]$g.Substring(0, $gp) -eq $k) { $kown = $g.Substring($gp + 1) } }
                    if (-not ($kown -and ($kown -ceq $ht[0] -or $kown -ceq $ht[0].Substring($ht[0].IndexOf('/') + 1) -or ($ht[1] -and $kown -ceq $ht[1])))) { Die-C usage "別台的格只能標派給自己的行動：行動 #$k 是 $(if ($kown) { $kown } else { '沒指定給誰' }) 的" }
                }
                Task-Add $tn[1] 'actdone' $tx "$k" $ht[1] $ht[0] '' $tp; Task-Unqueue $tn[0] $tn[1] (@("task:$($tn[0]):act:$k") + @(Task-EvKeys $tn[0] $tn[1] @("$k")))   # (its wake, what it waited for, still queued: not needed now)
                $wt = [string]$acts[$k - 1][3]                                   # another tab wrote it and was on this card minutes ago: told at once (as unix/kit)
                if ($drop) {                                                     # a drop: who wrote it and who took the card told, always (as unix/kit)
                    $on = @{}; $seen = New-List; $seen.Add('@' + $wt)
                    foreach ($l in $lines) { if ($l[1] -cin 'take', 'off', 'from') { $w = if ($l[2]) { [string]$l[2] } else { '@' + $l[3] }; if ($l[1] -ceq 'off') { $on.Remove($w) } else { $on[$w] = @([string]$l[2], [string]$l[3]) } } }
                    foreach ($l in $lines) { if ($l[1] -cin 'take', 'from') { $w = if ($l[2]) { [string]$l[2] } else { '@' + $l[3] }; if ($on.Contains($w) -and -not $seen.Contains($w)) { $seen.Add($w) } } }
                    $sent = @{}; $who = if ($ht[1]) { $ht[1] } elseif ($ht[0]) { $ht[0] } else { '有人' }
                    foreach ($w in $seen.ToArray()) { if ($w -ceq '@') { continue }; if ($w -ceq '@' + $wt) { $ag = ''; $t = $wt } else { $ag = $on[$w][0]; $t = $on[$w][1] }
                        if (($t -and $t -ceq $ht[0]) -or ($ag -and $ag -ceq $ht[1])) { continue }
                        $nm = if ($t) { $t } else { $ag }; if ($sent.ContainsKey($nm)) { continue }; $sent[$nm] = 1
                        $wk = Task-Wake1 $tn[0] $tn[1] $ag $t "告訴 ${nm}：行動 #$k 收掉了" "[#$($tn[0])] $who 把行動 #$k 收掉不做：$tx。原因：$wy。不同意就在卡上說（kit task say $($tn[0]) …），要做就再開一項" $ht "task:$($tn[0]):drop:$k"
                        if (-not $json) { Say ("  告訴 $nm" + $(if ($wk[1]) { "（送給 $($wk[0])）" } else { '（沒送到）' })) } }
                } elseif ($wt -and $wt -cne $ht[0]) { $la = 0; foreach ($l in $lines) { if ([string]$l[3] -ceq $wt -and [string]$l[0] -cmatch '^[0-9]+\z') { $la = [long]$l[0] } }
                    $ago = [DateTimeOffset]::UtcNow.ToUnixTimeSeconds() - $la
                    if ($la -gt 0 -and $ago -lt 300) {
                        if (-not $json) { Warn "行動 #$k 是 $wt 寫的，它 $([long][Math]::Floor($ago / 60)) 分鐘內才動過這張卡：已經告訴它，不對就再開一項" }
                        $who = if ($ht[1]) { $ht[1] } elseif ($ht[0]) { $ht[0] } else { '有人' }
                        if (Has-Command 'hc') { [void](Tell-Send $wt "[#$($tn[0])] $who 把你寫的行動 #$k 標成做完了：$tx（不對就說一聲、再開一項）" "task:$($tn[0]):closed:$k") } } }
                $out = @(Task-Cards 'wake' @($tn[0]) $false 0 '' "$k"); $ch = if ($out.Count -gt 0) { [string]$out[0] } else { '' }
                if (-not $json) { if ($drop) { Say "任務 #$($tn[0]) 的行動 #$k 收掉了（$tp）：$tx" } else { Say "任務 #$($tn[0]) 的行動 #$k 做完了：$tx" } }
                $woke = New-List
                foreach ($x in @(if ($out.Count -gt 1) { $out[1..($out.Count - 1)] })) {   # each action woken: a notice line, then hc
                    $c = ([string]$x).Split([char]31); $j = $c[0]; $ag = $c[1]; $t = $c[2]; $xt = $c[3]
                    $who = if ($ag) { $ag } elseif ($t) { $t } else { '你' }
                    $wk = Task-Wake1 $tn[0] $tn[1] $ag $t "叫醒 $who 做行動 #${j}：$xt" ('[#' + $(if ($ch) { "$ch #" }) + $tn[0] + '] 輪到你了：' + $xt + '（等的 #' + $k + ' 做完了）') $ht "task:$($tn[0]):act:$j"
                    $t = $wk[0]; $ok = $wk[1]
                    $woke.Add('{"k": ' + $j + ', "agent": ' + $(if ($ag) { Json-S $ag } else { 'null' }) + ', "tab": ' + $(if ($t) { Json-S $t } else { 'null' }) + ', "sent": ' + $(if ($ok) { 'true' } else { 'false' }) + '}')
                    if (-not $json) { Say ("  輪到行動 #${j}（$who）：$xt" + $(if ($ok) { "（送給 $t）" } else { '（沒送到）' })) }
                }
                $dn = @{}; $dn["$k"] = 1; foreach ($l in $lines) { if ($l[1] -ceq 'actdone' -and $l[5] -cmatch '^[0-9]+\z') { $dn["$([long]$l[5])"] = 1 } }
                if (@(1..$nk | Where-Object { -not $dn.ContainsKey("$_") }).Count -eq 0) {   # the last one done: who took the card told to close it or add the next (as unix/kit)
                    $on = @{}   # (who still has it; the order: first taken first, below)
                    foreach ($l in $lines) { if ($l[1] -cin 'take', 'off', 'from') { $w = if ($l[2]) { [string]$l[2] } else { '@' + $l[3] }; if ($l[1] -ceq 'off') { $on.Remove($w) } else { $on[$w] = @([string]$l[2], [string]$l[3]) } } }
                    $seen = New-List; foreach ($l in $lines) { if ($l[1] -cin 'take', 'from') { $w = if ($l[2]) { [string]$l[2] } else { '@' + $l[3] }; if ($on.Contains($w) -and -not $seen.Contains($w)) { $seen.Add($w) } } }
                    foreach ($w in $seen.ToArray()) { $ag = $on[$w][0]; $t = $on[$w][1]
                        if (($t -and $t -ceq $ht[0]) -or ($ag -and $ag -ceq $ht[1])) { if (-not $json) { Say "  行動都做完了：照卡上的驗證驗過就 kit task done $($tn[0]) `"下次怎麼改`" --proof `"…`"，還有事就加下一項" }; continue }
                        $who = if ($ag) { $ag } else { $t }
                        $wk = Task-Wake1 $tn[0] $tn[1] $ag $t "行動都做完了，告訴接卡的 $who 收卡" ('[#' + $(if ($ch) { "$ch #" }) + $tn[0] + '] 行動都做完了（最後一項 #' + $k + '：' + $tx + '）：照卡上的驗證驗過就 kit task done ' + $tn[0] + ' "下次怎麼改" --proof "…"，還有事就加下一項') $ht "task:$($tn[0]):alldone"
                        if (-not $json) { Say ("  行動都做完了：告訴接卡的 $who" + $(if ($wk[1]) { "（送給 $($wk[0])）" } else { '（沒送到）' })) } }
                }
                if ($json) { Out-Json ('{"id": ' + $tn[0] + ', "k": ' + $k + ', "woken": [' + ($woke.ToArray() -join ', ') + ']}') }
            } elseif ($np -eq 2 -and $to -and -not $wt -and -not $dd -and $aft.Count -eq 0 -and $p[1] -cmatch '^[0-9]+\z') {   # K --agent X: action K given to X
                if ($p[1].Length -gt 9 -or [long]$p[1] -lt 1 -or [long]$p[1] -gt $nk) { Die-C not_found "任務 #$($tn[0]) 沒有行動 #$($p[1])" }
                $k = [long]$p[1]
                if (@($lines | Where-Object { $_[1] -ceq 'actdone' -and $_[5] -cmatch '^[0-9]+\z' -and [long]$_[5] -eq $k }).Count -gt 0) { Die-C exists "任務 #$($tn[0]) 的行動 #$k 已經做完了" }
                if (-not (Task-Who $to)) { Die-C usage "agent 名稱只能有小寫英文字母、數字、-（別台的格子：機器/格子）：$to" }
                if (-not (Task-Reach $to)) { Die-C usage "叫不到 ${to}：這台的 hc 沒有這一格$($script:KrHint)（別台的格子寫 機器/格子）" }
                if (Task-Shell $to) { Die-C usage "${to} 那格沒有 agent 在跑（只有 shell），派了沒人做：改派別格，或先在那格開 agent" }
                $tx = [string]$acts[$k - 1][4]
                $ht = Here-Tab; Task-Unqueue $tn[0] $tn[1] @("task:$($tn[0]):act:$k")   # the one it was given to is not woken for it any more
                Task-Add $tn[1] 'give' $tx "$k|$to" $ht[1] $ht[0]
                $out = @(Task-Cards 'tabs' @($tn[0])); $ch = if ($out.Count -gt 0) { [string]$out[0] } else { '' }
                $wk = Task-Wake1 $tn[0] $tn[1] $to '' "行動 #$k 改給 $to" ('[#' + $(if ($ch) { "$ch #" }) + $tn[0] + "] 行動 #$k 改給你了：$tx") $ht "task:$($tn[0]):act:$k"
                if ($json) { Out-Json ('{"id": ' + $tn[0] + ', "k": ' + $k + ', "agent": ' + (Json-S $to) + ', "sent": ' + $(if ($wk[1]) { 'true' } else { 'false' }) + '}') }
                else { Say ("任務 #$($tn[0]) 的行動 #$k 改給 ${to}：$tx" + $(if ($wk[1]) { "（送給 $($wk[0])）" } else { '（沒送到）' })) }
            } else {
                if ($np -ge 3 -and -not $dd -and $p[1] -cmatch '^[0-9]+\z' -and $p[1].Length -le 9 -and [long]$p[1] -ge 1 -and [long]$p[1] -le $nk) {   # act N K words: K an action there, not the start of a new one (as unix/kit; #152)
                    Die-C usage "行動 #$([long]$p[1]) 已經有了：kit task act $($tn[0]) $([long]$p[1]) 後面只能接 done --proof `"跑了什麼、看到什麼`"、--wait 種類:鍵 或 --agent 格；要開新行動，整句加引號" }
                $tx = Task-Text $w1 $use $TaskMax
                if ($tx -cmatch '^[0-9]+\z') {                         # digits only: an action number meant (act N K done, --wait), not a new action
                    if ($tx.Length -le 9 -and [long]$tx -ge 1 -and [long]$tx -le $nk) { Die-C usage "行動 #$([long]$tx) 已經有了：要標做完用 kit task act $($tn[0]) $([long]$tx) done --proof `"跑了什麼、看到什麼`"；要等什麼用 --wait；真的要開內容是數字的行動，加引號以外的字" }
                    Die-C usage "行動的內容只有數字（$tx）：任務 #$($tn[0]) 沒有行動 #$tx；要開新行動，寫要做什麼"
                }
                if ($to -and -not (Task-Who $to)) { Die-C usage "agent 名稱只能有小寫英文字母、數字、-（別台的格子：機器/格子）：$to" }
                if ($to -and -not (Task-Reach $to)) { Die-C usage "叫不到 ${to}：這台的 hc 沒有這一格$($script:KrHint)（別台的格子寫 機器/格子）" }
                if ($to -and (Task-Shell $to)) { Die-C usage "${to} 那格沒有 agent 在跑（只有 shell），派了沒人做：改派別格，或先在那格開 agent" }
                $af = New-List
                foreach ($x in $aft) {                                    # earlier actions only, each once (digits: checked above)
                    if ($x.Length -gt 9) { Die-C not_found "任務 #$($tn[0]) 沒有行動 #$x" }
                    $x = [string][long]$x; if ([long]$x -eq $nk + 1) { Die-C usage "行動不能等自己（它是 #$x）" }
                    if ([long]$x -lt 1 -or [long]$x -gt $nk) { Die-C not_found "任務 #$($tn[0]) 沒有行動 #$x" }
                    if (-not $af.Contains($x)) { $af.Add($x) }
                }
                $nw = { param($v) $v -creplace '[ \t\n\v\f\r!-/:-@\[-`{-~]', '' -creplace '[，。、：；！？「」『』（）【】《》〈〉…—～·　]', '' }   # the same words (spaces, punctuation aside) open on the card: said, added still (as unix/kit; #152)
                $nt = & $nw $tx; if ($nt) { foreach ($c in @(Task-Open $tn[1])) { if ((& $nw $c[3]) -ceq $nt) { Warn "提醒：任務 #$($tn[0]) 的行動 #$($c[0]) 已經有了（$(if ($c[1]) { $c[1] } else { '沒指定給誰' }) 的），一樣的事不用再開；還是記下了"; break } } }
                $ht = Here-Tab; Task-Add $tn[1] 'act' $tx (($af.ToArray() -join ',') + '|' + $to) $ht[1] $ht[0]
                $op = @{}; $kk = 0; foreach ($l in [IO.File]::ReadAllLines($tn[1], $Utf8)) { $e = $l.Split("`t"); if ($e.Count -lt 5 -or $e[0] -cnotmatch '^[0-9]+\z') { continue }
                    if ($e[1] -ceq 'act') { $kk++; $op["$kk"] = 1 } elseif ($e[1] -ceq 'actdone' -and $e.Count -gt 5) { $op.Remove([string][long]$e[5]) } }
                $mx = if ($env:TASK_ACTMANY) { [int]$env:TASK_ACTMANY } else { 8 }
                if ($op.Count -gt $mx) { Warn "提醒：任務 #$($tn[0]) 已有 $($op.Count) 個沒做完的行動；跟這張卡不同的事，請 kit task new 另開一張（一件事一張卡，#90）" }
                $sm = ''; if ($to -and $ht[0]) {                          # the taker hands a piece out: its open split-work meeting (Task-Split) is settled (as unix/kit)
                    $o = [ordered]@{}; $nm = 0
                    foreach ($l in [IO.File]::ReadAllLines($tn[1], $Utf8)) { $e = $l.Split("`t"); if ($e.Count -lt 5 -or $e[0] -cnotmatch '^[0-9]+\z') { continue }
                        if ($e[1] -ceq 'meet') { $nm++; if ($e[4] -ceq '分工' -and $e[3] -ceq $ht[0]) { $o["$nm"] = 1 } } elseif ($e[1] -ceq 'meetend' -and $e.Count -gt 5) { $o.Remove([string][long]$e[5]) } }
                    if ($o.Count -gt 0) { $sm = @($o.Keys)[0]; Task-Add $tn[1] 'meetend' "$tx（$to）" $sm $ht[1] $ht[0]; Meet-Unqueue $tn[0] $tn[1] $sm
                        $c = @(Task-Cards 'tabs' @($tn[0])); Split-Chan $(if ($c.Count -gt 0) { [string]$c[0] } else { '' }) $tn[0] "分工：$tx（$to）" } }
                # shortcut: the number is the count before this line; two added at the same moment may print the same one
                $s = if ($wsp) { Task-Wait $tn[1] "$($nk + 1)" $wsp $ht } else { '' }; if ($wsp) { Task-AskWho $tn[0] $tn[1] "$($nk + 1)" $wsp $ht }
                if ($json) { Out-Json ('{"id": ' + $tn[0] + ', "k": ' + ($nk + 1) + '}') }
                else { Say ("任務 #$($tn[0]) 記下行動 #$($nk + 1)：$tx" + $(if ($af.Count -gt 0) { '（等 #' + ($af.ToArray() -join '、#') + ' 做完）' }) + $(if ($wsp) { "（等 $($wsp[0]):$($wsp[1])$s）" }))
                    if ($sm) { Say "分工會議收了：$tx（$to）" } }
            }
        }
        'meet' {                                                         # a meeting: the question to each agent; --close: its conclusion
            $tn = Task-N $(if ($np -gt 0) { $p[0] } else { '' })
            $lines = @(foreach ($l in [IO.File]::ReadAllText($tn[1], $Utf8).Split("`n")) { $c = @($l.Split("`t")); if ($c.Count -ge 5 -and $c[0] -cmatch '^[0-9]+\z') { while ($c.Count -lt 6) { $c += '' }; , $c } })
            $nm = @($lines | Where-Object { $_[1] -ceq 'meet' }).Count
            if ($mst -or $mop.Count -gt 0 -or $mrc) {                      # the open meeting's step, options, the one recommended
                if ($np -ne 1 -or $cl -or $wi) { Die-C usage $use }
                if ($mst -and $mst -cnotmatch '^[1-4]\z') { Die-C usage "--step 只能是 1 到 4（1 先問清楚、2 各自提做法、3 選做法、4 寫成任務卡）：$mst" }
                $cd = @($lines | Where-Object { $_[1] -ceq 'meetend' -and $_[5] -cmatch '^[0-9]+\z' } | ForEach-Object { [string][long]$_[5] })
                $k = 0; for ($i = $nm; $i -gt 0; $i--) { if ($cd -cnotcontains "$i") { $k = $i; break } }
                if (-not $k) { Die-C not_found "任務 #$($tn[0]) 沒有開著的會議" }
                $j = @($lines | Where-Object { $_[1] -ceq 'meetopt' -and $_[5] -cmatch '^[0-9]+\z' -and [long]$_[5] -eq $k }).Count + $mop.Count
                if ($j -gt 9) { Die-C usage '一場會議最多 9 個做法' }
                if ($mrc) { if ($mrc -cnotmatch '^[0-9]+\z') { Die-C usage "--recommend 是第幾個做法（數字）：$mrc" }; if ($mrc.Length -gt 2 -or [long]$mrc -lt 1 -or [long]$mrc -gt $j) { Die-C not_found "會議 #$k 沒有做法 $mrc" }; $mrc = [string][long]$mrc }
                $ht = Here-Tab
                if ($mst) { Task-Add $tn[1] 'meetstep' $mst "$k" $ht[1] $ht[0] }
                foreach ($x in $mop) { Task-Add $tn[1] 'meetopt' $x "$k" $ht[1] $ht[0] }
                if ($mrc) { Task-Add $tn[1] 'meetrec' $mrc "$k" $ht[1] $ht[0] }
                if ($json) { Out-Json ('{"id": ' + $tn[0] + ', "meet": ' + $k + '}') } else { Say ("任務 #$($tn[0]) 會議 #$k 記下了" + $(if ($mst) { "：第 $mst 步" }) + $(if ($mop.Count -gt 0) { "，做法到 $j 個" }) + $(if ($mrc) { "，主管建議做法 $mrc" })) }
                return
            }
            $tx = Task-Text $w1 $use $TaskMax
            if ($cl) {
                if ($wi) { Die-C usage $use }
                $cd = @($lines | Where-Object { $_[1] -ceq 'meetend' -and $_[5] -cmatch '^[0-9]+\z' } | ForEach-Object { [string][long]$_[5] })
                $k = 0; for ($i = $nm; $i -gt 0; $i--) { if ($cd -cnotcontains "$i") { $k = $i; break } }
                if (-not $k) { Die-C not_found "任務 #$($tn[0]) 沒有開著的會議" }
                $ht = Here-Tab; Task-Add $tn[1] 'meetend' $tx "$k" $ht[1] $ht[0]
                Meet-Unqueue $tn[0] $tn[1] "$k"
                $mt = @($lines | Where-Object { $_[1] -ceq 'meet' }); if ($mt.Count -ge $k -and $mt[$k - 1][4] -ceq '分工') { $o = @(Task-Cards 'tabs' @($tn[0])); Split-Chan $(if ($o.Count -gt 0) { [string]$o[0] } else { '' }) $tn[0] "分工：$tx" }   # split work: the channel hears who does what
                if ($json) { Out-Json ('{"id": ' + $tn[0] + ', "meet": ' + $k + '}') } else { Say "任務 #$($tn[0]) 會議 #$k 的結論：$tx" }
            } else {
                if (-not $wi) { Die-C usage $use }
                $ag = New-List
                foreach ($x in $wi.Split(',')) {                         # each once, in the order given (an agent, or a tab on another machine)
                    if (-not (Task-Who $x)) { Die-C usage "agent 名稱只能有小寫英文字母、數字、-（別台的格子：機器/格子）：$x" }
                    if (-not $ag.Contains($x)) { $ag.Add($x) }
                }
                if ($ag.Count -lt 1 -or $ag.Count -gt 6) { Die-C usage "開會要 1 到 6 個 agent：$wi" }
                $ags = $ag.ToArray() -join ','
                $ht = Here-Tab; Task-Add $tn[1] 'meet' $tx $ags $ht[1] $ht[0]   # kept first: a send that fails keeps it
                $ms = Task-MeetSend $tn[0] $tn[1] $tx $ags $ht
                if ($json) { Out-Json ('{"id": ' + $tn[0] + ', "meet": ' + ($nm + 1) + ', "sent": [' + $ms[0] + ']}') }
                else { Say "任務 #$($tn[0]) 開了會議 #$($nm + 1)：$tx"; foreach ($l in $ms[1]) { Say $l } }
            }
        }
        'page' {                                                         # (kit note --page) this tab's actions, done ones too: Task-Cards' page lines
            $ht = Here-Tab
            if ($ht[0]) { foreach ($l in @(Task-Cards 'page' @(Task-Ids) $false 0 '' '' 7200 @($ht[0], $ht[1], $(if (Far-Tab $ht[0]) { [string]$env:KIT_TAB_TASK } else { Tab-Get (Tab-Dir $ht[0]) 'task' })))) { [Console]::Out.WriteLine($l) } }
        }
        'mine' {                                                         # the cards this tab is on, not done: "id TAB channel TAB title" (kit task sendcheck, stopcheck --hook)
            if ($np -ne 0) { Die-C usage $use }; $ht = Here-Tab; if (-not $ht[0]) { return }
            foreach ($l in @(Task-Cards 'mine' @(Task-Ids) $false 0 '' '' 7200 @($ht[0], $ht[1], $(if (Far-Tab $ht[0]) { [string]$env:KIT_TAB_TASK } else { Tab-Get (Tab-Dir $ht[0]) 'task' })))) { [Console]::Out.Write(([string]$l).Replace($US, "`t") + "`n") }
        }
        'stopcheck' {                                                    # what is left for this tab; --hook: Claude's Stop hook
            if ($np -ne 0) { Die-C usage $use }
            $hin = if ($hook) { Read-Stdin } else { '' }                 # (what Claude hands over: stop_hook_active)
            if ($hook) { $q0 = $script:Quiet; $script:Quiet = $true; try { Pend-Expire; Pend-AutoCheck } finally { $script:Quiet = $q0 } }   # (every machine with an agent: a --default whose time came)
            if ($hook) { Herdr-State 'idle' }                            # (blocked below: working again)
            if ($hook) { Herdr-Said $hin }                               # (its last words on its terminal: the office's tab page, #171)
            $ht = Here-Tab; $out = @()
            if ($ht[0] -and -not $far) { Split-Due $ht[0] }                 # (a split meeting due on a card this tab took: opened now, or not needed)
            if (-not $ht[0]) { }
            elseif ($far) {                                              # its lines there, back to "id US kind US k US text"
                $out = @(foreach ($l in ([string](Task-Far @('task', 'stopcheck'))[0]).Split("`n")) { $l = $l.TrimEnd("`r")
                    if ($l -cmatch '^任務 #([0-9]+) 還有：行動 #([0-9]+) (.*)\z') { $Matches[1] + $US + 'act' + $US + $Matches[2] + $US + $Matches[3] }
                    elseif ($l -cmatch '^任務 #([0-9]+) 會議 #([0-9]+) 等你回覆：(.*)\z') { $Matches[1] + $US + 'meet' + $US + $Matches[2] + $US + $Matches[3] }
                    elseif ($l -cmatch '^任務 #([0-9]+) 先在 #([a-z0-9-]*) 講好分工：') { $Matches[1] + $US + 'split' + $US + '0' + $US + $Matches[2] }
                    elseif ($l -cmatch '^#([a-z0-9-]*) #([0-9]+) 在問分工，') { $Matches[2] + $US + 'splitq' + $US + '0' + $US + $Matches[1] }
                    elseif ($l -cmatch '^任務 #([0-9]+) 站長問的話還沒回：(.*)（回：kit task say .*\z') { $Matches[1] + $US + 'user' + $US + '0' + $US + $Matches[2] }
                    elseif ($l -cmatch '^頻道 #([a-z0-9-]*) 站長問的還沒回（訊息 #([0-9]*)）：(.*)（回：kit channel reply .*\z') { $Matches[1] + $US + 'chan' + $US + $Matches[2] + $US + $Matches[3] }
                    elseif ($l -cmatch '^目標卡 #([0-9]+) 還沒達成：(.*)（期限 (.*)）\z') { $Matches[1] + $US + 'goal' + $US + '0' + $US + $Matches[2] + $US + $Matches[3] } })
            } else { $out = @(Task-Cards 'left' @(Task-Ids) $false 0 '' '' 7200 @($ht[0], $ht[1], $(if (Far-Tab $ht[0]) { [string]$env:KIT_TAB_TASK } else { Tab-Get (Tab-Dir $ht[0]) 'task' })))
                if (Test-Path -LiteralPath $ChanDir -PathType Container) {   # your channel questions sent to it (as unix/kit's CHAN_AWK left)
                    $cn = [string[]]@(Get-ChildItem -LiteralPath $ChanDir -File -Filter '*.tsv' | ForEach-Object { $_.Name.Substring(0, $_.Name.Length - 4) } | Where-Object { Valid-Name $_ }); [Array]::Sort($cn, [StringComparer]::Ordinal)
                    $out += @(foreach ($c in $cn) { $cr = Chan-Read $c
                        for ($i = 0; $i -lt $cr[0].Count; $i++) { $m = $cr[0][$i]; $k = [string]($i + 1); $d = $cr[4][$k]
                            if ($m[1] -ceq 'say' -and -not (Chan-By $m) -and -not $cr[1].ContainsKey($k) -and $d -and (($d[0] -and $d[0] -ceq $ht[1]) -or ($d[1] -and $d[1] -ceq $ht[0]))) { $c + $US + 'chan' + $US + $k + $US + $m[4] } } })
                }
            }
            $q = $script:Quiet; $script:Quiet = $true; Split-Close $out; $script:Quiet = $q   # split work no one answered in ten minutes: closed, not left
            $js = New-List; $ks = New-List; $ls = New-List; $lm = New-List
            foreach ($x in $out) {
                $c = ([string]$x).Split([char]31); if ($c[1] -cnotin 'act', 'meet', 'user', 'chan', 'split', 'splitq', 'goal') { continue }
                switch -CaseSensitive ($c[1]) {
                    'act' { $w2 = "任務 #$($c[0]) 還有：行動 #$($c[2]) $($c[3])$(if ($c.Count -gt 4) { $c[4] })"; $sf = if ($c.Count -gt 4) { [string]$c[4] } else { '' }
                        if (($sf.StartsWith('（等的 ', [StringComparison]::Ordinal) -and $sf.Contains(' 到了')) -or $sf -ceq '（等的時間到了）') { $lm.Add("先做（等的到了）：$w2") } else { $ls.Add($w2) }; $js.Add('{"id": ' + $c[0] + ', "kind": "act", "k": ' + $c[2] + ', "text": ' + (Json-S $c[3]) + '}') }
                    'meet' { $ls.Add("任務 #$($c[0]) 會議 #$($c[2]) 等你回覆：$($c[3])"); $js.Add('{"id": ' + $c[0] + ', "kind": "meet", "m": ' + $c[2] + ', "text": ' + (Json-S $c[3]) + '}') }
                    'split' { $ls.Add("任務 #$($c[0]) 先在 #$($c[3]) 講好分工：kit task meet $($c[0]) --close `"誰做什麼`""); $js.Add('{"id": ' + $c[0] + ', "kind": "split", "m": ' + $c[2] + ', "channel": ' + (Json-S $c[3]) + '}') }
                    'splitq' { $ls.Add("#$($c[3]) #$($c[0]) 在問分工，回一句：kit task act $($c[0]) `"…`" --agent <你> 接一塊，或 kit task say $($c[0]) --kind reply '…'"); $js.Add('{"id": ' + $c[0] + ', "kind": "splitq", "m": ' + $c[2] + ', "channel": ' + (Json-S $c[3]) + '}') }
                    'user' { $ls.Add("任務 #$($c[0]) 站長問的話還沒回：$($c[3])（回：kit task say $($c[0]) --kind reply '…'）"); $js.Add('{"id": ' + $c[0] + ', "kind": "user", "text": ' + (Json-S $c[3]) + '}') }
                    'goal' { $ls.Add("目標卡 #$($c[0]) 還沒達成：$($c[3])（期限 $($c[4])）"); $js.Add('{"id": ' + $c[0] + ', "kind": "goal", "text": ' + (Json-S $c[3]) + '}') }
                    'chan' { $ls.Add("頻道 #$($c[0]) 站長問的還沒回（訊息 #$($c[2])）：$($c[3])（回：kit channel reply $($c[0]) $($c[2]) '…'）"); $js.Add('{"id": null, "kind": "chan", "channel": ' + (Json-S $c[0]) + ', "msg": ' + $c[2] + ', "text": ' + (Json-S $c[3]) + '}') }
                }
                $ks.Add("$($c[0]):$($c[1]):$($c[2])")
            }
            $k = $ks.ToArray() -join ','
            $ls.InsertRange(0, $lm)                                      # (#188: what came first, not passed over)
            if ($hook) {                                                 # block once for each set of what is left (tab.tsv's stopcheck)
                if (-not $ht[0]) { return }
                $t = Tab-Dir $ht[0]
                if (Test-Path -LiteralPath (Join-Path $t 'tab.tsv') -PathType Leaf) {   # this round (since the last stop): commits here, no card -> block once (as unix/kit)
                    $s0 = Tab-Get $t 'stopat'; try { Tab-Set $t 'stopat' ([string][DateTimeOffset]::UtcNow.ToUnixTimeSeconds()) } catch { }   # shortcut: a tab's first stop only notes the time
                    if (-not $k -and $s0 -and $hin -notmatch '"stop_hook_active": *true') { $x = Stop-Commits $s0 $ht[0]
                        if ($x -gt 0) { $w = Kit-Self @('task', 'mine')
                            if ($null -ne $w -and -not $w) { Herdr-State 'working'; [Console]::Out.Write('{"decision": "block", "reason": ' + (Json-S "這一輪 commit 了 $x 個，可是這格沒有接著還沒做完的任務卡：先 kit task new `"…`" --channel <頻道> 或 kit task take N，讓做的事對到卡（commit 訊息最後加 Task: N）") + "}`n"); return } } }
                }
                if ((Tab-Get $t 'stopcheck') -ceq $k) { return }
                if (-not (Test-Path -LiteralPath (Join-Path $t 'tab.tsv') -PathType Leaf)) { return }
                try { Tab-Set $t 'stopcheck' $k } catch { return }
                if ((Tab-Get $t 'stopcheck') -cne $k -or -not $k) { return }   # (not kept: no block, or it would block every time)
                $x = $ls.ToArray() -join '；'
                Herdr-State 'working'; [Console]::Out.Write('{"decision": "block", "reason": ' + (Json-S ('這格還有任務上的事沒做完：' + $x + $(if ($x -match '[。！？]$') { '' } else { '。' }) + '做完用 kit task act N k done --proof "跑了什麼、看到什麼" 標掉（目標卡：做到完成條件，kit task done N … --proof …）；' + $(if (",$k" -match ':(user|chan):') { '站長問的先回（kit task say N --kind reply、kit channel reply 頻道 編號）；' } else { '' }) + '真的要等，用 kit task act N k --wait 種類:鍵 記下等什麼（ci:<sha>、pr:<號碼>、review:<sha>、ask:<題名或格>、time:<HH:MM>、on:subagent-<Agent 工具給的 agentId>（背景助手做完自動到）、on:<名字>（背景 shell 指令後面加 ; kit event on <名字> done）；到了 kit 叫醒你），等別人就用 kit task say N 說等誰，再停。不用等的事直接做，不要拿 time: 當佔位。')) + "}`n")
            } elseif ($json) { Out-Json ('{"left": [' + ($js.ToArray() -join ', ') + ']}') }
            else { foreach ($l in $ls) { Say $l } }
        }
        default { Die-C usage $use }
    }
}
# kit used: the skills and MCP servers an agent's conversation used (as in unix/kit: USED_CLAUDE, USED_CODEX, USED_OMP)
$script:UsedPick = @{
    claude = [regex]'"message":\{"role":"user","content":("|\[\{"type":"text")|"type":"tool_use","id":"[^"]*","name":"mcp__'
    codex = [regex]'"user_message"|"UserMessage"|SKILL\.md|"McpToolCall"|"mcp_tool_call_end"'
    omp = [regex]'"role":"user"|skill://|SKILL\.md|mcp__'
}
$script:UsedMcpRx = [regex]'"type":"tool_use","id":"[^"]*","name":"mcp__((?:[^"\\]|\\.)*)"'
$script:UsedSkillRx = [regex]'[/\\]skills[/\\]([^/\\"* ]+)[/\\]SKILL\.md'
$script:UsedOmpSkillRx = [regex]'[/\\]skills[/\\]([^/\\]+)[/\\]SKILL\.md(:[0-9,-]*)?\z'
$script:UsedBase = '[{"type":"text","text":"Base directory for this skill: '
function Used-OmpMcp([string]$x, $mcps) { # the server of an omp tool name (after mcp__): the longest MCP server it starts with, else up to the last _
    $lx = $x.ToLowerInvariant(); $b = $null; $bu = ''
    foreach ($m in $mcps) {
        $u = ([string]$m).ToLowerInvariant() -creplace '[^a-z0-9_]', '_'
        if ($u -and $lx.StartsWith($u + '_', $Ord) -and ($null -eq $b -or $u.Length -gt $bu.Length)) { $b = [string]$m; $bu = $u }
    }
    if ($null -ne $b) { return $b }
    $x -creplace '_[^_]*\z', ''
}
function Used-Line([string]$tool, [string]$l, $mcps) { # @(skill|mcp, name) for each use one log line shows
    $ua = New-Object 'System.Collections.Generic.List[object]'
    if ($tool -ceq 'claude') {
        if ($l.StartsWith('{"type":"api-request', $Ord)) { return , $ua }
        if ($l.Contains('"type":"user"') -and ($k = $l.IndexOf($UsedBase, $Ord)) -ge 0) {
            $s = $l.Substring($k + $UsedBase.Length); $i = $s.IndexOf('\n', $Ord); if ($i -ge 0) { $s = $s.Substring(0, $i) }
            $s = (Ctx-Unesc $s) -creplace '[/\\]+\z', ''; $s = $s -creplace '^.*[/\\]', ''
            if ($s) { $ua.Add(@('skill', $s)) }
        }
        if ($l.Contains('"type":"assistant"') -and $l.Contains('"name":"mcp__') -and $l.Contains('"type":"tool_use"')) {
            foreach ($m in $UsedMcpRx.Matches($l)) { $n = $m.Groups[1].Value; $i = $n.IndexOf('__', $Ord); if ($i -gt 0) { $ua.Add(@('mcp', (Ctx-Unesc $n.Substring(0, $i)))) } }
        }
    } elseif ($tool -ceq 'codex') {
        if (($l.Contains('"type":"custom_tool_call"') -or $l.Contains('"type":"function_call"')) -and -not $l.Contains('*** Begin Patch')) {
            $seen = New-Object 'System.Collections.Generic.HashSet[string]'
            foreach ($m in $UsedSkillRx.Matches($l)) { if ($seen.Add($m.Groups[1].Value)) { $ua.Add(@('skill', $m.Groups[1].Value)) } }
        }
        $i = -1; if ($l.Contains('"type":"item_completed"')) { $i = $l.IndexOf('"item":{"type":"McpToolCall"', $Ord) }
        if ($i -ge 0) { $n = Ctx-Unesc (Ctx-Strv $l.Substring($i) 'server'); if ($n) { $ua.Add(@('mcp', $n)) } }
        $i = -1; if ($l.Contains('"type":"mcp_tool_call_end"')) { $i = $l.IndexOf('"invocation":{', $Ord) }
        if ($i -ge 0) { $n = Ctx-Unesc (Ctx-Strv $l.Substring($i) 'server'); if ($n) { $ua.Add(@('mcp', $n)) } }
    } elseif ($tool -ceq 'omp' -and $l.Contains('"role":"assistant"') -and $l.Contains('{"type":"toolCall"')) {
        $s = $l; $i = $s.IndexOf('{"type":"toolCall"', $Ord)
        while ($i -ge 0) {
            $s = $s.Substring($i + 18); $i = $s.IndexOf('{"type":"toolCall"', $Ord)
            $seg = if ($i -ge 0) { $s.Substring(0, $i) } else { $s }
            $n = Ctx-Strv $seg 'name'; $k = $seg.IndexOf('"arguments":{', $Ord); $p = if ($k -ge 0) { Ctx-Unesc (Ctx-Strv $seg.Substring($k + 12) 'path') } else { '' }
            if ($n -ceq 'read' -and $p.StartsWith('skill://', $Ord)) { $p = $p.Substring(8) -creplace '[/:?#].*', ''; if ($p) { $ua.Add(@('skill', $p)) } }
            elseif ($n -ceq 'read' -and ($m = $UsedOmpSkillRx.Match($p)).Success) { $ua.Add(@('skill', $m.Groups[1].Value)) }
            elseif ($n.StartsWith('mcp__', $Ord)) { $ua.Add(@('mcp', (Used-OmpMcp $n.Substring(5) $mcps))) }
            elseif ($n -ceq 'write' -and $p.StartsWith('xd://mcp__', $Ord)) { $ua.Add(@('mcp', (Used-OmpMcp $p.Substring(10) $mcps))) }
        }
    }
    , $ua
}
function Used-Plugin([string]$name) { # the kit plugin whose skills/ has a skill NAME (in any source), else ''
    foreach ($d in Src-Dirs) {
        $pd = Join-Path $d 'plugins'; if (-not (Test-Path -LiteralPath $pd -PathType Container)) { continue }
        foreach ($p in @(Get-ChildItem -LiteralPath $pd -Directory -ErrorAction SilentlyContinue | Sort-Object Name)) {
            if (Test-Path -LiteralPath (Join-Path (Join-Path $p.FullName 'skills') $name) -PathType Container) { return $p.Name }
        }
    }
    ''
}
function Cmd-Used($rest) { # kit used --pid PID [--tool claude|codex|omp] [--dir DIR] [--json] : the skills and MCP servers that conversation used
    $use = '用法：kit used --pid <pid> [--tool claude|codex|omp] [--dir 資料夾] [--json]'
    $rest = @($rest); $cpid = ''; $tool = ''; $dir = ''; $json = $false
    for ($i = 0; $i -lt $rest.Count; $i++) {
        $a = [string]$rest[$i]
        if ($a -ceq '--json') { $json = $true; continue }
        if ($a -cne '--pid' -and $a -cne '--tool' -and $a -cne '--dir') { Die-C usage $use }
        if ($i + 1 -ge $rest.Count) { Die-C usage $use }
        $v = [string]$rest[++$i]
        if ($a -ceq '--pid') { $cpid = $v } elseif ($a -ceq '--tool') { $tool = $v } else { $dir = $v }
    }
    if ($cpid -cnotmatch '^[0-9]+\z') { Die-C usage $use }
    $g = Agent-Guess $cpid $tool $dir; $tool = [string]$g[0]; $dir = [string]$g[1]
    $al = Agent-Log $cpid $tool $dir; $log = $al[0]; $note = $al[1]
    $mcps = if ($tool -ceq 'omp') { Omp-McpNames $dir } else { @() }
    # the last turn; for each skill and MCP server how many times and its last turn (a sub-agent's: the turn that started last before it)
    $cur = 0; $top = 0; $order = New-List; $cnt = @{}; $lt = @{}; $ord = @{}; $seq = 0
    foreach ($v in (Files-Rows $tool $log $true $mcps)) {
        if ($v[0] -ceq 'turn') { $cur = [int]$v[2]; if ($cur -gt $top) { $top = $cur }; continue }
        if ($v[0] -cne 'skill' -and $v[0] -cne 'mcp') { continue }
        $k = $v[0] + "`t" + $v[1]; $u = if ($v[2] -ceq '-') { $cur } else { [int]$v[2] }
        if (-not $cnt.ContainsKey($k)) { $order.Add($k); $cnt[$k] = 0; $lt[$k] = 0 }
        $cnt[$k]++; if ($u -ge $lt[$k]) { $lt[$k] = $u }; $ord[$k] = ++$seq
    }
    $ks = @($order); for ($i = 0; $i -lt $ks.Count; $i++) { for ($j = $i + 1; $j -lt $ks.Count; $j++) {
        if ($lt[$ks[$j]] -gt $lt[$ks[$i]] -or ($lt[$ks[$j]] -eq $lt[$ks[$i]] -and $ord[$ks[$j]] -gt $ord[$ks[$i]])) { $x = $ks[$i]; $ks[$i] = $ks[$j]; $ks[$j] = $x } } }
    $sk = New-List; $mc = New-List; $human = New-List
    foreach ($k in $ks) {
        $kind, $n = $k -split "`t", 2; $c = $cnt[$k]; $u = $lt[$k]
        if ($kind -ceq 'skill') {
            $pl = Used-Plugin $n
            $sk.Add('{"name": ' + (Json-S $n) + ',' + $(if ($pl) { ' "plugin": ' + (Json-S $pl) + ',' } else { '' }) + ' "count": ' + $c + ', "turn": ' + $u + '}')
            $human.Add("skill ${n}" + $(if ($pl) { "（外掛 ${pl}）" } else { '' }) + "  ${c} 次，第 ${u} 輪")
        } else {
            $mc.Add('{"name": ' + (Json-S $n) + ', "count": ' + $c + ', "turn": ' + $u + '}')
            $human.Add("MCP ${n}  ${c} 次，第 ${u} 輪")
        }
    }
    if ($json) {
        $j = '{"tool": ' + (Json-S $tool) + ', "log": ' + (Json-S $log) + ', "dir": ' + (Json-S $dir) + ', "turn": ' + $top + ', "skills": [' + ($sk -join ', ') + '], "mcp": [' + ($mc -join ', ') + ']'
        if ($note) { $j += ', "note": ' + (Json-S $note) }
        Out-Json ($j + '}')
    } else {
        if ($note) { Warn $note }
        if ($human.Count -gt 0) { foreach ($h in $human) { Say $h } } else { Warn '這次對話還沒用到 skill 或 MCP' }
    }
}
function Agent-Log([string]$cpid, [string]$tool, [string]$dir) { # @(that agent's conversation log, why there is none)
    $log = ''; $note = ''
    if ($tool -ceq 'claude') { $s = Claude-Where $cpid $dir; if ($s) { $log = $s[2] }; if (-not $log) { $note = '找不到這個 Claude 的對話紀錄（~/.claude/projects）' } }
    elseif ($tool -ceq 'codex') { $log = Codex-Rollout $dir $cpid; if (-not $log) { $note = '找不到這個資料夾的 Codex 對話紀錄（~/.codex/sessions）' } }
    elseif ($tool -ceq 'omp') { $log = Omp-Session $cpid $dir; if (-not $log) { $note = '找不到這個 omp 的 session（~/.omp/agent/sessions）' } }
    elseif (-not $tool) { $note = '看不出是哪種 agent（用 --tool claude|codex|omp 指定）' }
    else { $note = "不認得這種 agent：${tool}（只認得 claude、codex、omp）" }
    , @([string]$log, $note)
}
function Cmd-Files($rest) { # kit files --pid PID [--tool claude|codex|omp] [--dir DIR] [--git] [--json] : the files that agent read or changed
    $use = '用法：kit files --pid <pid> [--tool claude|codex|omp] [--dir 資料夾] [--git] [--json]'
    $rest = @($rest); $cpid = ''; $tool = ''; $dir = ''; $git = $false; $json = $false
    for ($i = 0; $i -lt $rest.Count; $i++) {
        $a = [string]$rest[$i]
        if ($a -ceq '--git') { $git = $true; continue }
        if ($a -ceq '--json') { $json = $true; continue }
        if ($a -cne '--pid' -and $a -cne '--tool' -and $a -cne '--dir') { Die-C usage $use }
        if ($i + 1 -ge $rest.Count) { Die-C usage $use }
        $v = [string]$rest[++$i]
        if ($a -ceq '--pid') { $cpid = $v } elseif ($a -ceq '--tool') { $tool = $v } else { $dir = $v }
    }
    if ($cpid -cnotmatch '^[0-9]+\z') { Die-C usage $use }
    $g = Agent-Guess $cpid $tool $dir; $tool = [string]$g[0]; $dir = [string]$g[1]
    $al = Agent-Log $cpid $tool $dir; $log = $al[0]; $note = $al[1]
    $gits = if ($git) { Files-Git $dir } else { @() }
    $items = New-List; $human = New-List; $n = 0; $rows = Files-Rows $tool $log
    foreach ($e in (Files-Pick $rows $gits $dir)) {
        $tag = $e[0]; $p = $e[1]
        if ([IO.File]::Exists($p)) { $ex = 'true' } elseif ($tag -ceq 'read' -or $tag -ceq 'git') { continue } else { $ex = 'false' }
        $n++; if ($n -gt $FilesMax) { break }
        $items.Add('{"path": ' + (Json-S $p) + ', "tag": "' + $tag + '", "exists": ' + $ex + '}')
        $human.Add("$p  $tag" + $(if ($ex -ceq 'false') { '（已經不在）' } else { '' }))
    }
    $turns = New-List
    foreach ($u in (Files-Turns $rows $dir)) {
        if ($turns.Count -ge $TurnsMax) { break }
        $fl = New-List
        foreach ($e in $u[3]) {
            if ($fl.Count -ge $TurnFiles) { break }
            $tag = $e[0]; $p = $e[1]
            if ([IO.File]::Exists($p)) { $ex = 'true' } elseif ($tag -ceq 'read') { continue } else { $ex = 'false' }
            $fl.Add('{"path": ' + (Json-S $p) + ', "tag": "' + $tag + '", "exists": ' + $ex + '}')
        }
        if ($fl.Count -gt 0) { $turns.Add('{"n": ' + $u[0] + ', "at": "' + $u[1] + '", "text": "' + $u[2] + '", "files": [' + ($fl -join ', ') + ']}') }
    }
    if ($json) {
        $j = '{"tool": ' + (Json-S $tool) + ', "log": ' + (Json-S $log) + ', "dir": ' + (Json-S $dir) + ', "files": [' + ($items -join ', ') + '], "turns": [' + ($turns -join ', ') + ']'
        if ($note) { $j += ', "note": ' + (Json-S $note) }
        Out-Json ($j + '}')
    } else {
        if ($note) { Warn $note }
        if ($human.Count -gt 0) { foreach ($h in $human) { Say $h } } else { Warn '沒有看到讀過或改過的檔案' }
    }
}

# ---------- commands ----------
function Need-Init { if (-not (Test-Path -LiteralPath $Machine)) { Die-C not_init '還沒設定：先打  kit init <網址或資料夾>' } }
function Seen-All { foreach ($i in Available) { if ($null -eq (State-Get 'seen' $i)) { State-Set 'seen' $i 1 } } }
function Ver-Num([string]$v) { # sortable text for x.y.z ("+build" ignored); $null for a dev build or anything else
    $v = ($v -replace '\+.*$', '').Trim()
    if ($v -notmatch '^\d+(\.\d+){0,2}$') { return $null }
    $p = @($v.Split('.')) + @('0', '0')
    '{0:D9}{1:D9}{2:D9}' -f [long]$p[0], [long]$p[1], [long]$p[2]
}
function Wanted-Version { # the newest kit_version the sources ask for, when it is newer than this kit ('' otherwise)
    $best = Ver-Num $KitVersion; if (-not $best) { return '' }
    $need = ''
    foreach ($d in Src-Dirs) {
        foreach ($v in @(YGet (Join-Path $d 'kit.yaml') 'kit_version')) {
            $n = Ver-Num $v
            if ($n -and [string]::CompareOrdinal($n, $best) -gt 0) { $best = $n; $need = $v.Trim() }
        }
    }
    $need
}
function Version-Nag { # tell once when a source's kit.yaml wants a newer kit (not in the background, not when quiet)
    if ($script:Quiet -or $script:LogPath) { return }
    $need = Wanted-Version
    if (-not $need) { if ($null -ne (State-Get 'nag' 'kit_version')) { State-Del 'nag' 'kit_version' }; return }
    if ((State-Get 'nag' 'kit_version') -eq "${need} ${KitVersion}") { return }
    Say "kit：團隊要 kit ${need} 以上，你的是 ${KitVersion}。請打  kit self-update"
    State-Set 'nag' 'kit_version' "${need} ${KitVersion}"
}

function Cmd-Init($srcs) {
    $script:MAppr = ''; $script:MSigners = ''; $a = @($srcs); $srcs = @()
    for ($i = 0; $i -lt $a.Count; $i++) {
        if ($a[$i] -ceq '--approvals') { if ($i + 1 -ge $a.Count) { Die '--approvals 後面要接核准紀錄的 repo' }; $i++; $script:MAppr = "$($a[$i])"; continue }
        if ($a[$i] -ceq '--signers') { if ($i + 1 -ge $a.Count) { Die '--signers 後面要接 allowed_signers 檔' }; $i++; $script:MSigners = "$($a[$i])"; continue }
        $srcs += $a[$i]
    }
    if (@($srcs).Count -lt 1) { Die '用法：kit init <網址或資料夾> [更多來源...] [--approvals <repo> --signers <檔>]' }
    if ($script:MAppr -or $script:MSigners) {
        if (-not ($script:MAppr -and $script:MSigners)) { Die '--approvals 和 --signers 要一起給' }
        $sd = Split-Path -Parent $script:MSigners; if (-not $sd) { $sd = '.' }
        if (-not (Test-Path -LiteralPath $sd -PathType Container)) { Die "找不到 $($script:MSigners)" }
        $script:MSigners = Join-Path (Resolve-Path -LiteralPath $sd).ProviderPath (Split-Path -Leaf $script:MSigners)
        if (-not (Is-Url $script:MAppr)) {
            if (-not (Test-Path -LiteralPath $script:MAppr -PathType Container)) { Die "找不到 $($script:MAppr)" }
            $script:MAppr = (Resolve-Path -LiteralPath $script:MAppr).ProviderPath
        }
    }
    $list = @(foreach ($s in $srcs) {
        if (Has-Creds $s) { Die "網址裡有帳號或 token（$(Url-Safe $s)）：不要把密碼放進網址，先用 git clone 登入一次（Git 的認證管理會記住），再用不含帳號的網址" }
        if (Is-Url $s) { $s }
        elseif (Test-Path -LiteralPath $s -PathType Container) { Canon-Dir $s }
        else { Die "找不到資料夾：$s" }
    })
    Write-Machine $list @() @()
    foreach ($s in M-Sources) { Fetch-Source $s }
    Add-Includes $true
    Write-Machine (M-Sources) (Kit-Items 'recommended') @()
    Say "kit：設定好 $(@(M-Sources).Count) 個來源"
    Apply-All
    Seen-All
    Say 'kit：完成。打  kit list  看有哪些'
}
function Includes { # include: entries of every source; a local path is relative to the source that lists it
    Uniq @(foreach ($d in Src-Dirs) {
        foreach ($i in @(YGet (Join-Path $d 'kit.yaml') 'include')) {
            if (-not $i) { continue }
            if (Is-Url $i) { $i; continue }
            $p = if ([IO.Path]::IsPathRooted($i)) { $i } else { Join-Path $d $i }
            if (Test-Path -LiteralPath $p -PathType Container) { Canon-Dir $p } else { $p }
        }
    })
}
function Add-Includes([bool]$quietly = $false) { # add sources that a source includes but machine.yaml does not list yet (also chains)
    for ($n = 0; $n -lt 5; $n++) {
        $have = @(M-Sources); $dirs = @(Src-Dirs)
        # skip includes that are already a source (same URL, or the same folder as a clone)
        $more = @(@(Includes) | Where-Object { $_ -and $have -notcontains $_ -and $dirs -notcontains (Src-Dir $_) })
        if ($more.Count -eq 0) { return }
        Write-Machine (Uniq (@($have) + @($more))) @(M-Added) @(M-Removed)
        foreach ($s in $more) {
            Fetch-Source $s
            if (-not $quietly) { Say "kit：加了來源 ${s}（某個來源的 kit.yaml 引用它）" }
        }
    }
}
function Plan-All { # what kit sync will do with skills, everywhere it puts them: rows "DIR`tACTION`tNAME`tSUM" (Skills-Plan)
    $in = { param($d, $k, $names) foreach ($r in @(Skills-Plan $d $k $names)) { "$d`t$($r.a)`t$($r.n)`t$($r.sum)" } }
    foreach ($d in @(Dirs-Registered)) {                      # the folders' own first, as kit sync does
        if (-not (Test-Path -LiteralPath $d -PathType Container)) { continue }
        $skills = Of-Kind @(Dir-Items $d) 'skill'
        & $in (Join-Path (Join-Path $d '.claude') 'skills') (Dir-Kind $d 'skill') $skills
        $kd = Dir-Kind $d 'skill.agents'
        if ((Has-Codex) -or (Has-Omp) -or @(State-List $kd).Count -gt 0) { & $in (Join-Path (Join-Path $d '.agents') 'skills') $kd $skills }
    }
    $skills = Of-Kind (Wanted) 'skill'
    & $in (Join-Path $ClaudeDir 'skills') 'skill' $skills
    if ((Has-Codex) -or (Has-Omp)) { & $in $AgentsSkills 'skill.agents' $skills }
}
function Plan-Hash($rows) { # the number kit sync --expect checks (its own hash: unix/kit's differs, each checks its own)
    $sha = [Security.Cryptography.SHA256]::Create()
    $b = $sha.ComputeHash([Text.Encoding]::UTF8.GetBytes((@($rows) -join "`n") + "`n"))
    [string][BitConverter]::ToUInt32($b, 0)
}
function Sync-DryRun { # kit sync --dry-run [--force] : the sources brought up to date (in a copy: Dry-Sources), then what it would do with skills
    $rows = @(Plan-All); $f = $(if ($script:Force) { ' --force' } else { '' }); $shown = $false
    Say "kit sync$f 會這樣改 skill（只看 skill；rule、MCP 等照常更新）："
    $what = @{ add = '新增'; update = '更新'; replace = '你改過的先備份，再換新的'; remove = '拿掉'; drop = '你改過的先備份，再拿掉'
        keep = '不再要了，但你改過：留著，之後歸你'; modified = '你改過：跳過（--force 會先備份再換）'; foreign = '不是 kit 放的（git 有記錄）：跳過'; missing = '來源裡找不到：跳過'
        takeover = '不是 kit 放的：先備份，再換成 kit 的'; held = '固定在這一版（kit hold）：不換' }
    foreach ($row in $rows) {
        $c = $row -split "`t"
        if (-not $what.ContainsKey($c[1])) { continue }
        if ($c[1] -ceq 'held' -and (Dir-Hash (Split-Path -Parent (Find-Item 'skill' $c[2]))) -eq $c[3]) { continue }
        Say "  $(Here-Short ((Get-Location).ProviderPath) $c[0])/$($c[2])：$($what[$c[1]])"; $shown = $true
    }
    if (-not $shown) { Say '  （沒有要改的）' }
    $h = Plan-Hash $rows
    Say "清單的雜湊：${h}。要照這份做：kit sync$f --expect ${h}（到時候清單變了就什麼都不改）"
}
# kit sync --dry-run: the sources brought up to date in a copy, so the clones (rules point into them) and machine.yaml stay
# as they are (the same as unix/kit); the caller removes the copy. kit sync --expect brings the real ones to the same commits.
function Dry-Sources {
    $t = New-TempDir 'kit-dry.'; $src = Join-Path $t 'src'; Ensure-Dir $src
    foreach ($s in M-Sources) {
        if (-not (Is-Url $s)) { continue }
        $d = Src-Dir $s
        if (Test-Path -LiteralPath $d -PathType Container) { Copy-Item -LiteralPath $d -Destination (Join-Path $src (Src-Name $s)) -Recurse -Force }
    }
    $a = Approvals-Dir; if (Test-Path -LiteralPath $a -PathType Container) { Copy-Item -LiteralPath $a -Destination (Join-Path $src '.approvals') -Recurse -Force }   # (kit init --approvals)
    Copy-Item -LiteralPath $Machine -Destination (Join-Path $t 'machine.yaml') -Force
    $script:KitSrc = $src; $script:Machine = Join-Path $t 'machine.yaml'
    $t
}
# What the tools get from kit changes only when asked (the same as unix/kit): the automatic sync, kit add / rm and kit run
# keep the version this machine has; kit sync typed ($script:All) brings everything to the source's newest, kit sync --only
# KIND:NAME ($script:Only) just that one. Rules and MCP: from kit's own copy in store/ (Claude reads the rule there too).
# kit hold KIND NAME: not even kit sync changes it.
$script:Only = ''; $script:All = $false
$script:StoreDir = Join-Path $KitConf 'store'
function Is-Held([string]$k, [string]$n) { $null -ne (State-Get 'held' "${k}:$n") }
function Takes([string]$k, [string]$n) { # this sync brings the source's newest of something this machine already has
    if ($script:Only) { return $script:Only -ceq "${k}:$n" }; $script:All -and -not (Is-Held $k $n) }
function Item-File([string]$k, [string]$n) { # a rule's or MCP's file the tools get it from: kit's copy, the source's when this sync takes it
    $p = Find-Item $k $n; if (-not $p) { return $null }
    $d = Join-Path $script:StoreDir $(if ($k -ceq 'rule') { 'rules' } else { $k }); $s = Join-Path $d (Split-Path -Leaf $p)   # laid out as a source
    if (-not (Test-Path -LiteralPath $s -PathType Leaf) -or (Takes $k $n)) {
        try { Ensure-Dir $d; $tf = "$s.$PID"; Copy-Item -LiteralPath $p -Destination $tf -Force; Move-Item -LiteralPath $tf -Destination $s -Force }
        catch { Warn "沒辦法複製 $k $n 到 $d"; if (-not (Test-Path -LiteralPath $s -PathType Leaf)) { return $p } }
    }
    $s
}
function Cmd-Hold($a) { # kit hold KIND NAME [--off]
    $a = @($a | Where-Object { $null -ne $_ }); $use = '用法：kit hold rule|skill|mcp|plugin <名字> [--off]'
    if (-not ($a.Count -eq 2 -or ($a.Count -eq 3 -and $a[2] -ceq '--off')) -or -not $a[1]) { Die-C 'usage' $use }
    $k = $a[0]; $n = $a[1]
    if ($k -cnotin 'rule', 'skill', 'mcp', 'plugin') { Die-C 'usage' $use }
    Need-Init
    if (-not (Find-Item $k $n)) { Die-C 'not_found' "找不到 ${k}:${n}（打 kit list 看有哪些）" }
    if ($a.Count -eq 3) { State-Del 'held' "${k}:$n"; Say "kit：$k $n 不再固定，kit sync 會換成來源最新的" }
    else { State-Set 'held' "${k}:$n" ([DateTimeOffset]::UtcNow.ToUnixTimeSeconds()); Say "kit：$k $n 固定在這台現在用的這一版：kit sync 也不換它；要換：kit sync --only ${k}:$n" }
}
# ---------- after kit add / rm / sync: the agents already open pick it up (the same as unix/kit's tell_after) ----------
# Herdr's hc lists this machine's terminals; what each tool needs about a kind added or changed is the Kit panel's
# table (herdr-jay kit mod context.js RELOAD / needOf / reloadPlan): "reload" (/reload-plugins), "relaunch" (read only
# when a conversation starts: a kit pending for your OK, never closed by kit) or nothing. What was taken off, and a rule
# added by kit add, is told in a message instead. What changed comes from state.tsv's ver lines before and after.
function Jp($o, [string]$name) { if ($o -is [psobject] -and $o.PSObject.Properties[$name]) { $o.$name } else { $null } }   # a field, $null when missing
function Hc-Out([string[]]$a, [switch]$Err) { # what hc prints (-Err: its errors too); $script:HcRc its exit code
    if ($script:HcLegacy) { $a = @($a | ForEach-Object { [regex]::Replace($_, '(\\*)"', '$1$1\"') }) }   # PowerShell 5.1 (and pwsh before 7.3) hands a " inside an argument on as it is: hc would get the words cut in pieces
    $old = $ErrorActionPreference; $ErrorActionPreference = 'Continue'
    try { $o = if ($Err) { (& hc @a 2>&1 | ForEach-Object { "$_" }) -join "`n" } else { (& hc @a 2>$null | ForEach-Object { "$_" }) -join "`n" }; $script:HcRc = $LASTEXITCODE }
    finally { $ErrorActionPreference = $old }
    $o
}
function Herdr-State([string]$s) { # from Claude's hooks, tell Herdr what Claude is doing (as unix/kit's herdr_state): a resumed big
    # conversation sends none itself (#86); its hooks run in a hidden console here, so through hc report (core 1626018+; an older hc: nothing)
    if (-not $env:HC_TERMINAL_ID -or $env:CLAUDECODE -cne '1') { return }
    try { [void](Hc-Out @('report', $s, '--app', 'claude-code')) } catch { }
}
function Herdr-Said([string]$hin) { # from Claude's Stop hook, what it last said (its transcript, as kit agents --open) kept on its terminal: hc report --said (as unix/kit's herdr_said; an older hc: nothing)
    if (-not $env:HC_TERMINAL_ID -or $env:CLAUDECODE -cne '1' -or -not (Has-Command 'hc')) { return }
    try { $tp = [string](Jp ($hin | ConvertFrom-Json) 'transcript_path') } catch { return }
    if (-not $tp -or -not (Test-Path -LiteralPath $tp -PathType Leaf)) { return }
    $s = [string](Open-Said @($tp)); if (-not $s) { return }
    try { [void](Hc-Out @('report', 'idle', '--app', 'claude-code', '--said', $s)) } catch { }
}
function Hc-Json([string[]]$a) { $j = $null; try { $j = (Hc-Out $a) | ConvertFrom-Json } catch { }; $j }
function Hc-Terms { # this machine's live terminals that run an agent (hc ls --json): @{address, agent, status}
    if (-not (Has-Command 'hc')) { return }
    foreach ($t in @(Jp (Hc-Json @('ls', '--json')) 'terminals')) {
        $a = [string](Jp $t 'address'); $g = [string](Jp $t 'agent')
        if ($a -and -not $a.Contains('/') -and $g -and [string](Jp $t 'state') -ceq 'live') { @{ address = $a; agent = $g; status = [string](Jp $t 'status') } }
    }
}
$script:Relaunch = Join-Path $KitConf 'relaunch.tsv'    # the agents here that read the change only when started again: "address TAB tool TAB what TAB its program's pid" (as unix/kit)
function Relaunch-Live($rows) { foreach ($r in $rows) { $f = ([string]$r).Split("`t"); if ($f.Count -lt 4 -or -not $f[0]) { continue }; if ($f[3] -match '^[0-9]+$' -and -not (Get-Process -Id ([int]$f[3]) -ErrorAction SilentlyContinue)) { continue }; [string]$r } }   # (relaunched: gone)
function Relaunch-Put($rows) { # those rows over the ones of the same address; the others kept while their program runs (as unix/kit's relaunch_put)
    $as = @{}; foreach ($r in $rows) { $as[([string]$r).Split("`t")[0]] = 1 }
    $old = @(if (Test-Path -LiteralPath $script:Relaunch -PathType Leaf) { [IO.File]::ReadAllText($script:Relaunch, $Utf8).Split("`n") | Where-Object { $_ -and -not $as.ContainsKey($_.Split("`t")[0]) } })
    $l = @(Relaunch-Live (@($rows) + $old))
    try { [IO.File]::WriteAllText($script:Relaunch, $(if ($l.Count) { ($l -join "`n") + "`n" } else { '' }), $Utf8) } catch { }
}
$script:Compacts = Join-Path $KitConf 'compact.tsv'    # the Kit panel's 自動壓縮 per agent: "address TAB queued|sent|done TAB when (epoch)"; older than 30 minutes: gone (as unix/kit)
function Cmd-Compact($rest) { # kit compact ADDRESS queued|sent|done|clear : the Kit panel says where its 自動壓縮 of that agent is (as unix/kit's cmd_compact)
    $rest = @($rest | Where-Object { $null -ne $_ }); $use = '用法：kit compact <位址> queued|sent|done|clear'
    if ($rest.Count -ne 2 -or -not $rest[0] -or $rest[0] -match '[\s"\\]' -or $rest[1] -cnotin 'queued', 'sent', 'done', 'clear') { Die-C usage $use }
    $a = [string]$rest[0]; $now = Unix-Now; [void](New-Item -ItemType Directory -Force -Path $KitConf)
    $l = New-List
    if (Test-Path -LiteralPath $script:Compacts -PathType Leaf) { foreach ($r in [IO.File]::ReadAllText($script:Compacts, $Utf8).Split("`n")) { $f = $r.TrimEnd("`r").Split("`t"); if ($f.Count -ge 3 -and $f[0] -cne $a -and $f[2] -match '^[0-9]+$' -and $now - [long]$f[2] -le 1800) { $l.Add($r.TrimEnd("`r")) } } }
    if ($rest[1] -cne 'clear') { $l.Add("$a`t$($rest[1])`t$now") }
    Write-Text $script:Compacts $(if ($l.Count) { ($l -join "`n") + "`n" } else { '' })
}
function Compact-Json { # the 自動壓縮 states as JSON items: {"address", "state", "at"} (the last 30 minutes; as unix/kit's compact_json)
    if (-not (Test-Path -LiteralPath $script:Compacts -PathType Leaf)) { return '' }
    $now = Unix-Now
    (@([IO.File]::ReadAllText($script:Compacts, $Utf8).Split("`n") | ForEach-Object { $f = $_.TrimEnd("`r").Split("`t"); if ($f.Count -ge 3 -and $f[2] -match '^[0-9]+$' -and $now - [long]$f[2] -le 1800) { '{"address": ' + (Json-S $f[0]) + ', "state": ' + (Json-S $f[1]) + ', "at": ' + $f[2] + '}' } })) -join ', '
}
function Hold-Conf { ([string](Office-Get 'hold') -replace '\s+', ' ').Trim() }   # office.conf's hold=, spaces and tabs as one space, none at the ends (as unix/kit's hold_conf)
function Hold-Now([switch]$Quiet) { # $true inside office.conf's hold= (HH:MM-HH:MM [D-D], days 1 Monday .. 7 Sunday, default 1-5, this machine's
    # clock): kit starts no agent again (status lists no relaunch) and self-update waits; past midnight, past Sunday; one it cannot read holds too (as unix/kit's hold_now)
    $h = Hold-Conf; if (-not $h) { return $false }
    $m = [regex]::Match($h, '^((?:[01][0-9]|2[0-3]):[0-5][0-9])-((?:[01][0-9]|2[0-3]):[0-5][0-9])(?: ([1-7])-([1-7]))?\z')
    if (-not $m.Success) { if (-not $Quiet) { Warn "office.conf 的 hold= 看不懂（寫 HH:MM-HH:MM，可加 1-5），當成在時段裡（不重開、不更新）：$h" }; return $true }
    $now = Get-Date; $dw = [int]$now.DayOfWeek; if ($dw -eq 0) { $dw = 7 }
    $d1 = if ($m.Groups[3].Success) { [int]$m.Groups[3].Value } else { 1 }; $d2 = if ($m.Groups[4].Success) { [int]$m.Groups[4].Value } else { 5 }
    if ($(if ($d1 -le $d2) { $dw -lt $d1 -or $dw -gt $d2 } else { $dw -lt $d1 -and $dw -gt $d2 })) { return $false }
    $t = $now.ToString('HH:mm', [Globalization.CultureInfo]::InvariantCulture); $a = $m.Groups[1].Value; $b = $m.Groups[2].Value
    $ge = [string]::CompareOrdinal($t, $a) -ge 0; $le = [string]::CompareOrdinal($t, $b) -le 0
    if ([string]::CompareOrdinal($a, $b) -gt 0) { $ge -or $le } else { $ge -and $le }
}
function Relaunch-Json { # the relaunch list as JSON items: {"address", "tool", "what"}; none inside hold= (as unix/kit's relaunch_json)
    if (-not (Test-Path -LiteralPath $script:Relaunch -PathType Leaf)) { return '' }
    if (Hold-Now -Quiet) { return '' }
    (@(Relaunch-Live ([IO.File]::ReadAllText($script:Relaunch, $Utf8).Split("`n")) | ForEach-Object { $f = $_.Split("`t"); '{"address": ' + (Json-S $f[0]) + ', "tool": ' + (Json-S $f[1]) + ', "what": ' + (Json-S $f[2]) + '}' })) -join ', '
}
function Hc-Get([string]$a) { # its record (hc get --json): @{pid, fpid (its program's), cwd, status, ms (status_ms), msg}
    $j = Hc-Json @('get', $a, '--json'); $f = Jp $j 'foreground'; $s = Jp $j 'status'; $r = Jp $j 'report'
    $cwd = [string](Jp $f 'cwd'); if (-not $cwd) { $cwd = [string](Jp $j 'cwd') }
    $msg = [string](Jp $r 'msg'); if (-not $msg) { $msg = [string](Jp $s 'msg') }
    @{ pid = [string](Jp $j 'pid'); fpid = [string](Jp $f 'pid'); cwd = $cwd; status = $(if ($s -is [string]) { $s } else { [string](Jp $s 'state') }); ms = [string](Jp $j 'status_ms'); msg = ($msg -replace '[\t\r\n]', ' ') }
}
function Hc-Tool([string]$g) { switch -CaseSensitive ($g) { { $_ -in 'claude-code', 'claude' } { 'claude' } 'codex' { 'codex' } { $_ -in 'omp', 'pi' } { 'omp' } default { '' } } }   # Herdr's agent -> kit's tool
function Tool-TitleOf([string]$t) { switch ($t) { 'claude' { 'Claude Code' } 'codex' { 'Codex' } default { 'omp' } } }
function Tell-Ver { # state.tsv's ver lines (what each tool has from kit): "KIND TAB tool:kind:name" -> its value
    $d = New-Dict 'string'
    foreach ($r in @(State-Rows)) { $f = $r.Split("`t"); if ($f.Count -gt 1 -and ($f[0] -ceq 'ver' -or ($f[0].StartsWith('dir:', $Ord) -and $f[0].EndsWith(':ver', $Ord)))) { $d[$f[0] + "`t" + $f[1]] = $(if ($f.Count -gt 2) { $f[2] } else { '' }) } }
    , $d
}
function Plugin-Hooks([string]$d) { # it brings hooks (hooks/*.json, or plugin.json's hooks)
    if (@(Get-ChildItem -Path (Join-Path $d 'hooks/*.json') -File -ErrorAction SilentlyContinue).Count -gt 0) { return $true }
    $pj = Join-Path $d '.claude-plugin/plugin.json'; (Test-Path -LiteralPath $pj) -and $null -ne (Json-Get $pj 'hooks')
}
function Pend-TellCard([string]$n, [string]$f, [string]$id, [string]$text, [string]$from, [string]$what, [string]$asker, [string]$here) { # a question kept
    # with --task N answered: the card's takers and the ones with an action not done on it hear it (as unix/kit's pend_tell_card; home/t2, #95)
    $out = @(Task-Cards 'tabs' @($n)); $ch = if ($out.Count -gt 0) { [string]$out[0] } else { '' }
    $msg = '[#' + $(if ($ch) { "$ch #" }) + $n + "] 站長答了 ${id}：「${text}」（在 $(if ($from) { $from } else { 'terminal' }) 答的；題目：${what}）"
    $ts = New-List
    foreach ($x in @(if ($out.Count -gt 1) { $out[1..($out.Count - 1)] })) { $t = ([string]$x).Split([char]31)[0]; if ($t -and -not $ts.Contains($t)) { $ts.Add($t) } }
    $o = [ordered]@{}; $k = 0
    foreach ($l in [IO.File]::ReadAllLines($f, $Utf8)) { $e = $l.Split("`t"); if ($e.Count -lt 6 -or $e[0] -cnotmatch '^[0-9]+\z') { continue }
        if ($e[1] -ceq 'act') { $k++; $o["$k"] = $e[5].Substring($e[5].IndexOf('|') + 1) } elseif ($e[1] -ceq 'give') { $g = $e[5].Split('|'); if ($g.Count -gt 1) { $o[[string][long]('0' + $g[0])] = $g[1] } } elseif ($e[1] -ceq 'actdone') { $o.Remove([string][long]('0' + $e[5])) } }
    foreach ($ag in @($o.Values)) { if (-not $ag) { continue }; $t = if ($ag.Contains('/')) { $ag } else { Task-AgentTab $ag }; if ($t -and -not $ts.Contains($t)) { $ts.Add($t) } }
    foreach ($t in $ts) { if ($t -ceq $asker -or $t -ceq $here) { continue }; try { [void](Tell-Send $t $msg "task:${n}:answer:${id}") } catch { } }
}
function Tell-Send([string]$a, [string]$text, [string]$key = '', [string]$ttl = '') { # $true when hc took it: queued until it stops working ($script:TellHc 'queue'),
    # or, an hc without --queue ('old'), typed only when it is idle. One queued entry per key: /reload-plugins once, a message by its text (KEY given: by that,
    # the newest one replacing the one still queued; the time it was sent first, HH:MM). TTL (else $script:TellTtl): seconds it may wait, when this hc has --ttl
    $k = if ($text -ceq '/reload-plugins') { 'reload' } elseif ($key) { $key } else { "reload:$text" }
    if ($key) { $text = (Get-Date -Format 'HH:mm') + ' ' + $text }
    if (-not $ttl) { $ttl = [string]$script:TellTtl }; if ($ttl -cnotmatch '^[0-9]+\z' -or $ttl -ceq '0' -or -not (Hc-Has 'send' '--ttl')) { $ttl = '' }   # (no window: none)
    if ($script:TellHc -cne 'old') {
        $o = Hc-Out @(@('send', '--json', '--queue', '--key', $k) + @(if ($ttl) { '--ttl', $ttl }) + @($a, $text)) -Err
        if ($script:HcRc -eq 0 -and $o.Contains('"queued":true')) { $script:TellHc = 'queue'; return $true }
        if (-not $o.Contains('--queue')) { return $false }
        $script:TellHc = 'old'
    }
    [void](Hc-Out @('send', '--json', '--if', 'idle', $a, $text) -Err); $script:HcRc -eq 0
}
function Hc-Has([string]$sub, [string]$flag = '') { # this hc has that subcommand (FLAG: that flag on it), asked once per run (as unix/kit's hc_has)
    $k = "$sub $flag"; if (-not $script:HcHas.ContainsKey($k)) { $o = Hc-Out @($sub, '--help') -Err; $script:HcHas[$k] = $(if ($flag) { $o.Contains($flag) } else { $script:HcRc -eq 0 }) }
    $script:HcHas[$k]
}
function Task-EvKeys([string]$n, [string]$f, [string[]]$ks) { # the hc keys an event woke those actions (KS: numbers, or 'all') of card N under (task:N:event:kind:key,
    # the key as events.tsv has it: a sha either one a prefix of the other); a wait another action not done still has: not its (one message) (as unix/kit's task_evkeys)
    $al = $ks -ccontains 'all'; $W = @{}; $D = @{}
    foreach ($l in @([IO.File]::ReadAllLines($f, $Utf8))) { $c = $l.Split("`t"); if ($c.Count -lt 6 -or $c[0] -cnotmatch '^[0-9]+\z') { continue }
        if ($c[1] -ceq 'wait') { $k = $c[5]; $p = $k.IndexOf('|'); if ($p -ge 0) { $k = $k.Substring(0, $p) }; $W[[string][long]('0' + $k)] = $c[4] } elseif ($c[1] -ceq 'actdone') { $D[[string][long]('0' + $c[5])] = 1 } }
    $m = New-List; foreach ($k in $W.Keys) { if ($al -or $ks -ccontains $k) { if (-not $m.Contains($W[$k])) { $m.Add($W[$k]) } } }
    if (-not $al) { foreach ($k in $W.Keys) { if ($ks -cnotcontains $k -and -not $D.ContainsKey($k)) { [void]$m.Remove($W[$k]) } } }
    $ef = Join-Path $TaskDir 'events.tsv'; if ($m.Count -eq 0 -or -not (Test-Path -LiteralPath $ef -PathType Leaf)) { return }
    $seen = @{}
    foreach ($l in @([IO.File]::ReadAllLines($ef, $Utf8))) { $c = $l.Split("`t"); if ($c.Count -lt 3) { continue }
        foreach ($w in $m) { $p = $w.IndexOf(':'); $kd = $w.Substring(0, $p); $y = $w.Substring($p + 1); if ($c[1] -cne $kd) { continue }
            $hit = if ($kd -cin 'ci', 'scratch', 'review') { $c[2].StartsWith($y, [StringComparison]::Ordinal) -or $y.StartsWith($c[2], [StringComparison]::Ordinal) } else { $c[2] -ceq $y }
            if ($hit -and -not $seen.ContainsKey("$($c[1]):$($c[2])")) { $seen["$($c[1]):$($c[2])"] = 1; "task:${n}:event:$($c[1]):$($c[2])" } } }
}
function Meet-Unqueue([string]$n, [string]$f, [string]$m) { # meeting M of card N closed: its question still queued for a member who has not had it
    # yet, dropped (as unix/kit's meet_unqueue; t1cy, #140)
    if (-not (Has-Command 'hc') -or -not (Hc-Has 'unqueue')) { return }
    $i = 0; $j = 0; $hit = $null
    foreach ($l in @([IO.File]::ReadAllLines($f, $Utf8))) { $i++; $c = $l.Split("`t"); if ($c.Count -ge 5 -and $c[0] -cmatch '^[0-9]+\z' -and $c[1] -ceq 'meet') { $j++; if ("$j" -ceq $m) { $hit = @($c[0], $i, $(if ($c.Count -gt 5) { $c[5] } else { '' })); break } } }
    if (-not $hit) { return }
    $k = "task:${n}:$($hit[0]):$($hit[1])"; Task-Unqueue $n $f @($k)
    foreach ($a in ([string]$hit[2]).Split(',')) { if (-not $a) { continue }; $t = if ($a.Contains('/')) { $a } else { Task-AgentTab $a }; if ($t) { [void](Hc-Out @('unqueue', $t, '--key', $k) -Err) } }
}
function Task-Unqueue([string]$n, [string]$f, [string[]]$keys) { # drop what is still queued under those keys (hc unqueue, when this hc has it) in each tab of card N
    # (the tabs that took it, each action's agent's tab) (as unix/kit's task_unqueue)
    if (-not (Has-Command 'hc') -or -not (Hc-Has 'unqueue')) { return }
    $out = @(Task-Cards 'tabs' @($n)); $ts = New-List
    foreach ($x in @(if ($out.Count -gt 1) { $out[1..($out.Count - 1)] })) { $t = ([string]$x).Split([char]31)[0]; if ($t -and -not $ts.Contains($t)) { $ts.Add($t) } }
    foreach ($l in @([IO.File]::ReadAllLines($f, $Utf8))) { $c = $l.Split("`t"); if ($c.Count -ge 6 -and $c[0] -cmatch '^[0-9]+\z' -and ($c[1] -ceq 'act' -or $c[1] -ceq 'give')) { $ag = $c[5].Substring($c[5].IndexOf('|') + 1); if ($ag) { $t = Task-AgentTab $ag; if ($t -and -not $ts.Contains($t)) { $ts.Add($t) } } } }
    foreach ($t in $ts) { foreach ($k in $keys) { [void](Hc-Out @('unqueue', $t, '--key', $k) -Err) } }
}
function Tell-Norm([string]$p) { $s = $p.Replace('\', '/').TrimEnd('/'); if ($s -match '^[A-Za-z]:') { $s.ToLowerInvariant() } else { $s } }   # a Windows path compares without case
function Tell-Need([string]$t, [string]$k, [bool]$hk, [string]$cm) { # what TOOL needs about a KIND added or changed (hk: a plugin with hooks)
    if ($t -ceq 'omp' -and $k -ceq 'plugin' -and $hk) { return 'relaunch' }
    if ($t -ceq 'claude' -and $k -ceq 'mcp' -and $cm -ceq 'plugin') { return 'reload' }
    $tab = @{ claude = @{ skill = 'none'; plugin = 'reload'; mcp = 'relaunch'; rule = 'relaunch' }; omp = @{ skill = 'reload'; plugin = 'reload'; mcp = 'reload'; rule = 'relaunch' }; codex = @{ skill = 'none'; plugin = 'relaunch'; mcp = 'relaunch'; rule = 'none' } }
    if ($tab.ContainsKey($t) -and $tab[$t].ContainsKey($k)) { $tab[$t][$k] } else { 'none' }
}
$script:ListLocked = $false; $script:ListLog = ''; $script:TellBefore = $null; $script:TellJson = $false; $script:NoTell = $false; $script:TellHc = ''; $script:HcHas = @{}; $script:TellTtl = ''; $script:TaskKey = ''
function Tell-After([string]$verb) { # tell each open agent here what the change since $TellBefore means for it
    $js = New-List
    $rows = New-List; $after = Tell-Ver; $b = if ($script:TellBefore) { $script:TellBefore } else { New-Dict 'string' }
    $row = { param($op, $k) $f = $k.Split("`t"); $t = $f[1].Split(':', 3); $d = if ($f[0] -ceq 'ver') { '' } else { $f[0].Substring(4, $f[0].Length - 8) }; "$op`t$($t[0])`t$($t[1])`t$($t[2])`t$d" }
    foreach ($k in $after.Keys) { if (-not $b.ContainsKey($k)) { $rows.Add((& $row 'add' $k)) } elseif ($b[$k] -cne $after[$k]) { $rows.Add((& $row 'chg' $k)) } }
    foreach ($k in $b.Keys) { if (-not $after.ContainsKey($k)) { $rows.Add((& $row 'gone' $k)) } }
    [string[]]$ra = $rows.ToArray(); [Array]::Sort($ra, [StringComparer]::Ordinal)
    $ags = New-List 'object'
    if ($ra.Count -and -not $script:NoTell) {
        foreach ($x in @(Hc-Terms)) {
            $t = Hc-Tool $x.agent; if (-not $t) { continue }
            $g = Hc-Get $x.address
            if ($g.pid -and (Other-User $g.pid)) { continue }   # run as another account (sudo -i): its own kit
            $ags.Add(@{ address = $x.address; tool = $t; cwd = $g.cwd; fpid = $g.fpid })
        }
    }
    if ($ags.Count) {
        $cm = State-Get 'claude_mcp' 'account'; if (-not $cm) { $cm = 'config' }
        $rowT = @(foreach ($r in $ra) { $f = $r.Split("`t"); @{ op = $f[0]; tool = $f[1]; kind = $f[2]; name = $f[3]; dir = $f[4] } })
        # the plugins that bring hooks (omp reads those only when it starts; one taken off keeps running them), where
        # each rule added is (the file the tools read: kit's copy)
        $hooks = @{}; $rp = @{}
        foreach ($r in $rowT) {
            if ($r.kind -ceq 'plugin' -and -not $hooks.ContainsKey($r.name)) { $p = Find-Item 'plugin' $r.name; $hooks[$r.name] = [bool]$p -and (Plugin-Hooks (Split-Path -Parent (Split-Path -Parent $p))) }
            if ($r.op -ceq 'add' -and $r.kind -ceq 'rule' -and -not $rp.ContainsKey($r.name)) { $p = Join-Path $StoreDir "rules/$($r.name).md"; if (-not (Test-Path -LiteralPath $p)) { $p = Find-Item 'rule' $r.name }; $rp[$r.name] = [string]$p }
        }
        $kinds = @('rule', 'skill', 'mcp', 'plugin'); $kname = @{ rule = '規則'; skill = '技能'; mcp = 'MCP'; plugin = '外掛' }
        $queued = New-List; $sent = New-List; $left = New-List; $failed = New-List; $rl = New-List; $rlw = New-List; $nrl = 0; $rls = New-List
        foreach ($ag in $ags) {
            $t = $ag.tool; $c = Tell-Norm $ag.cwd
            $add = @{}; $gone = @{}; $gd = @{}; $ras = New-List; $rd = $false; $ah = $false; $gh = $false; $seen = @{}
            foreach ($r in $rowT) {
                $d = if ($r.dir) { Tell-Norm $r.dir } else { '' }
                if ($r.tool -cne $t -or ($d -and $c -cne $d -and -not $c.StartsWith("$d/", $Ord))) { continue }
                $k = $r.kind
                if ($r.op -ceq 'gone') { if (-not $seen.ContainsKey("$k`t$($r.name)")) { $seen["$k`t$($r.name)"] = 1; if (-not $gone.ContainsKey($k)) { $gone[$k] = New-List }; $gone[$k].Add($r.name); if ($d) { $gd[$k] = $true } }; if ($k -ceq 'plugin' -and $hooks[$r.name]) { $gh = $true } }
                elseif ($k -ceq 'rule' -and $verb -ceq 'add' -and $r.op -ceq 'add') { if (-not $seen.ContainsKey("$k`t$($r.name)")) { $seen["$k`t$($r.name)"] = 1; $ras.Add($r.name); if ($d) { $rd = $true } } }
                else { $add[$k] = $true; if ($k -ceq 'plugin' -and $hooks[$r.name]) { $ah = $true } }
            }
            $rel = $false; $rld = $false; $whats = New-List
            foreach ($k in $kinds) { if ($add[$k]) { $w = Tell-Need $t $k $ah $cm; if ($w -ceq 'relaunch') { $rel = $true; $whats.Add($kname[$k]) } elseif ($w -ceq 'reload') { $rld = $true } } }
            $off = if ($gh) { if ($t -ceq 'claude') { 'reload' } else { 'relaunch' } } else { '' }
            if ($off -ceq 'relaunch') { $rel = $true; if (-not $whats.Contains('外掛')) { $whats.Add('外掛') } }
            $texts = New-List
            if ($ras.Count -and $t -cne 'codex') {   # a rule added: told as a message (where it is), so no one has to close anything
                $ps = @($ras | ForEach-Object { $rp[$_] } | Where-Object { $_ }) -join '、'
                $texts.Add("kit 剛把規則 $($ras -join '、') 加到$(if ($rd) { '這個資料夾' } else { '整個帳號' })（這個對話開始時還沒有）：$(if ($ps) { "請先讀 $ps，" })之後照它做")
            }
            if (-not $rel) { foreach ($k in $kinds) {
                if (-not $gone.ContainsKey($k) -or ($k -ceq 'rule' -and $t -ceq 'codex') -or ($k -ceq 'plugin' -and $off -ceq 'reload')) { continue }
                $wh = if ($gd[$k]) { '這個資料夾' } else { '整個帳號' }; $l = $gone[$k] -join '、'
                $texts.Add($(switch ($k) { 'rule' { "kit 剛從${wh}拿掉規則 ${l}：之後不用再照它做" } 'skill' { "kit 剛從${wh}拿掉技能 ${l}：之後不要再用它" } 'mcp' { "kit 剛從${wh}拿掉 MCP ${l}：之後不要再用它的工具" } default { "kit 剛從${wh}拿掉外掛 ${l}：之後不要再用它的技能和指令" } }))
            } }
            if (-not $rel -and ($rld -or $off -ceq 'reload')) { $texts.Add('/reload-plugins') }
            $n = if ($rel) { 'relaunch' } elseif ($texts.Count) { 'reload' } else { 'none' }
            $ok = $texts.Count -gt 0; $q = $ok; $un = New-List
            foreach ($x in $texts) {
                if (-not $un.Count -and (Tell-Send $ag.address $x)) { if ($script:TellHc -cne 'queue') { $q = $false } }
                else { $ok = $false; $q = $false; $un.Add($x) }
            }
            if ($ok -and $q) { $queued.Add($ag.address) } elseif ($ok) { $sent.Add($ag.address) }
            elseif ($un.Count -and $script:TellHc -ceq 'old') { $left.Add("$($ag.address)：$($un -join ' ／ ')") } elseif ($un.Count) { $failed.Add("$($ag.address)：$($un -join ' ／ ')") }
            if ($rel) { $nrl++; foreach ($w in $whats) { if (-not $rlw.Contains($w)) { $rlw.Add($w) } }   # (at most 6 named: kit pending takes one line of 300 bytes)
                $rls.Add("$($ag.address)`t$t`t$($whats -join '、')`t$($ag.fpid)")
                if ($nrl -le 6) { $rl.Add("$($ag.address) $(Tool-TitleOf $t)") } elseif ($nrl -eq 7) { $rl[5] += '…' } }
            $js.Add("{`"address`": $(Json-S $ag.address), `"tool`": $(Json-S $t), `"need`": `"$n`", `"sent`": $(if ($ok -and -not $q) { 'true' } else { 'false' }), `"queued`": $(if ($ok -and $q) { 'true' } else { 'false' })}")
        }
        if ($queued.Count) { Say "kit：已排隊告訴 $($queued -join '、') 改了什麼（它停下來就送）" }
        if ($sent.Count) { Say "kit：已告訴 $($sent -join '、') 改了什麼" }
        if ($left.Count) { Say "kit：在忙的沒告訴（這台的 hc 還不能排隊，更新 Herdr 就可以）；要的話等它停下來自己打：$($left -join '；')" }
        if ($failed.Count) { Say "kit：沒送出；要的話自己打：$($failed -join '；')" }
        # shortcut: one kit pending for all of them; a newer change replaces the list, so one still waiting from before may drop off it
        if ((Office-Get 'relaunch') -ceq 'ask') { if ($nrl) { Kit-PendingAsk 'relaunch' "要你同意：重開 $nrl 個 agent（$($rl -join '、')）才讀得到新的$($rlw -join '、')" } }
        elseif ($nrl) { Relaunch-Put $rls.ToArray() }                # relaunch=auto (the default): kit status --json lists them, the Kit panel relaunches them
    }
    if ($script:TellJson) { Out-Json "{`"kit`": $(Json-S $KitVersion), `"agents`": [$($js -join ', ')]}" }
}
function Cmd-Sync([string]$dry = '', [string]$expect = '') { # kit sync [--force] [--dry-run | --expect HASH]
    Need-Init
    if ($dry) {
        $t = Dry-Sources
        try { foreach ($s in M-Sources) { Fetch-Source $s }; Add-Includes; Sync-DryRun }
        finally { Remove-Item -LiteralPath $t -Recurse -Force -ErrorAction SilentlyContinue }
        return
    }
    foreach ($s in M-Sources) { Fetch-Source $s }
    Add-Includes
    if ($expect -and (Plan-Hash @(Plan-All)) -ne $expect) {
        Die-C 'plan-changed' "skill 的清單跟 --dry-run 那時候不一樣了（來源更新了，或你改了某個 skill）：什麼都沒改。再打一次  kit sync$(if ($script:Force) { ' --force' }) --dry-run  看新的清單"
    }
    Apply-Dirs                                                # first: a folder that is gone leaves the list Codex's trust comes from
    Apply-All
    Commit-HooksPut                                           # each channel repo here: its commits name a task card
    if ((Office-Get 'relaunch') -cne 'ask') { Kit-PendingDone 'relaunch' }   # relaunch=auto: not asked (kit status --json's relaunch instead)
    $new = @(foreach ($i in Available) { if ($null -eq (State-Get 'seen' $i)) { $i } })
    if ($new.Count -gt 0) { Say "kit：新： $($new -join ' ')  （要用就 kit add <種類> <名字>）" }
    Seen-All
    Version-Nag
}
# Is this Claude saving its transcript? (the same as unix/kit) A Claude Code started from inside another Claude's
# shell inherits CLAUDE_CODE_CHILD_SESSION=1 and then writes no transcript (no /resume);
# CLAUDE_CODE_FORCE_SESSION_PERSISTENCE=1 makes it save again. Claude gives its hooks CHILD_SESSION=1 too, so this
# reads the environment of the claude process (the nearest parent named claude), not kit's own.
# Windows: the parent and the environment come from that process's PEB (ntdll NtQueryInformationProcess and
# ReadProcessMemory, declared at run time, so no Add-Type and no compiler); 64-bit PowerShell only, anything that
# cannot be read means no warning. Claude hands CHILD_SESSION to its children without setting it on itself, so the
# PEB (the process's current environment) still shows what it was started with.
# Codex and omp only skip their session log when told to (codex exec --ephemeral, omp --no-session): nothing to check.
$script:NtApi = $null
function Nt-Api {
    if ($script:NtApi) { return $script:NtApi }
    $ab = [Reflection.Emit.AssemblyBuilder]::DefineDynamicAssembly((New-Object Reflection.AssemblyName 'KitNt'), 'Run')
    $tb = $ab.DefineDynamicModule('KitNt').DefineType('KitNt', 'Public, Class')
    foreach ($d in @(@('ntdll.dll', 'NtQueryInformationProcess', [int], @([IntPtr], [int], [byte[]], [int], [IntPtr])),
            @('kernel32.dll', 'OpenProcess', [IntPtr], @([int], [bool], [int])),
            @('kernel32.dll', 'ReadProcessMemory', [bool], @([IntPtr], [IntPtr], [byte[]], [IntPtr], [IntPtr])),
            @('kernel32.dll', 'CloseHandle', [bool], @([IntPtr])))) {
        $m = $tb.DefinePInvokeMethod($d[1], $d[0], 'Public, Static, PinvokeImpl', 'Standard', $d[2], [Type[]]$d[3], 'Winapi', 'Unicode')
        $m.SetImplementationFlags('PreserveSig')
    }
    $script:NtApi = $tb.CreateType(); $script:NtApi
}
function Win-Mem($api, [IntPtr]$h, [long]$addr, [long]$n) { # $n bytes at $addr in process $h, or $null
    $b = New-Object byte[] $n
    if ($api::ReadProcessMemory($h, [IntPtr]$addr, $b, [IntPtr]$n, [IntPtr]::Zero)) { , $b } else { $null }
}
function Win-Peb([int]$p, [bool]$wantEnv) { # the parent pid of process $p, or ($wantEnv) its environment lines; $null if unreadable
    if ([IntPtr]::Size -ne 8) { return $null }                       # the offsets below are the 64-bit ones
    $api = Nt-Api
    $h = $api::OpenProcess(0x1010, $false, $p)                       # PROCESS_QUERY_LIMITED_INFORMATION | PROCESS_VM_READ
    if ($h -eq [IntPtr]::Zero) { return $null }
    try {
        $b = New-Object byte[] 48                                    # PROCESS_BASIC_INFORMATION
        if ($api::NtQueryInformationProcess($h, 0, $b, 48, [IntPtr]::Zero) -ne 0) { return $null }
        if (-not $wantEnv) { return [int][BitConverter]::ToInt64($b, 40) }      # InheritedFromUniqueProcessId
        $q = Win-Mem $api $h ([BitConverter]::ToInt64($b, 8) + 0x20) 8          # PEB.ProcessParameters
        if ($null -eq $q) { return $null }; $pp = [BitConverter]::ToInt64($q, 0)
        $q = Win-Mem $api $h ($pp + 0x80) 8                                      # .Environment
        if ($null -eq $q) { return $null }; $ea = [BitConverter]::ToInt64($q, 0)
        $q = Win-Mem $api $h ($pp + 0x3F0) 8                                     # .EnvironmentSize (bytes)
        if ($null -eq $q) { return $null }; $n = [BitConverter]::ToInt64($q, 0)
        if ($n -le 0 -or $n -gt 4MB) { return $null }
        $q = Win-Mem $api $h $ea $n; if ($null -eq $q) { return $null }
        $lines = New-Object Collections.Generic.List[string]
        foreach ($l in [Text.Encoding]::Unicode.GetString($q).Split([char]0)) { if (-not $l) { break }; $lines.Add($l) }
        $lines.ToArray()
    } finally { [void]$api::CloseHandle($h) }
}
function Proc-Parent([int]$p) { # 0 when there is none (or it is gone: a newer process with its pid is not its parent)
    if (-not $OnWindows) { $v = "$(& ps -o ppid= -p $p 2>$null)".Trim(); if ($v -match '^\d+$') { return [int]$v }; return 0 }
    $q = Win-Peb $p $false; if (-not $q) { return 0 }
    try { if ((Get-Process -Id $q -ErrorAction Stop).StartTime -gt (Get-Process -Id $p -ErrorAction Stop).StartTime) { return 0 } } catch { return 0 }
    $q
}
function Proc-Name([int]$p) {
    if ($OnWindows) { try { (Get-Process -Id $p -ErrorAction Stop).ProcessName } catch { '' } }
    else { $v = "$(& ps -o comm= -p $p 2>$null)".Trim(); $v.Substring($v.LastIndexOf('/') + 1) }
}
function Proc-Env([int]$p) { # the start environment of process $p, one VAR=value per line
    if ($OnWindows) { return Win-Peb $p $true }
    if (Test-Path -LiteralPath "/proc/$p/environ") { return ([IO.File]::ReadAllText("/proc/$p/environ")).Split([char]0) }
    $a = "$(& ps -ww -p $p -o command= 2>$null)"; $e = "$(& ps -E -ww -p $p -o command= 2>$null)"   # macOS: command line, then environment
    if ($a -and $e.StartsWith($a)) { $e = $e.Substring($a.Length) }
    $e.Split(' ')
}
function Transcript-Check { # print Claude's SessionStart JSON (a warning) when the claude above us saves no transcript
    if ($env:KIT_TRANSCRIPT_CHECK -eq '0') { return }
    try {
        $sf = Join-Path $ClaudeDir 'settings.json'
        if ((Test-Path -LiteralPath $sf) -and (Read-Text $sf).Contains('transcript-check')) { return }   # your own hook does it
        $p = $PID; $c = ''
        for ($i = 0; $i -lt 6; $i++) {
            $p = Proc-Parent $p; if ($p -le 1) { return }
            $c = Proc-Name $p; if ($c -eq 'claude') { break }
        }
        if ($c -ne 'claude') { return }
        $e = @(Proc-Env $p)
        if ($e -notcontains 'CLAUDE_CODE_CHILD_SESSION=1' -or $e -contains 'CLAUDE_CODE_FORCE_SESSION_PERSISTENCE=1') { return }
        $restart = if ($OnWindows) { "`$env:CLAUDE_CODE_FORCE_SESSION_PERSISTENCE='1'; claude" } else { 'env -u CLAUDE_CODE_CHILD_SESSION CLAUDE_CODE_FORCE_SESSION_PERSISTENCE=1 claude' }
        $msg = "⚠ 這個 session 沒有在存對話紀錄：關掉之後 /resume 找不回來。請先叫它寫交接檔，再用會存檔的方式重開（$restart）。"
        $ctx = 'WARNING: transcript saving is OFF for this session (the claude process was started with CLAUDE_CODE_CHILD_SESSION=1 and without CLAUDE_CODE_FORCE_SESSION_PERSISTENCE=1). If the user closes it, the conversation is lost and cannot be resumed. Tell the user this in your first reply (in Traditional Chinese), commit work often, and before the user closes it write a HANDOFF.md. Any Claude you launch yourself (in a new terminal or pane) must be started with: ' + $restart + ' ...'
        [Console]::Out.WriteLine('{"systemMessage":' + (Json-Str $msg) + ',"hookSpecificOutput":{"hookEventName":"SessionStart","additionalContext":' + (Json-Str $ctx) + '}}')
    } catch { }
}
function Tab-Session { # Claude's SessionStart JSON (stdin) -> its session_id in the tab.tsv of the tab whose agent this claude is
    # (the tab's pid: this claude, or kit waiting for it), for kit tab resume; a claude run inside it is not. Quiet (as unix/kit's tab_session)
    try {
        $id = if ($env:KIT_TAB) { [string]$env:KIT_TAB } else { [string]$env:HC_TERMINAL_ID }
        if ($id -cnotmatch '^[A-Za-z0-9_][A-Za-z0-9._-]{0,63}\z') { return }
        $t = Tab-Dir $id; $q = Tab-Get $t 'pid'
        if (-not $q -or (Tab-Get $t 'tool') -cne 'claude') { return }
        $p = $PID; $c = ''
        for ($i = 0; $i -lt 6; $i++) { $p = Proc-Parent $p; if ($p -le 1) { return }; $c = Proc-Name $p; if ($c -eq 'claude') { break } }
        if ($c -ne 'claude' -or ("$p" -cne $q -and "$(Proc-Parent $p)" -cne $q)) { return }
        $sr = New-Object IO.StreamReader ([Console]::OpenStandardInput()), $Utf8, $true   # (Claude closes stdin; read once, only here)
        $rd = $sr.ReadToEndAsync(); if (-not $rd.Wait(2000)) { return }
        if ((Str-Of 'source' $rd.Result) -cne 'compact') { Herdr-State 'idle' }   # (a resumed big conversation sends none itself, #86; compact: mid-turn)
        $s = Str-Of 'session_id' $rd.Result
        if ($s -cmatch '^[A-Za-z0-9_-]+\z') { Tab-Set $t 'session' $s }
    } catch { }
}
function Sync-Hook { # run by Claude at start: warn when it saves no transcript; note its session in its tab; sync in the background, at most every 10 minutes
    Transcript-Check
    Tab-Session
    if (-not (Test-Path -LiteralPath $Machine)) { exit 0 }
    $stamp = Join-Path $KitConf 'last-sync'; $lock = Join-Path $KitConf 'sync.lock'
    if ((Test-Path -LiteralPath $stamp) -and (Get-Item -LiteralPath $stamp).LastWriteTime -gt (Get-Date).AddMinutes(-10)) { exit 0 }
    if ((Test-Path -LiteralPath $lock) -and (Get-Item -LiteralPath $lock).LastWriteTime -lt (Get-Date).AddMinutes(-10)) { Remove-Item -LiteralPath $lock -Force -Recurse }
    try { [void](New-Item -ItemType Directory -Path $lock -ErrorAction Stop) } catch { exit 0 }   # another sync is running
    Write-Text $stamp ''
    $exe = (Get-Process -Id $PID).Path
    $env:KIT_HOOK_DIR = Real-Dir (Get-Location).ProviderPath   # the folder the tool started in (Block-Dirs), for the background sync
    $argline = "-NoProfile -ExecutionPolicy Bypass -File `"$PSCommandPath`" sync --bg"
    if ($OnWindows) { Start-Process -FilePath $exe -ArgumentList $argline -WindowStyle Hidden }
    else { Start-Process -FilePath $exe -ArgumentList $argline }
    exit 0
}
function Sync-Bg { # the background half of Sync-Hook
    $lock = Join-Path $KitConf 'sync.lock'; $log = Join-Path $KitConf 'sync.log'
    try { if ((Test-Path -LiteralPath $log) -and (Get-Item -LiteralPath $log).Length -gt 100000) { Move-Over $log "$log.old" } } catch { }
    $script:LogPath = $log
    $script:Locked = $true; $script:LockMine = $true
    try {
        Say "== $(Get-Date -Format 'yyyy-MM-dd HH:mm:ss')"
        $env:GIT_HTTP_LOW_SPEED_LIMIT = '1000'; $env:GIT_HTTP_LOW_SPEED_TIME = '20'
        $script:TellBefore = Tell-Ver
        Cmd-Sync
        Tell-After 'sync'
    } catch { Warn $_.Exception.Message }
    finally { Remove-Item -LiteralPath $lock -Force -Recurse -ErrorAction SilentlyContinue }
}

function Json-S([string]$s) { # a JSON string: \ " TAB LF CR escaped, other control characters dropped (the same as unix/kit)
    $s = [regex]::Replace($s, '[\x00-\x08\x0B\x0C\x0E-\x1F]', '')
    Json-Str $s
}
# Chinese descriptions for the panel (kit describe), the same as unix/kit: descriptions-zh.txt in each source, one line
# per item: "<kind>:<name> TAB <hash of the description it translates> TAB <中文>". Only the panel reads them; agents
# keep reading the item's own description. A changed description makes its line stale (not shown) until translated again.
$script:DescZh = 'descriptions-zh.txt'
function Desc-Hash([string]$t) { # git hash-object of the text (as unix/kit's desc_hash), its first 12
    $b = $Utf8.GetBytes($t); $h = [Text.Encoding]::ASCII.GetBytes("blob $($b.Length)`0")
    $sha = [Security.Cryptography.SHA1]::Create()
    try { $x = $sha.ComputeHash([byte[]]($h + $b)) } finally { $sha.Dispose() }
    (-join ($x | ForEach-Object { $_.ToString('x2') })).Substring(0, 12)
}
function Has-Cjk([string]$t) { $t -match '[　-鿿]' }   # already Chinese (or Japanese): nothing to translate
function Desc-Zh([string]$dir, [string]$key, [string]$desc) { # its Chinese description, when written for this very description
    $f = Join-Path $dir $script:DescZh
    if (-not $desc -or -not (Test-Path -LiteralPath $f -PathType Leaf)) { return '' }
    foreach ($l in ((Read-Text $f) -split "`n")) {
        $c = $l.TrimEnd("`r").Split("`t", 3)
        if ($c[0] -ceq $key) { if ($c.Count -eq 3 -and $c[1] -ceq (Desc-Hash $desc)) { return $c[2] }; return '' }
    }
    ''
}
function Cmd-Describe($rest) { # kit describe --todo | kit describe KIND NAME "<中文說明>"
    $rest = @($rest | Where-Object { $null -ne $_ })
    if ($rest.Count -eq 1 -and $rest[0] -eq '--todo') {
        foreach ($i in Available) {
            $c = $i.IndexOf(':'); $k = $i.Substring(0, $c); $n = $i.Substring($c + 1)
            $d = Item-Src $k $n; if (-not $d) { continue }
            $t = Item-Desc $k (Item-Path $d $k $n); if (-not $t -or (Has-Cjk $t)) { continue }
            if (-not (Desc-Zh $d $i $t)) { Out-Json "$i`t$($t.Replace("`t", ' '))" }
        }
        return
    }
    if ($rest.Count -ne 3) { Die-C 'usage' '用法：kit describe --todo（還沒有中文說明的，一行一個：種類:名字 TAB 原本的說明）；kit describe <種類> <名字> "<中文說明>"' }
    $k = "$($rest[0])"; $n = "$($rest[1])"
    if (@('rule', 'skill', 'mcp', 'agent', 'plugin') -notcontains $k) { Die-C 'usage' '種類要是 rule、skill、mcp、agent、plugin' }
    $d = Item-Src $k $n; if (-not $d) { Die "找不到 ${k}:${n}（kit 的來源裡沒有）" }
    $orig = Item-Desc $k (Item-Path $d $k $n); if (-not $orig) { Die "${k}:${n} 沒有說明可以翻" }
    $t = ("$($rest[2])" -replace "[`t`r`n]", ' ').Trim(' '); if (-not $t) { Die '中文說明是空的' }
    $f = Join-Path $d $script:DescZh
    $lines = New-Object 'System.Collections.Generic.List[string]'
    if (Test-Path -LiteralPath $f -PathType Leaf) { foreach ($l in ((Read-Text $f) -split "`n")) { $l = $l.TrimEnd("`r"); if ($l -and $l.Split("`t")[0] -cne "${k}:${n}") { $lines.Add($l) } } }
    $lines.Add("${k}:${n}`t$(Desc-Hash $orig)`t$t")
    $a = $lines.ToArray(); [Array]::Sort($a, [StringComparer]::Ordinal)
    try { Write-Text $f (($a -join "`n") + "`n") } catch { Die "寫不進 $f" }
    Say "已寫好 ${k}:${n} 的中文說明（${f}；只給面板看，agent 還是讀原本的說明）。要給別台用：kit push --to $(Split-Path -Leaf $d)"
}
function Item-Desc([string]$kind, [string]$f) { # the description of a skill or agent (frontmatter), of an MCP yaml, or a rule's first "# " heading
    try {
        if ($kind -eq 'skill' -or $kind -eq 'agent') {
            if (((Read-Text $f) -split "`n")[0].TrimEnd("`r") -ne '---') { return '' }
            $v = @(YGet-From (Yaml-Lines $f -Frontmatter) 'description')
        } elseif ($kind -eq 'mcp') { $v = @(YGet $f 'description') }
        elseif ($kind -eq 'plugin') { return (Ctx-Unjs (Npm-Unq "$(Json-Get $f 'description')")) }
        elseif ($kind -eq 'rule') { $h = @((Read-Text $f) -split "`n" | Where-Object { $_.StartsWith('# ') } | Select-Object -First 1); return $(if ($h.Count) { ($h[0] -replace '^# *', '').TrimEnd("`r") } else { '' }) }
        else { return '' }
    } catch { return '' }
    if ($v.Count -gt 0) { [string]$v[0] } else { '' }
}
function Json-Keys([string]$file, [string[]]$path) { # the keys of the object at PATH (a list of keys), one per item
    try { $n = Json-Parse (Read-Text $file) } catch { return @() }
    foreach ($part in $path) { $i = Json-Child $n $part; if ($i -lt 0) { return @() }; $n = $n.v[$i] }
    if ($n.t -ne 'o') { return @() }
    @(foreach ($k in $n.k) { $k.Substring(1, $k.Length - 2) })
}
function Real-Dir([string]$d) { # the folder with links resolved (like pwd -P), as Claude names its projects
    $f = Full-Path $d
    if (-not $OnWindows) { $r = "$(& /bin/sh -c 'if cd "$1"; then pwd -P; fi' sh $f 2>$null)".Trim(); if ($r) { return $r } }
    $f
}
function Here-Short([string]$dir, [string]$f) { # inside DIR relative to it, else with ~ for the home folder
    $sep = [IO.Path]::DirectorySeparatorChar
    if ($f.StartsWith($dir + $sep)) { return $f.Substring($dir.Length + 1) }
    if ($f.StartsWith($UserHome + $sep)) { return '~' + $f.Substring($UserHome.Length) }
    $f
}
# (no items: $null, which is not one item)
function Sorted-Names($items) { $a = [string[]]@($items | Where-Object { $_ } | ForEach-Object { $_.Name }); [Array]::Sort($a, [StringComparer]::Ordinal); $a }
function Kit-Only([string]$f) { # FILE has nothing but kit's block (kit made it for a folder's own)
    $in = $false
    foreach ($l in (Read-Text $f) -split "`n") { $l = $l.TrimEnd("`r"); if ($l -eq $BeginMark) { $in = $true }; if (-not $in -and $l.Trim()) { return $false }; if ($l -eq $EndMark) { $in = $false } }
    $true
}
function Omp-Levels([string]$d) { # the folders omp looks in for a folder's AGENTS.md / CLAUDE.md, DIR first (as unix/kit's omp_levels)
    $list = New-List; $a = $d; $git = $false
    $under = (Ctx-SamePath $d $UserHome) -or (Ctx-Under $d $UserHome)
    while ($a) {
        if ($under -and (Ctx-SamePath $a $UserHome)) { if (-not $git) { $list.Add($a) }; break }
        $list.Add($a)
        if (Test-Path -LiteralPath (Ctx-Join $a '.git')) { $git = $true; if (-not $under) { break } }
        $up = Ctx-Parent $a
        if (-not $up -or $up -ceq $a) { break }
        $a = $up
    }
    , $list.ToArray()
}
function Omp-Nat([string]$d) { # the nearest folder (from DIR up) whose .omp has something in it ('' if none)
    foreach ($x in (Omp-Levels $d)) {
        $o = Ctx-Join $x '.omp'
        if ((Ctx-SamePath $o (Ctx-Join $UserHome '.omp')) -or -not [IO.Directory]::Exists($o)) { continue }
        if (@([IO.Directory]::EnumerateFileSystemEntries($o)).Count -gt 0) { return $x }
    }
    ''
}
function Omp-Pick([string]$a, [string]$d, [string]$nat) { # the one file omp reads at A's level ('' if none; as unix/kit's omp_pick)
    $c = @(); if ($nat -and (Ctx-SamePath $a $nat)) { $c += Ctx-Join (Ctx-Join $a '.omp') 'AGENTS.md' }
    if (Ctx-SamePath $a $d) { $c += Ctx-Join (Ctx-Join $a '.claude') 'CLAUDE.md' }
    $c += @((Ctx-Join (Ctx-Join $a '.agents') 'AGENTS.md'), (Ctx-Join $a 'AGENTS.md'), (Ctx-Join $a 'CLAUDE.md'))
    foreach ($f in $c) { if ((Ctx-Size $f) -gt 0) { return $f } }
    ''
}
function Toml-McpNames([string]$f) { # the [mcp_servers.x] names in a Codex config.toml outside kit's block
    $in = $false
    @(foreach ($l in (Read-Text $f) -split "`n") { $l = $l.TrimEnd("`r")
        if ($l -ceq $TomlBegin) { $in = $true; continue }; if ($l -ceq $TomlEnd) { $in = $false; continue }; if ($in) { continue }
        if ($l -cmatch '^[ \t]*\[mcp_servers\.([^\].]*)\][ \t]*$') { $Matches[1].Replace('"', '') } })
}
function Here-Rows([string]$dir) { # what an agent started in DIR gets that kit does not manage: @(scope, kind, name, path, tools)
    # (the folder's own that kit put there, kit add --dir, are not listed: the panel shows them as kit's; tools: as unix/kit's here_rows)
    $rows = New-Object System.Collections.Generic.List[object]
    $cd = Join-Path $ClaudeDir 'CLAUDE.md'
    $root = Dir-Root $dir; $mine = @(Dir-Items $root)
    $lev = (Omp-Levels $dir); $nat = Omp-Nat $dir
    $a = $dir
    while ($a) {
        $ow = ''; $om = ''; if ($lev -ccontains $a) { $om = ' omp'; $ow = Omp-Pick $a $dir $nat }
        foreach ($f in @((Join-Path $a 'CLAUDE.md'), (Join-Path $a 'CLAUDE.local.md'), (Join-Path (Join-Path $a '.claude') 'CLAUDE.md'))) {
            if ((Test-Path -LiteralPath $f -PathType Leaf) -and $f -ne $cd -and -not (Kit-Only $f)) { $rows.Add(@('dir', 'rule', (Here-Short $dir $f), $f, $(if ($f -ceq $ow) { 'claude omp' } else { 'claude' }))) }
        }
        $dc = Join-Path $a '.claude'
        if ($dc -ne $ClaudeDir) {
            $rd = Join-Path $dc 'rules'
            if (Test-Path -LiteralPath $rd -PathType Container) {
                foreach ($n in Sorted-Names (Get-ChildItem -LiteralPath $rd -File -Filter '*.md')) { $f = Join-Path $rd $n; $rows.Add(@('dir', 'rule', (Here-Short $dir $f), $f, 'claude')) }
            }
            $sd = Join-Path $dc 'skills'
            if (Test-Path -LiteralPath $sd -PathType Container) {
                foreach ($n in Sorted-Names (Get-ChildItem -LiteralPath $sd -Directory)) {
                    if ($a -eq $root -and $mine -contains "skill:$n") { continue }
                    $f = Join-Path (Join-Path $sd $n) 'SKILL.md'; if (Test-Path -LiteralPath $f -PathType Leaf) { $rows.Add(@('dir', 'skill', $n, $f, "claude$om")) }
                }
            }
        }
        $f = Join-Path $a 'AGENTS.md'
        if ((Test-Path -LiteralPath $f -PathType Leaf) -and -not (Kit-Only $f)) { $rows.Add(@('dir', 'rule', (Here-Short $dir $f), $f, $(if ($f -ceq $ow) { 'codex omp' } else { 'codex' }))) }
        $sd = Join-Path (Join-Path $a '.agents') 'skills'
        if ($sd -ne $AgentsSkills) {
            $f = Join-Path (Join-Path $a '.agents') 'AGENTS.md'; if ($f -ceq $ow) { $rows.Add(@('dir', 'rule', (Here-Short $dir $f), $f, 'omp')) }
            if (Test-Path -LiteralPath $sd -PathType Container) {
                foreach ($n in Sorted-Names (Get-ChildItem -LiteralPath $sd -Directory)) {
                    if ($a -eq $root -and $mine -contains "skill:$n") { continue }
                    $f = Join-Path (Join-Path $sd $n) 'SKILL.md'; if (Test-Path -LiteralPath $f -PathType Leaf) { $rows.Add(@('dir', 'skill', $n, $f, "codex$om")) }
                }
            }
        }
        if ($nat -and $a -ceq $nat) {
            $od = Join-Path $a '.omp'
            $f = Join-Path $od 'AGENTS.md'; if ($f -ceq $ow) { $rows.Add(@('dir', 'rule', (Here-Short $dir $f), $f, 'omp')) }
            $f = Join-Path $od 'RULES.md'; if ((Ctx-Size $f) -gt 0) { $rows.Add(@('dir', 'rule', (Here-Short $dir $f), $f, 'omp')) }
            $sd = Join-Path $od 'skills'
            if (Test-Path -LiteralPath $sd -PathType Container) {
                foreach ($n in Sorted-Names (Get-ChildItem -LiteralPath $sd -Directory)) { $f = Join-Path (Join-Path $sd $n) 'SKILL.md'; if (Test-Path -LiteralPath $f -PathType Leaf) { $rows.Add(@('dir', 'skill', $n, $f, 'omp')) } }
            }
        }
        $up = Split-Path -Parent $a
        if (-not $up -or $up -eq $a) { break }
        $a = $up
    }
    $mj = Join-Path $dir '.mcp.json'
    foreach ($f in @($mj, (Join-Path $dir 'mcp.json'), (Join-Path (Join-Path $dir '.omp') 'mcp.json'), (Join-Path (Join-Path $dir '.claude') 'mcp.json'), (Join-Path (Join-Path $dir '.claude') '.mcp.json'))) {
        if (-not (Test-Path -LiteralPath $f -PathType Leaf) -or $f -eq (Join-Path $OmpDir 'mcp.json')) { continue }
        foreach ($n in Json-Keys $f @('mcpServers')) {
            if ($f -ceq $mj -and $dir -eq $root -and $mine -contains "mcp:$n") { continue }
            $rows.Add(@('dir', 'mcp', $n, $f, $(if ($f -ceq $mj) { 'claude omp' } else { 'omp' })))
        }
    }
    $f = Join-Path (Join-Path $dir '.codex') 'config.toml'
    if ((Test-Path -LiteralPath $f -PathType Leaf) -and (Join-Path $dir '.codex') -ne $CodexDir) { foreach ($n in Toml-McpNames $f) { $rows.Add(@('dir', 'mcp', $n, $f, 'codex omp')) } }
    if (Test-Path -LiteralPath $ClaudeJson -PathType Leaf) {
        $pks = @($dir); if ($dir.Contains('\')) { $pks += $dir.Replace('\', '/') }
        $seenMcp = @{}
        foreach ($pk in $pks) {
            foreach ($n in Json-Keys $ClaudeJson @('projects', $pk, 'mcpServers')) { if (-not $seenMcp.ContainsKey($n)) { $seenMcp[$n] = 1; $rows.Add(@('dir', 'mcp', $n, $ClaudeJson, 'claude')) } }
        }
    }
    $sd = Join-Path $ClaudeDir 'skills'
    if (Test-Path -LiteralPath $sd -PathType Container) {
        foreach ($n in Sorted-Names (Get-ChildItem -LiteralPath $sd -Directory)) {
            $f = Join-Path (Join-Path $sd $n) 'SKILL.md'
            if ((Test-Path -LiteralPath $f -PathType Leaf) -and $null -eq (State-Get 'skill' $n)) { $rows.Add(@('user', 'skill', $n, $f, 'claude')) }
        }
    }
    if (Test-Path -LiteralPath $ClaudeJson -PathType Leaf) {
        foreach ($n in Json-Keys $ClaudeJson @('mcpServers')) { if ($null -eq (State-Get 'mcp' $n)) { $rows.Add(@('user', 'mcp', $n, $ClaudeJson, 'claude')) } }
    }
    if (Test-Path -LiteralPath $AgentsSkills -PathType Container) {
        foreach ($n in Sorted-Names (Get-ChildItem -LiteralPath $AgentsSkills -Directory)) {
            $f = Join-Path (Join-Path $AgentsSkills $n) 'SKILL.md'
            if ((Test-Path -LiteralPath $f -PathType Leaf) -and $null -eq (State-Get 'skill' $n)) { $rows.Add(@('user', 'skill', $n, $f, 'codex omp')) }
        }
    }
    $sd = Join-Path $OmpDir 'skills'
    if (Test-Path -LiteralPath $sd -PathType Container) {
        foreach ($n in Sorted-Names (Get-ChildItem -LiteralPath $sd -Directory)) { $f = Join-Path (Join-Path $sd $n) 'SKILL.md'; if (Test-Path -LiteralPath $f -PathType Leaf) { $rows.Add(@('user', 'skill', $n, $f, 'omp')) } }
    }
    $f = Join-Path $OmpDir 'RULES.md'; if ((Ctx-Size $f) -gt 0) { $rows.Add(@('user', 'rule', (Here-Short $dir $f), $f, 'omp')) }
    $f = Join-Path $OmpDir 'mcp.json'
    if (Test-Path -LiteralPath $f -PathType Leaf) { foreach ($n in Json-Keys $f @('mcpServers')) { if ($null -eq (State-Get 'mcp.omp' $n)) { $rows.Add(@('user', 'mcp', $n, $f, 'omp')) } } }
    $rows
}
function Other-Agent([string]$top, [string]$who) { # WHO's claude / codex / omp process under PID (the agent of a sudo -i), if any
    if ($OnWindows) { return '' }
    $u = @{}; $p = @{}; $c = @{}
    foreach ($l in @(& ps -A -o user= -o pid= -o ppid= -o comm= 2>$null)) {
        $f = @("$l".Trim() -split '\s+')
        if ($f.Count -lt 4 -or $f[1] -notmatch '^[0-9]+$') { continue }
        $u[$f[1]] = $f[0]; $p[$f[1]] = $f[2]; $c[$f[1]] = $f[3]
    }
    foreach ($x in $p.Keys) {
        if ($u[$x] -cne $who -or $c[$x] -notmatch '(^|/)(claude|codex|omp)$') { continue }
        $y = $x; $i = 0
        while ($i -lt 64 -and $y -ne $top -and $p.ContainsKey($y)) { $y = $p[$y]; $i++ }
        if ($y -eq $top) { return $x }
    }
    ''
}
function Other-User([string]$top) { # the user of a process under PID that is not me (an agent started with sudo -i), if any
    if ($OnWindows) { return '' }
    $me = "$(& id -un 2>$null)".Trim(); if (-not $me) { return '' }
    $u = @{}; $p = @{}
    foreach ($l in @(& ps -A -o user= -o pid= -o ppid= -o comm= 2>$null)) {
        $f = @("$l".Trim() -split '\s+')
        if ($f.Count -lt 4 -or $f[1] -notmatch '^[0-9]+$' -or $f[3] -match '(^|/)ps$') { continue }
        $u[$f[1]] = $f[0]; $p[$f[1]] = $f[2]
    }
    foreach ($x in $p.Keys) {
        $y = $x; $i = 0
        while ($i -lt 64 -and $y -ne $top -and $p.ContainsKey($y)) { $y = $p[$y]; $i++ }
        if ($y -eq $top -and $x -ne $top -and $u[$x] -ne $me) { return $u[$x] }
    }
    ''
}
function Pid-Tree([string]$top) { # TOP and every process under it
    $p = @{}
    if ($OnWindows) { foreach ($x in @(Get-CimInstance Win32_Process -ErrorAction SilentlyContinue)) { $p["$($x.ProcessId)"] = "$($x.ParentProcessId)" } }
    else { foreach ($l in @(& ps -A -o pid= -o ppid= 2>$null)) { $f = @("$l".Trim() -split '\s+'); if ($f.Count -ge 2 -and $f[0] -match '^[0-9]+$') { $p[$f[0]] = $f[1] } } }
    $out = New-Object System.Collections.Generic.List[string]; $out.Add($top)
    foreach ($x in $p.Keys) {
        $y = $x; $i = 0
        while ($i -lt 64 -and $y -ne $top -and $p.ContainsKey($y)) { $y = $p[$y]; $i++ }
        if ($y -eq $top -and $x -ne $top) { $out.Add($x) }
    }
    $out.ToArray()
}
function Run-Agent([string]$top) { # the agent that kit run started at or under TOP (kit run leaves a marker), if any
    $d = Join-Path $KitConf 'run'
    if (-not (Test-Path -LiteralPath $d -PathType Container)) { return '' }
    $tree = @(Pid-Tree $top)
    $names = [string[]]@(Get-ChildItem -LiteralPath $d -File | ForEach-Object { $_.Name } | Where-Object { $_ -match '^[0-9]+$' })
    [Array]::Sort($names, [StringComparer]::Ordinal)
    $found = ''
    foreach ($p in $names) {
        $f = Join-Path $d $p; $alive = $false
        try { $alive = [bool](Get-Process -Id ([int]$p) -ErrorAction SilentlyContinue) } catch { }
        if (-not $alive) { Remove-Item -LiteralPath $f -Force -ErrorAction SilentlyContinue; continue }   # that kit run has ended
        if (-not $found -and $tree -contains $p) { $found = $f }
    }
    if ($found) { return @((Read-Text $found) -split "`n")[0].TrimEnd("`r") }
    ''
}
function Agent-Json([string]$n) { # {"name", "source", "rules", "skills", "mcp", "plugins"} of a kit agent
    $f = Find-Item 'agent' $n; $src = ''; $fm = @()
    if ($f) { $src = Split-Path -Leaf (Split-Path -Parent (Split-Path -Parent $f)); try { $fm = Yaml-Lines $f -Frontmatter } catch { $fm = @() } }
    "{`"name`": $(Json-S $n), `"source`": $(Json-S $src), `"rules`": $(Json-Arr (YGet-From $fm 'rules')), `"skills`": $(Json-Arr (YGet-From $fm 'skills')), `"mcp`": $(Json-Arr (YGet-From $fm 'mcp')), `"plugins`": $(Json-Arr (YGet-From $fm 'plugins'))}"
}
function Here-Json([string]$dir, [string]$hpid) { # the "here" part of kit list --json --dir
    $user = ''; $agent = ''
    if ($hpid) { $user = Other-User $hpid; $agent = Run-Agent $hpid }
    $out = ",`n  `"here`": {`"dir`": $(Json-S $dir), `"user`": $(if ($user) { Json-S $user } else { 'null' }), `"agent`": $(if ($agent) { Agent-Json $agent } else { 'null' })"
    if ($user) { return $out + ', "items": []}' }
    if (-not (Test-Path -LiteralPath $dir -PathType Container)) { return $out + ", `"error`": $(Json-S '找不到這個資料夾'), `"items`": []}" }
    $froot = Dir-Root $dir
    $fp = @(foreach ($pn in @(Of-Kind @(Dir-Items $froot) 'plugin')) {   # which tools have each folder plugin
        "{`"name`": $(Json-S $pn), `"tools`": $(Json-Arr @(foreach ($t in 'claude', 'omp') { if ($null -ne (State-Get (Dir-Kind $froot "plugin.$t") $pn)) { $t } })), `"note`": $(Json-S 'Codex 只能整個帳號裝')}" })
    $out += ", `"folder`": {`"dir`": $(Json-S $froot), `"why`": $(Json-S (Dir-WhyNot $froot)), `"items`": $(Json-Arr @(Dir-Items $froot)), `"agent`": null, `"plugins`": [$($fp -join ', ')]}"
    $out += ', "items": ['
    $first = $true
    foreach ($r in Here-Rows $dir) {
        $d = ''
        if ($r[1] -eq 'skill' -or $r[1] -eq 'rule') { $d = Item-Desc $r[1] $r[3] }
        if (-not $first) { $out += ',' }; $first = $false
        $out += "`n    {`"scope`": $(Json-S $r[0]), `"kind`": $(Json-S $r[1]), `"name`": $(Json-S $r[2]), `"path`": $(Json-S $r[3]), `"tools`": $(Json-S $r[4]), `"description`": $(Json-S $d)}"
    }
    $out + "`n  ]}"
}
function Push-Mode([string]$dir) { $m = @(YGet (Join-Path $dir 'kit.yaml') 'push'); if ($m.Count -gt 0 -and $m[0]) { [string]$m[0] } else { 'pr' } }   # pr (the default) or direct
# ---------- versions (kit list --json: version, upstream, installed, loaded) ----------
# An item's version id: the first 8 hex digits of a git blob hash, so the same content has the same id on every machine
# and in every source. A rule, MCP or agent: the file's own blob. A skill or plugin: the blob of its listing, one line
# "<the file's blob> <its path in the item's folder>" per file, sorted bytewise by path, without .DS_Store and Python's
# caches. unix/kit does the same (one git pass per source, no git call per item).
$script:VerDirs = @('rules', 'skills', 'mcp', 'agents', 'plugins')
# a path in a source that is part of an item (as unix/kit's VER_KEY): a rule, agent or MCP file, or a file in a skill's or plugin's folder
$script:VerRx = New-Object regex '^(?:(rules|agents)/([^/]*)\.md|mcp/([^/]*)\.yaml|(skills|plugins)/([^/]*)/(.+))\z'
$script:VerSkipRx = New-Object regex '(^|/)\.DS_Store\z|(^|/)__pycache__/|\.py[co]\z'   # not part of a skill or plugin
function Ver-Key([string]$p) { # @(kind:name, path in its folder: '' for a one-file item) of a path in a source, $null: not part of an item
    $m = $VerRx.Match($p); if (-not $m.Success) { return $null }
    $g = $m.Groups
    if ($g[1].Success) { return , @(($(if ($g[1].Value -ceq 'rules') { 'rule:' } else { 'agent:' }) + $g[2].Value), '') }
    if ($g[3].Success) { return , @(('mcp:' + $g[3].Value), '') }
    if ($VerSkipRx.IsMatch($g[6].Value)) { return $null }
    , @(($(if ($g[4].Value -ceq 'skills') { 'skill:' } else { 'plugin:' }) + $g[5].Value), $g[6].Value)
}
function Ver-Rows($map, $lines, [int]$col) { # each "META TAB path" line (META's word COL: the file's blob) into MAP: a one-file item's id, else a line of its listing
    foreach ($l in $lines) {   # (no function call per file: a source can have thousands)
        $t = $l.IndexOf("`t"); if ($t -le 0) { continue }
        $m = $VerRx.Match($l.Substring($t + 1)); if (-not $m.Success) { continue }
        $blob = $l.Substring(0, $t).Split(' ')[$col]; if ($blob.Length -lt 8) { continue }
        $g = $m.Groups
        if ($g[1].Success) { $map[$(if ($g[1].Value -ceq 'rules') { 'rule:' } else { 'agent:' }) + $g[2].Value] = $blob.Substring(0, 8); continue }
        if ($g[3].Success) { $map['mcp:' + $g[3].Value] = $blob.Substring(0, 8); continue }
        $rel = $g[6].Value; if ($VerSkipRx.IsMatch($rel)) { continue }
        $k = $(if ($g[4].Value -ceq 'skills') { 'skill:' } else { 'plugin:' }) + $g[5].Value
        $x = $null; if (-not $map.TryGetValue($k, [ref]$x)) { $x = New-Object 'System.Collections.Generic.List[string[]]'; $map[$k] = $x }
        $x.Add(@($rel, $blob))
    }
}
function Ver-Id($map, [string]$k) { # the id of item K in MAP ('' when MAP does not have it): a skill's or plugin's is the git blob of its listing
    $v = $null; if (-not $map.TryGetValue($k, [ref]$v)) { return '' }
    if ($v -is [string]) { return $v }
    $a = $v.ToArray(); $ks = New-Object 'string[]' $a.Length; for ($i = 0; $i -lt $a.Length; $i++) { $ks[$i] = $a[$i][0] }
    [Array]::Sort($ks, $a, [StringComparer]::Ordinal)
    $sb = New-Object System.Text.StringBuilder
    foreach ($e in $a) { [void]$sb.Append($e[1]).Append(' ').Append($e[0]).Append("`n") }
    $b = $Utf8.GetBytes($sb.ToString()); $h = [Text.Encoding]::ASCII.GetBytes("blob $($b.Length)`0")   # (git hash-object --no-filters)
    $sha = [Security.Cryptography.SHA1]::Create()
    try { [void]$sha.TransformBlock($h, 0, $h.Length, $null, 0); [void]$sha.TransformFinalBlock($b, 0, $b.Length); $x = $sha.Hash } finally { $sha.Dispose() }
    [BitConverter]::ToString($x, 0, 4).Replace('-', '').ToLowerInvariant()
}
function Git-Lines { # Git-Q without a pipeline step per line (git's output can be thousands of lines)
    $old = $ErrorActionPreference; $ErrorActionPreference = 'Continue'
    try { [string[]]@(& git @args 2>$null) } finally { $ErrorActionPreference = $old }
}
function Git-In([string]$dir, $a, [string]$in) { # git -C DIR ARGS with IN on its stdin (UTF-8): its output lines, nothing when it fails
    $c = @(Get-Command git -CommandType Application -ErrorAction SilentlyContinue); if ($c.Count -eq 0) { return @() }
    $psi = New-Object Diagnostics.ProcessStartInfo
    $psi.FileName = [string]$c[0].Path; $psi.Arguments = (@(foreach ($x in @('-C', $dir) + @($a)) { Ctx-Arg "$x" }) -join ' ')
    $psi.UseShellExecute = $false; $psi.CreateNoWindow = $true
    $psi.RedirectStandardInput = $true; $psi.RedirectStandardOutput = $true; $psi.RedirectStandardError = $true
    $psi.StandardOutputEncoding = $Utf8
    $p = $null
    try {
        $p = [Diagnostics.Process]::Start($psi)
        $out = $p.StandardOutput.ReadToEndAsync(); [void]$p.StandardError.ReadToEndAsync()
        $b = $Utf8.GetBytes($in); $p.StandardInput.BaseStream.Write($b, 0, $b.Length); $p.StandardInput.BaseStream.Close()
        $p.WaitForExit()
        if ($p.ExitCode -ne 0) { return @() }
        @($out.Result -split "`n" | Where-Object { $_ })
    } catch { @() }
    finally { if ($p) { try { $p.Dispose() } catch { } } }
}
function Ver-Scan([string]$d) { # each item of the source D: kind:name -> @(id, wtid, date, n, commit, dirty, message), as unix/kit's ver_scan
    # id: the latest version: the remote branch as kit sync last fetched it (HEAD when the clone is ahead of it or has
    # none), or, when the item has changes not committed (dirty), the working tree's. wtid: the working tree's (what kit
    # sync copies, and what Claude's @import reads). date, n, commit, message: the last commit that changed the item
    # (n: how many changed it that day). Not a git repo: both ids from the files, no commit. One git pass per source.
    $rmap = New-Object 'System.Collections.Generic.Dictionary[string,object]'; $imap = New-Object 'System.Collections.Generic.Dictionary[string,object]'
    $wmap = New-Object 'System.Collections.Generic.Dictionary[string,object]'; $dt = New-Dict 'int'
    $lc = New-Dict 'string'; $ld = New-Dict 'string'; $lm = New-Dict 'string'; $ln = New-Dict 'int'
    $wt = New-List
    $g = [bool]"$(Git-Q -C $d rev-parse -q --verify HEAD)".Trim()
    if ($g) {
        $ref = "$(Git-Q -C $d rev-parse -q --verify '@{upstream}')".Trim()
        if ($ref) { [void](Git-Q -C $d merge-base --is-ancestor HEAD $ref); if ($LASTEXITCODE -ne 0) { $ref = '' } }
        if (-not $ref) { $ref = 'HEAD' }
        Ver-Rows $rmap @(Git-Lines -C $d -c core.quotePath=false ls-tree -r $ref '--' @VerDirs) 2
        Ver-Rows $imap @(Git-Lines -C $d -c core.quotePath=false ls-files -s '--' @VerDirs) 1
        foreach ($l in @(Git-Q -C $d -c core.quotePath=false diff --name-only --relative HEAD '--' @VerDirs) + @(Git-Q -C $d -c core.quotePath=false ls-files -o --exclude-standard '--' @VerDirs)) {
            $kr = Ver-Key $l; if ($null -ne $kr) { $dt[$kr[0]] = 1 }
        }
        # the working tree of the changed items: their folders (a rule: its file) as git sees them
        $dp = @(foreach ($k in $dt.Keys) { $c = $k.IndexOf(':'); $kk = $k.Substring(0, $c); $n = $k.Substring($c + 1)
            if ($kk -ceq 'rule') { "rules/$n.md" } elseif ($kk -ceq 'agent') { "agents/$n.md" } elseif ($kk -ceq 'mcp') { "mcp/$n.yaml" } else { "${kk}s/$n" } })
        if ($dp.Count -gt 0) { foreach ($l in @(Uniq @(Git-Q -C $d -c core.quotePath=false ls-files -co --exclude-standard '--' @dp))) { $wt.Add($l) } }
        $cm = ''; $cd = ''; $ms = ''; $seen = New-Dict 'string'
        foreach ($x in @(Git-Lines -C $d log '--format=%x01%H%x09%cd%x09%s' --date=short --name-only --relative $ref '--' @VerDirs)) {
            if ($x.StartsWith([string][char]1, $Ord)) { $c = $x.Substring(1).Split("`t", 3); $cm = $c[0]; $cd = $(if ($c.Count -gt 1) { $c[1] } else { '' }); $ms = $(if ($c.Count -gt 2) { $c[2] } else { '' }); continue }
            if (-not $x) { continue }
            $m = $VerRx.Match($x); if (-not $m.Success) { continue }; $gr = $m.Groups   # (Ver-Key's, without a call per file)
            if ($gr[1].Success) { $key = $(if ($gr[1].Value -ceq 'rules') { 'rule:' } else { 'agent:' }) + $gr[2].Value } elseif ($gr[3].Success) { $key = 'mcp:' + $gr[3].Value }
            elseif ($VerSkipRx.IsMatch($gr[6].Value)) { continue } else { $key = $(if ($gr[4].Value -ceq 'skills') { 'skill:' } else { 'plugin:' }) + $gr[5].Value }
            $y = $null; if ($seen.TryGetValue($key, [ref]$y) -and $y -ceq $cm) { continue }; $seen[$key] = $cm
            if (-not $lc.ContainsKey($key)) { $lc[$key] = $cm; $ld[$key] = $cd; $lm[$key] = $ms; $ln[$key] = 1 } elseif ($cd -ceq $ld[$key]) { $ln[$key]++ }
        }
    } else {
        $all = New-List
        foreach ($v in $VerDirs) {
            $b = Join-Path $d $v; if (-not (Test-Path -LiteralPath $b -PathType Container)) { continue }
            foreach ($e in @(Walk-Tree $b)) { if (-not $e.PSIsContainer -and -not (Is-Link $e)) { $all.Add($v + '/' + (Rel-Path $b $e.FullName)) } }
        }
        $wa = $all.ToArray(); [Array]::Sort($wa, [StringComparer]::Ordinal); foreach ($l in $wa) { $wt.Add($l) }
    }
    $wf = @($wt | Where-Object { Test-Path -LiteralPath (Join-Path $d $_) -PathType Leaf })
    if ($wf.Count -gt 0) {
        $hs = @(Git-In $d @('hash-object', '--stdin-paths') (($wf | ForEach-Object { "$_`n" }) -join ''))
        if ($hs.Count -eq $wf.Count) { Ver-Rows $wmap @(for ($j = 0; $j -lt $wf.Count; $j++) { $hs[$j].Trim() + "`t" + $wf[$j] }) 0 }
    }
    $out = New-Object 'System.Collections.Generic.Dictionary[string,object]'
    foreach ($k in @(Uniq (@($rmap.Keys) + @($imap.Keys) + @($wmap.Keys)))) {
        if (-not $g) { $v = Ver-Id $wmap $k; $w = $v; $dd = $false }
        else { $dd = $dt.ContainsKey($k); if ($dd) { $v = Ver-Id $wmap $k; $w = $v } else { $v = Ver-Id $rmap $k; $w = Ver-Id $imap $k } }
        $out[$k] = @($v, $w, (Dict-Get $ld $k ''), [string](Dict-Get $ln $k 0), $(if ($dd) { '' } else { Dict-Get $lc $k '' }), $(if ($dd) { 'true' } else { 'false' }), (Dict-Get $lm $k ''))
    }
    , $out
}
function Ver-All { # @(the item rows of each source, "DIR TAB kind:name" -> Ver-Scan's row; kind:name -> its row): only the source kit
    # takes each from (the first that has it), as unix/kit's ver_all
    $by = New-Object 'System.Collections.Generic.Dictionary[string,object]'; $first = New-Object 'System.Collections.Generic.Dictionary[string,object]'
    foreach ($d in @(Src-Dirs)) {
        if (-not $d) { continue }
        $s = Ver-Scan $d
        foreach ($k in $s.Keys) { if (-not $first.ContainsKey($k)) { $first[$k] = $s[$k]; $by["$d`t$k"] = $s[$k] } }
    }
    , @($by, $first)
}
function Ver-Mtime([string]$p) { # when P last changed (seconds since 1970), '' when it is not there
    try { [string]([DateTimeOffset](Get-Item -LiteralPath $p -Force -ErrorAction Stop).LastWriteTimeUtc).ToUnixTimeSeconds() } catch { '' }
}
function Proc-Epoch([string]$p) { # when the process started (seconds since 1970), or ''
    try { return [string]([DateTimeOffset](Get-Process -Id ([int]$p) -ErrorAction Stop).StartTime).ToUnixTimeSeconds() } catch { }
    if ($OnWindows) {   # (another user's or an elevated process: Get-Process may not tell its start)
        try { $c = Get-CimInstance Win32_Process -Filter "ProcessId=$([int]$p)" -ErrorAction Stop; if ($c) { return [string]([DateTimeOffset]$c.CreationDate).ToUnixTimeSeconds() } } catch { }
    }
    ''
}
# state.tsv "ver" lines (a folder's own: "dir:<folder>:ver"): for each item a tool has from kit, "<tool>:<kind>:<name>"
# and "<id> <at> <mark>": its version id and since when (seconds since 1970) this machine has it. mark: kit's own hash of
# what it put there for skills and plugins (a copy kit skipped keeps its version), "=" for rules (Codex, omp) and MCP,
# which every sync writes again from the source. Claude's rules are not kept: Claude reads the source's file itself
# (installed: that file's version and time). The first sync that keeps them (kit 0.9.0) takes the time from the file
# kit wrote it to, as the time it last changed. (unix/kit's are the same.)
function Ver-Targets { # what each tool has from kit: @(verkind, tool:kind:name, mark, file) (verkind: ver or dir:<folder>:ver)
    $cx = Has-Codex; $om = Has-Omp; $pr = Plugin-Root
    $o = New-Object 'System.Collections.Generic.List[object]'
    foreach ($r in @(State-Rows)) {
        $f = $r.Split("`t"); $k = $f[0]; $s = ''
        if ($k.StartsWith('dir:', $Ord)) { $s = $k.Substring(4); $c = $s.LastIndexOf(':'); $k = $s.Substring($c + 1); $s = $s.Substring(0, $c) }
        $v = if ($s) { "dir:${s}:ver" } else { 'ver' }
        $n = if ($f.Count -gt 1) { $f[1] } else { '' }; $m = if ($f.Count -gt 2) { $f[2] } else { '' }
        if ($k -ceq 'skill') { $o.Add(@($v, "claude:skill:$n", $m, (Join-Path $(if ($s) { Join-Path $s '.claude/skills' } else { Join-Path $ClaudeDir 'skills' }) $n))) }
        elseif ($k -ceq 'skill.agents') { $p = Join-Path $(if ($s) { Join-Path $s '.agents/skills' } else { $AgentsSkills }) $n; if ($cx) { $o.Add(@($v, "codex:skill:$n", $m, $p)) }; if ($om) { $o.Add(@($v, "omp:skill:$n", $m, $p)) } }
        elseif ($k -ceq 'mcp') { $o.Add(@($v, "claude:mcp:$n", '=', $(if ($s) { Join-Path $s '.mcp.json' } else { $ClaudeJson }))); if ($s -and $om) { $o.Add(@($v, "omp:mcp:$n", '=', (Join-Path $s '.mcp.json'))) } }
        elseif ($k -ceq 'mcp.omp' -and -not $s) { $o.Add(@($v, "omp:mcp:$n", '=', (Join-Path $OmpDir 'mcp.json'))) }
        elseif ($k -cmatch '^plugin\.(claude|codex|omp)$') { $o.Add(@($v, "$($k.Substring(7)):plugin:$n", $m, (Join-Path $pr $n))) }
    }
    $w = Wanted
    foreach ($n in @(Of-Kind $w 'rule')) {
        $o.Add(@('ver', "claude:rule:$n", '=', (Join-Path $ClaudeDir 'CLAUDE.md')))
        if ($cx) { $o.Add(@('ver', "codex:rule:$n", '=', (Join-Path $CodexDir 'AGENTS.md'))) }
        if ($om) { $o.Add(@('ver', "omp:rule:$n", '=', (Join-Path $OmpDir 'AGENTS.md'))) }
    }
    if ($cx) { foreach ($n in @(Of-Kind $w 'mcp')) { $o.Add(@('ver', "codex:mcp:$n", '=', (Join-Path $CodexDir 'config.toml'))) } }
    foreach ($d in @(Dirs-Registered)) {                   # a folder's rules (Codex, omp) and Codex MCP: in kit's blocks
        if (-not (Test-Path -LiteralPath $d -PathType Container)) { continue }
        $am = Join-Path $d 'AGENTS.md'; $ct = Join-Path $d '.codex/config.toml'
        $ra = (Test-Path -LiteralPath $am -PathType Leaf) -and (Read-Text $am).Contains($BeginMark)
        $cm = Join-Path $d 'CLAUDE.md'; $rc = (Test-Path -LiteralPath $cm -PathType Leaf) -and (Read-Text $cm).Contains($BeginMark)
        $ca = (Test-Path -LiteralPath $ct -PathType Leaf) -and (Read-Text $ct).Contains($TomlBegin)
        foreach ($i in @(Dir-Items $d)) {
            $n = $i.Substring($i.IndexOf(':') + 1)
            if ($i.StartsWith('rule:', $Ord) -and $rc) { $o.Add(@("dir:${d}:ver", "claude:rule:$n", '=', $cm)) }
            if ($i.StartsWith('rule:', $Ord) -and $ra) { if ($cx) { $o.Add(@("dir:${d}:ver", "codex:rule:$n", '=', $am)) }; if ($om) { $o.Add(@("dir:${d}:ver", "omp:rule:$n", '=', $am)) } }
            elseif ($i.StartsWith('mcp:', $Ord) -and $ca) { $o.Add(@("dir:${d}:ver", "codex:mcp:$n", '=', $ct)) }
        }
    }
    , $o
}
function Ver-Record { # after kit wrote the tools' files: the "ver" lines of state.tsv for what each tool has now
    if (-not (Test-Path -LiteralPath $State)) { return }
    $keep = New-List; $old = New-Dict 'string'
    foreach ($r in @(State-Rows)) {
        $f = $r.Split("`t")
        if ($f[0] -ceq 'ver' -or ($f[0].StartsWith('dir:', $Ord) -and $f[0].EndsWith(':ver', $Ord))) { if ($f.Count -gt 1) { $old[$f[0] + "`t" + $f[1]] = $(if ($f.Count -gt 2) { $f[2] } else { '' }) } }
        else { $keep.Add($r) }
    }
    $first = $old.Count -eq 0
    $w = (Ver-All)[1]; $now = [string](Unix-Now); $done = New-Dict 'int'
    foreach ($k in 'rule', 'mcp') {                           # rules, MCP: what kit's copy is, as git hashes it (core.autocrlf: without CR, like the source's id)
        $sd = Join-Path $script:StoreDir $(if ($k -ceq 'rule') { 'rules' } else { $k }); if (-not (Test-Path -LiteralPath $sd -PathType Container)) { continue }
        $fs = @(Get-ChildItem -LiteralPath $sd -File -Filter $(if ($k -ceq 'rule') { '*.md' } else { '*.yaml' })); if ($fs.Count -eq 0) { continue }
        $hs = @(Git-In $sd @('hash-object', '--stdin-paths') (($fs | ForEach-Object { "$($_.Name)`n" }) -join '')); if ($hs.Count -ne $fs.Count) { continue }
        for ($j = 0; $j -lt $fs.Count; $j++) { $w["${k}:$([IO.Path]::GetFileNameWithoutExtension($fs[$j].Name))"] = @('', $hs[$j].Trim().Substring(0, 8)) }
    }
    foreach ($t in (Ver-Targets)) {
        $key = $t[0] + "`t" + $t[1]; if ($done.ContainsKey($key)) { continue }; $done[$key] = 1
        $k = $t[1].Substring($t[1].IndexOf(':') + 1); $id = if ($w.ContainsKey($k)) { $w[$k][1] } else { '' }; if (-not $id) { continue }
        if ($old.ContainsKey($key)) {
            $o = @($old[$key] -split ' +'); $o3 = if ($o.Count -gt 2) { $o[2] } else { '' }
            if (($t[2] -ceq '=' -and $o[0] -ceq $id) -or ($t[2] -cne '=' -and $o3 -ceq $t[2])) { $keep.Add("$key`t" + $old[$key]); continue }
        }
        $at = $now; if ($first) { $mt = Ver-Mtime $t[3]; if ($mt) { $at = $mt } }
        $keep.Add("$key`t$id $at " + $t[2])
    }
    $tf = Temp-Next $State
    Write-Text $tf (($keep | ForEach-Object { "$_`n" }) -join '')
    Swap-In $tf $State $false
}
function Ver-Epoch([string]$x) { # a time's digits (YYYYMMDDHHMMSS…, UTC) as seconds since 1970, '' when none
    $x = $x -creplace '[^0-9]', ''; if ($x.Length -lt 14 -or $x -cmatch '^0+$') { return '' }
    try { [string]([DateTimeOffset](New-Object DateTime ([int]$x.Substring(0, 4)), ([int]$x.Substring(4, 2)), ([int]$x.Substring(6, 2)), ([int]$x.Substring(8, 2)), ([int]$x.Substring(10, 2)), ([int]$x.Substring(12, 2)), ([DateTimeKind]::Utc))).ToUnixTimeSeconds() } catch { '' }
}
function Used-First([string]$tool, [string]$log) { # skill -> seconds since 1970 of the first time that conversation read it
    # (Codex and omp log no time for it: the start of its turn). A log only grows, and a long Claude one (its sub-agents'
    # too) is hundreds of MB that kit list --pid reads every few seconds: for each file, what was found and how far it was
    # read are kept (KitConf/cache/used, as unix/kit), and only the whole lines written since are read (shorter: all again).
    $f = New-Dict 'long'
    if (@('claude', 'codex', 'omp') -cnotcontains $tool -or -not $log -or -not (Test-Path -LiteralPath $log -PathType Leaf)) { return , $f }
    $fs = @($log); $mf = $log
    if ($tool -ceq 'claude') {   # the oldest file first (as Files-Rows)
        $sd = Join-Path $log.Substring(0, $log.Length - 6) 'subagents'
        $mf = (Get-Item -LiteralPath $log).FullName
        $all = @(Get-Item -LiteralPath $log) + @(Get-ChildItem -LiteralPath $sd -Filter '*.jsonl' -File -ErrorAction SilentlyContinue | Where-Object { $_.Name.EndsWith('.jsonl', $Ord) })
        $fs = @($all | Sort-Object @{ Expression = { $_.LastWriteTimeUtc }; Ascending = $true }, @{ Expression = { $_.FullName }; Descending = $true } | ForEach-Object { $_.FullName })
    }
    $cd = Join-Path $KitConf 'cache/used'; Ensure-Dir $cd
    $sha = [Security.Cryptography.SHA256]::Create(); $fi = 0
    foreach ($p in $fs) {
        if (-not (Test-Path -LiteralPath $p -PathType Leaf)) { continue }; $fi++
        $cf = Join-Path $cd (([BitConverter]::ToString($sha.ComputeHash($Utf8.GetBytes($p))) -replace '-', '').Substring(0, 16))
        $off = [long]0; $ta = ''; $seen = New-Dict 'long'
        if (Test-Path -LiteralPath $cf) {
            foreach ($x in ([IO.File]::ReadAllText($cf) -split "`n")) {
                $a = $x -split "`t"
                if ($a[0] -ceq 'P' -and $a.Count -ge 4 -and $a[1] -ceq $p) { $off = [long]$a[2]; $ta = $a[3] }
                elseif ($a[0] -ceq 'S' -and $a.Count -ge 3) { $seen[$a[1]] = [long]$a[2] }
            }
        }
        $sz = (Get-Item -LiteralPath $p).Length
        if ($sz -lt $off -or ($off -eq 0 -and $seen.Count -gt 0)) { $off = 0; $ta = ''; $seen = New-Dict 'long' }
        if ($sz -gt $off) {
            $end = $sz   # a line still being written: read next time
            try {
                $h = New-Object IO.FileStream($p, [IO.FileMode]::Open, [IO.FileAccess]::Read, ([IO.FileShare]::ReadWrite -bor [IO.FileShare]::Delete))
                try { $n = [int][Math]::Min([long]65536, $sz - $off); [void]$h.Seek($sz - $n, [IO.SeekOrigin]::Begin); $b = New-Object byte[] $n; $m = 0
                      while ($m -lt $n) { $nr = $h.Read($b, $m, $n - $m); if ($nr -le 0) { break }; $m += $nr }
                      $i = [Array]::LastIndexOf($b, [byte]10); $end = if ($i -ge 0) { $sz - $n + $i + 1 } else { $off } } finally { $h.Dispose() }
            } catch { $end = $off }
            if ($end -gt $off) {
                $rk = New-List; $rv = New-Object 'System.Collections.Generic.List[object]'
                Files-Scan $tool $p $fi ($p -ceq $mf) $rk $rv $true @() $off $end
                $ka = $rk.ToArray(); $ix = New-Object 'int[]' $ka.Length; for ($i = 0; $i -lt $ix.Length; $i++) { $ix[$i] = $i }
                [Array]::Sort($ka, $ix, [StringComparer]::Ordinal)
                foreach ($i in $ix) {
                    $row = $rv[$i]
                    if ($row[0] -ceq 'turn') { $ta = Ver-Epoch ([string]$row[3]); continue }
                    if ($row[0] -cne 'skill') { continue }
                    $e = Ver-Epoch ([string]$row[3]); if (-not $e) { $e = $ta }
                    if ($e -and (-not $seen.ContainsKey($row[1]) -or [long]$e -lt $seen[$row[1]])) { $seen[$row[1]] = [long]$e }
                }
                $off = $end
            }
            $sb = New-Object Text.StringBuilder; [void]$sb.Append("P`t$p`t$off`t$ta`n")
            foreach ($sk in $seen.Keys) { [void]$sb.Append("S`t$sk`t$($seen[$sk])`n") }
            try { [IO.File]::WriteAllText($cf, $sb.ToString(), $Utf8) } catch { }
        }
        foreach ($sk in $seen.Keys) { if (-not $f.ContainsKey($sk) -or $seen[$sk] -lt $f[$sk]) { $f[$sk] = $seen[$sk] } }
    }
    , $f
}
function Ver-Prep([string]$hereDir, [string]$herePid, [string]$hereTool, $want) { # (Cmd-ListJson's) what Ver-Json reads for every item, each found once
    $c = @{ want = New-Dict 'int'; fit = New-Dict 'int'; inst = New-Dict 'string'; lk = New-Object 'System.Collections.Generic.Dictionary[string,object]'
            pid = $herePid; lt = ''; ls = ''; use = (New-Dict 'long'); nouse = $false }
    $c.ver = (Ver-All)[0]
    foreach ($i in @($want)) { if ($i) { $c.want[$i] = 1 } }
    $c.held = New-Dict 'int'; foreach ($i in @(State-List 'held')) { $c.held[$i] = 1 }
    $froot = ''
    if ($hereDir -and (Test-Path -LiteralPath $hereDir -PathType Container)) { $froot = Dir-Root $hereDir; foreach ($i in @(Dir-Items $froot)) { $c.fit[$i] = 1 } }
    foreach ($r in @(State-Rows)) {
        $f = $r.Split("`t"); if ($f.Count -lt 2) { continue }; $v = if ($f.Count -gt 2) { $f[2] } else { '' }
        if ($f[0] -ceq 'ver') { $c.inst['A' + $f[1]] = $v } elseif ($froot -and $f[0] -ceq "dir:${froot}:ver") { $c.inst['F' + $f[1]] = $v }
    }
    foreach ($d in @(Src-Dirs)) {
        $lf = Join-Path $d 'third_party.lock'; if (-not (Test-Path -LiteralPath $lf -PathType Leaf)) { continue }
        foreach ($l in @((Read-Text $lf) -split "`n")) {
            $l = $l.TrimEnd("`r"); if (-not $l -or $l.StartsWith('#')) { continue }
            $f = $l.Split("`t"); $g = { param($j) if ($f.Count -gt $j) { $f[$j] } else { '' } }
            $c.lk["$d`t" + $f[0]] = @((& $g 4), (& $g 6), (& $g 8))
        }
    }
    if ($herePid) {
        $a = Agent-Guess $herePid $hereTool $hereDir
        if (@('claude', 'codex', 'omp') -ccontains [string]$a[0]) {
            $c.lt = [string]$a[0]; $c.ls = Proc-Epoch $herePid
            # the conversation's log (can be big) only when a skill changed after the agent started
            $need = $false
            foreach ($k in $c.inst.Keys) {
                if (-not ($k.StartsWith("A$($c.lt):skill:", $Ord) -or $k.StartsWith("F$($c.lt):skill:", $Ord))) { continue }
                $at = @($c.inst[$k] -split ' +'); $at = if ($at.Count -gt 1 -and $at[1] -cmatch '^[0-9]+$') { [long]$at[1] } else { 0 }
                if (-not $c.ls -or $at -gt [long]$c.ls) { $need = $true; break }
            }
            if ($need) { $al = Agent-Log $herePid $c.lt ([string]$a[1]); $script:ListLog = [string]$al[0]; if ($al[0]) { $c.use = Used-First $c.lt $al[0] } else { $c.nouse = $true } }
        }
    }
    $c
}
function Jn([string]$s) { if ($s -ceq '' -or $s -ceq '-') { 'null' } else { Json-S $s } }   # a JSON string, or null when empty
function Ver-Json($c, [string]$i, [string]$k, [string]$n, [string]$d, [string]$p) { # , "version", "upstream", "installed", "held" and, with --pid, "loaded"
    $v = @('', '', '', '', '', 'false', ''); $x = $null; if ($c.ver.TryGetValue("$d`t$i", [ref]$x)) { $v = $x }
    $o = ', "version": {"id": ' + (Jn $v[0]) + ', "date": ' + (Jn $v[2]) + ', "n": ' + $(if ($v[2]) { $v[3] } else { 'null' }) + ', "commit": ' + (Jn $v[4]) +
        ', "message": ' + (Jn $v[6]) + ', "dirty": ' + $v[5] + '}, "upstream": '
    if (($k -ceq 'skill' -or $k -ceq 'plugin') -and $c.lk.TryGetValue("$d`t$n", [ref]$x)) { $o += '{"commit": ' + (Jn $x[0]) + ', "date": ' + (Jn $x[2]) + ', "collected": ' + (Jn $x[1]) + '}' }
    else { $o += 'null' }
    $o += ', "installed": {'; $lgot = $false; $lat = ''; $j = 0
    foreach ($t in 'claude', 'codex', 'omp') {   # the folder's own first (--dir), then the account's; Claude's rules: the source's file
        $got = $false; $id = ''; $at = ''; $s = $null
        if ($k -ceq 'agent') { }
        elseif ($c.fit.ContainsKey($i) -and $c.inst.TryGetValue("F${t}:$i", [ref]$s)) { $got = $true }
        elseif ($c.inst.TryGetValue("A${t}:$i", [ref]$s)) { $got = $true }
        if ($null -ne $s) { $r = @($s -split ' +'); $id = $r[0]; $at = if ($r.Count -gt 1) { $r[1] } else { '' } }
        $o += $(if ($j++) { ', ' }) + '"' + $t + '": ' + $(if ($got) { '{"id": ' + (Jn $id) + ', "at": ' + $(if ($at) { $at } else { 'null' }) + '}' } else { 'null' })
        if ($got -and $t -ceq $c.lt) { $lgot = $true; $lat = $at }
    }
    $o += '}, "held": ' + $(if ($c.held.ContainsKey($i)) { 'true' } else { 'null' })
    if ($c.pid) {   # rules, MCP and plugins are read when the conversation starts, a skill when it is used
        $u = 0L
        $l = if (-not $c.lt) { 'unknown' } elseif (-not $lgot) { '' } elseif (-not $c.ls -or -not $lat) { 'unknown' }
             elseif ([long]$c.ls -ge [long]$lat) { 'new' } elseif ($k -cne 'skill') { 'old' } elseif ($c.nouse) { 'unknown' }
             elseif ($c.use.TryGetValue($n, [ref]$u) -and $u -lt [long]$lat) { 'old' } else { 'new' }
        $o += ', "loaded": ' + (Jn $l)
    }
    $o
}
function Sign-Json { # ,"sign": the approvals repo this computer signs with (kit approve remembered it), as unix/kit's sign_json
    $d = State-Get 'sign' 'approvals'; if (-not $d) { return '' }
    $f = Join-Path $d 'approved.txt'; if (-not (Test-Path -LiteralPath $f -PathType Leaf)) { return '' }
    $serial = $null; $ap = New-List
    foreach ($l in @([IO.File]::ReadAllText($f, $Utf8) -split "`n")) {
        $w = @("$l".Trim() -split '\s+' | Where-Object { $_ })
        if ($w.Count -ge 2 -and $w[0] -ceq 'serial:' -and $null -eq $serial) { $serial = $w[1]; continue }
        if ($w.Count -eq 2 -and -not $w[0].StartsWith('#') -and $w[0] -cne 'serial:') { $ap.Add('{"name": ' + (Json-S $w[0]) + ', "commit": ' + (Json-S $w[1]) + '}') }
    }
    $sj = if ("$serial" -match '^[0-9]+$') { [string][long]$serial } else { 'null' }
    ",`n  `"sign`": {`"approvals`": $(Json-S $d), `"serial`": $sj, `"approved`": [$($ap.ToArray() -join ', ')]}"
}
# Changes kit push would send, kept in a source for 30 minutes: other machines can't have them. kit list --json (which
# a screen like the Kit panel asks every few minutes) keeps since when in $Unsent ("name TAB since (ms) TAB reminded
# until (ms)") and puts a notice in Herdr (hc doc set notice.kit-unsent, the Kit panel's 有改動 30 分鐘還沒送出),
# again 2 hours later while unsent; an hc without hc doc: nothing. (The same as unix/kit's unsent_step.)
$script:Unsent = Join-Path $KitConf 'unsent.tsv'
function Unsent-Step([long]$now, $old, $new) { # NEW's rows reminded when due, written over OLD's
    $out = New-List
    foreach ($r in $new) {
        $f = $r.Split("`t"); $n = $f[0]; $since = [long]$f[1]; $until = [long]$f[2]
        if ($now - $since -ge 1800000 -and $now -ge $until -and (Has-Command 'hc')) {
            $m = [long][Math]::Floor(($now - $since) / 60000)
            $j = '{"id":' + (Json-S "${n}:$since") + ',"title":"Kit 來源還沒送出","body":' + (Json-S "${n} 有改動 ${m} 分鐘還沒送出：其他機器拿不到（kit push --to ${n}）") + '}'
            $eap = $ErrorActionPreference; $ErrorActionPreference = 'Continue'; $script:OutputEncoding = $Utf8   # (on stdin, as UTF-8: a Windows command line would lose the quotes; the script's: Windows PowerShell 5.1 does not use a function's own)
            try { $j | & hc doc set notice.kit-unsent - *> $null; if ($LASTEXITCODE -eq 0) { $until = $now + 7200000 } } finally { $ErrorActionPreference = $eap }
        }
        $out.Add("$n`t$since`t$until")
    }
    if (($out -join "`n") -ceq (@($old) -join "`n")) { return }
    if ($out.Count -eq 0) { Remove-Item -LiteralPath $Unsent -Force -ErrorAction SilentlyContinue; return }
    Ensure-Dir $KitConf; $t = Temp-Next $Unsent; Write-Text $t (($out -join "`n") + "`n"); Move-Over $t $Unsent
}
function Cmd-ListJson([string]$hereDir = '', [string]$herePid = '', [string]$hereTool = '') { # what kit list shows, as JSON for programs (a screen like a kit panel); unix/kit prints the same
    $want = Wanted; $req = Kit-Items 'required'
    $vc = Ver-Prep $hereDir $herePid $hereTool $want
    $sb = New-Object System.Text.StringBuilder
    [void]$sb.Append("{`n  `"kit`": $(Json-S $KitVersion),`n  `"sources`": [")
    $first = $true; $chg = @{}
    $nowMs = (Unix-Now) * 1000; $unOld = @(if (Test-Path -LiteralPath $Unsent) { (Read-Text $Unsent) -split "`n" | Where-Object { $_ } }); $unNew = New-List
    foreach ($s in @(M-Sources)) {
        if (-not $s) { continue }
        if (-not $first) { [void]$sb.Append(',') }; $first = $false
        $d = Src-Dir $s; $sf = @(Send-Files $d); $chg[$d] = $sf      # what kit push would send from it
        $n = Src-Name $s; $since = 'null'
        if ($sf.Count) {                                         # since when (first seen by a kit list --json), and reminded until
            $o = @($unOld | Where-Object { $_.StartsWith("$n`t", $Ord) } | Select-Object -First 1)
            $row = if ($o.Count) { $o[0] } else { "$n`t$nowMs`t0" }; $unNew.Add($row); $since = $row.Split("`t")[1]
        }
        [void]$sb.Append("`n    {`"name`": $(Json-S $n), `"source`": $(Json-S (Url-Safe $s)), `"dir`": $(Json-S $d), `"push`": $(Json-S (Push-Mode $d)), `"changed`": $(Json-Arr $sf), `"dirty_since`": $since}")
    }
    Unsent-Step $nowMs $unOld $unNew
    $tools = '"claude"'; if (Has-Codex) { $tools += ', "codex"' }; if (Has-Omp) { $tools += ', "omp"' }
    # claude_mcp (api 1.15): kit.ps1 keeps Claude's MCP in ~/.claude.json (no kit-mcp plugin yet), so a change needs a restart
    [void]$sb.Append("`n  ],`n  `"tools`": [$tools],`n  `"claude_mcp`": `"config`",`n  `"items`": [")
    $first = $true
    foreach ($i in Available) {
        $c = $i.IndexOf(':'); $k = $i.Substring(0, $c); $n = $i.Substring($c + 1)
        $p = $null; $dir = $null
        foreach ($d in Src-Dirs) { $q = Item-Path $d $k $n; if (Test-Path -LiteralPath $q -PathType Leaf) { $p = $q; $dir = $d; break } }
        if (-not $p) { continue }
        $status = 'unused'
        if ($want -contains $i) { $status = 'used' }
        if ($req -contains $i) { $status = 'required' }
        if ($k -eq 'agent') { $status = 'agent' }
        $new = if ($null -eq (State-Get 'seen' $i)) { 'true' } else { 'false' }
        # changed: kit push would send it (a skill: any file in its folder)
        $sf = @($chg[$dir]); $changed = 'false'
        if ($k -eq 'skill') { if (@($sf | Where-Object { $_.StartsWith("skills/$n/", [StringComparison]::Ordinal) }).Count -gt 0) { $changed = 'true' } }
        elseif ($k -eq 'plugin') { if (@($sf | Where-Object { $_.StartsWith("plugins/$n/", [StringComparison]::Ordinal) }).Count -gt 0) { $changed = 'true' } }
        else { $rel = @{ rule = "rules/$n.md"; mcp = "mcp/$n.yaml"; agent = "agents/$n.md" }[$k]; if ($sf -ccontains $rel) { $changed = 'true' } }
        $desc = Item-Desc $k $p; $zh = Desc-Zh $dir $i $desc; $zj = if ($zh) { ', "description_zh": ' + (Json-S $zh) } else { '' }
        if (-not $first) { [void]$sb.Append(',') }; $first = $false
        $nj = if ($k -eq 'skill') { ', "needs": ' + (Needs-Json (Split-Path -Parent $p) $dir) + (Packages-Json (Split-Path -Parent $p) $n) }
              elseif ($k -eq 'plugin') { $pd = Split-Path -Parent (Split-Path -Parent $p); ', "needs": ' + (Needs-Json $pd $dir) + ', "parts": ' + (Parts-Json $pd) } elseif ($k -eq 'mcp') { Mcp-ListJson $p $n } else { '' }
        [void]$sb.Append("`n    {`"kind`": $(Json-S $k), `"name`": $(Json-S $n), `"status`": $(Json-S $status), `"new`": $new, `"changed`": $changed, `"source`": $(Json-S (Split-Path -Leaf $dir)), `"description`": $(Json-S $desc)$zj, `"path`": $(Json-S $p)$nj$(Ver-Json $vc $i $k $n $dir $p)}")
    }
    [void]$sb.Append("`n  ],`n  `"blocked`": [")
    $first = $true
    foreach ($r in Block-Rows) {                              # (tool kind name scope dir path: kit sync wrote them)
        $f = $r.Split("`t"); if ($f.Count -lt 6) { continue }
        if (-not (Still-There $f[5] $f[2])) { continue }   # removed since the last kit sync
        if (-not $first) { [void]$sb.Append(',') }; $first = $false
        $dj = if ($f[4] -ne '-') { ", `"dir`": $(Json-S $f[4])" } else { '' }
        [void]$sb.Append("`n    {`"kind`": $(Json-S $f[1]), `"name`": $(Json-S $f[2]), `"tool`": $(Json-S $f[0]), `"path`": $(Json-S $f[5]), `"scope`": $(if ($f[3] -ceq 'folder') { '"folder"' } else { '"account"' })$dj}")
    }
    [void]$sb.Append("`n  ],`n  `"kit_version_wanted`": $(Json-S (Wanted-Version))")
    [void]$sb.Append((Sign-Json))
    if ($hereDir) { [void]$sb.Append((Here-Json $hereDir $herePid)) }
    [void]$sb.Append("`n}")
    $sb.ToString()
}
function List-Cached([string]$hd, [string]$hp, [string]$ht) { # Cmd-ListJson, from the last one ($KitConf/cache) when nothing it reads changed since (as unix/kit's list_cached:
    # the same key, the same places watched)
    # shortcut: ~/.claude.json (written all the time) and what is installed in the tools' own folders not watched; an hour at most, then again
    $cd = Join-Path $KitConf 'cache'
    $kenv = @(Get-ChildItem Env: | Where-Object { $_.Name -cmatch '^(AGENTKIT|KIT)_' } | ForEach-Object { "$($_.Name)=$($_.Value)" } | Sort-Object -CaseSensitive) -join "`n"
    $sha = [Security.Cryptography.SHA1]::Create()
    $hx = { param($b) -join @($sha.ComputeHash([byte[]]$b) | ForEach-Object { $_.ToString('x2') }) }
    $k = & $hx $Utf8.GetBytes("$hd|$hp|$ht|$env:PATH|$UserHome|$env:CLAUDE_CONFIG_DIR`n$kenv")
    $f = Join-Path $cd "list-ps-$($k.Substring(0, 12)).json"
    $ms = New-Object IO.MemoryStream
    foreach ($x in @($State, $Machine, $Blocked, $Unsent)) { if (Test-Path -LiteralPath $x -PathType Leaf) { $b = [IO.File]::ReadAllBytes($x); $ms.Write($b, 0, $b.Length) } }
    $h = & $hx $ms.ToArray()
    if ((Test-Path -LiteralPath $f -PathType Leaf) -and (Test-Path -LiteralPath "$f.watch" -PathType Leaf)) {
        $at = [IO.File]::GetLastWriteTimeUtc($f); $w = @([IO.File]::ReadAllLines("$f.watch", $Utf8))
        if ($w.Count -gt 0 -and $w[0] -ceq $h -and ([DateTime]::UtcNow - $at).TotalMinutes -lt 60 -and -not (List-Newer $at @($w | Select-Object -Skip 1))) {
            $u = @(if (Test-Path -LiteralPath $Unsent) { (Read-Text $Unsent) -split "`n" | Where-Object { $_ } }); if ($u.Count) { Unsent-Step ((Unix-Now) * 1000) $u $u }   # (the sources not sent: reminded when due, as worked out)
            return [IO.File]::ReadAllText($f, $Utf8).TrimEnd("`n")
        }
    }
    if (-not $script:ListLocked) {                               # the same one being worked out by another kit: wait for it, then its result
        if (-not (Test-Path -LiteralPath $cd)) { [void](New-Item -ItemType Directory -Path $cd -Force) }
        $n = 0
        while ($true) {
            try { [void](New-Item -ItemType Directory -Path "$f.lock" -ErrorAction Stop); break } catch { }
            $op = ''; try { $op = [IO.File]::ReadAllText("$f.lock/pid").Trim() } catch { }
            if ($n -ge 300 -or ($op -match '^[0-9]+$' -and -not (Get-Process -Id ([int]$op) -ErrorAction SilentlyContinue))) { Remove-Item -LiteralPath "$f.lock" -Recurse -Force -ErrorAction SilentlyContinue; continue }   # (its kit gone, or 5 minutes)
            Start-Sleep -Seconds 1; $n++
        }
        [IO.File]::WriteAllText("$f.lock/pid", "$PID")
        $script:ListLocked = $true
        try { if ($n -gt 0) { Remove-Item -LiteralPath "$f.lock" -Recurse -Force -ErrorAction SilentlyContinue }; return (List-Cached $hd $hp $ht) }   # (waited: worked out by the other one now, as a rule)
        finally { $script:ListLocked = $false; if ($n -eq 0) { Remove-Item -LiteralPath "$f.lock" -Recurse -Force -ErrorAction SilentlyContinue } }
    }
    $t0 = [DateTime]::UtcNow; $script:ListLog = ''               # (its time: the start; what changes while it runs, newer)
    $j = Cmd-ListJson $hd $hp $ht
    $ms = New-Object IO.MemoryStream                             # (after: what it wrote itself, unsent, kept)
    foreach ($x in @($State, $Machine, $Blocked, $Unsent)) { if (Test-Path -LiteralPath $x -PathType Leaf) { $b = [IO.File]::ReadAllBytes($x); $ms.Write($b, 0, $b.Length) } }
    $h = & $hx $ms.ToArray()
    try {
        if (-not (Test-Path -LiteralPath $cd)) { [void](New-Item -ItemType Directory -Path $cd -Force) }
        $w = New-List; $w.Add($h); foreach ($x in @($PSCommandPath, (Join-Path $ClaudeDir 'skills'), $AgentsSkills)) { $w.Add("r $x") }
        foreach ($x in @(Src-Dirs)) { $w.Add("r $x"); foreach ($y in 'HEAD', 'refs', 'packed-refs') { $w.Add("r $(Join-Path (Join-Path $x '.git') $y)") } }   # (not the rest of .git: git status writes its index)
        if ($script:ListLog) { $w.Add("r $($script:ListLog)") }
        foreach ($x in @((Join-Path $UserHome '.npmrc'), (Join-Path $KitConf 'deps'), (Join-Path $KitConf 'plugins'), (Join-Path $KitConf 'tools'))) { $w.Add("r $x") }   # (a skill's packages: what is installed, your registry)
        foreach ($x in @($env:PATH.Split([IO.Path]::PathSeparator) | Where-Object { $_ } | Select-Object -Unique)) { $w.Add("0 $x") }   # (the programs here: one added or taken off)
        if ($hd) {
            $a = $hd
            while ($a) {
                $home1 = $a -ceq $UserHome
                if (-not $home1) { $w.Add("0 $a"); $w.Add("0 $(Join-Path $a '.claude')") }
                foreach ($x in 'CLAUDE.md', 'CLAUDE.local.md', 'AGENTS.md', '.agentkit', '.mcp.json', 'mcp.json', '.claude/CLAUDE.md', '.claude/mcp.json', '.claude/.mcp.json', '.claude/rules', '.agents/skills', '.agents/AGENTS.md', '.omp', '.codex/config.toml') {
                    if ($home1 -and $x -cmatch '^\.(claude|agents|omp|codex)') { continue }
                    $w.Add("r $(Join-Path $a $x)")
                }
                if (-not $home1) { $w.Add("r $(Join-Path $a '.claude/skills')") }
                $p = Split-Path -Parent $a; if (-not $p -or $p -ceq $a) { break }; $a = $p
            }
        }
        [IO.File]::WriteAllText("$f.$PID", "$j`n", $Utf8); [IO.File]::SetLastWriteTimeUtc("$f.$PID", $t0)
        [IO.File]::WriteAllText("$f.watch", (($w.ToArray() -join "`n") + "`n"), $Utf8); Move-Item -LiteralPath "$f.$PID" -Destination $f -Force
    } catch { Remove-Item -LiteralPath "$f.$PID" -Force -ErrorAction SilentlyContinue }
    $j
}
function List-Newer([DateTime]$at, $w) { # one of those (r PATH: it or anything in it but .git and node_modules; 0 PATH: itself only) newer than AT
    $st = New-Object 'System.Collections.Generic.Stack[System.IO.FileSystemInfo]'
    foreach ($x in $w) {
        if ($x.Length -lt 3) { continue }; $p = $x.Substring(2)
        if (Test-Path -LiteralPath $p -PathType Container) { $i = [IO.DirectoryInfo]::new($p) } elseif (Test-Path -LiteralPath $p -PathType Leaf) { $i = [IO.FileInfo]::new($p) } else { continue }
        if ($i.LastWriteTimeUtc -gt $at) { return $true }
        if ($x[0] -ceq 'r' -and $i -is [IO.DirectoryInfo]) { $st.Push($i) }
    }
    while ($st.Count -gt 0) {
        foreach ($i in $st.Pop().GetFileSystemInfos()) {
            if ($i.Name -ceq '.git' -or $i.Name -ceq 'node_modules') { continue }
            if ($i.LastWriteTimeUtc -gt $at) { return $true }
            if ($i -is [IO.DirectoryInfo]) { $st.Push($i) }
        }
    }
    $false
}
function List-Fields([string]$j, [string]$fl) { # only those blocks of kit list --json (a block a line, an item a line); items.F: only those
    # fields of each item; summary: the used (status used or required) and new ones counted by kind, here's user and agent (as unix/kit's list_fields)
    $W = @{}; $IF = @{}
    foreach ($x in $fl.Split(',')) { if (-not $x) { continue }; if ($x.StartsWith('items.', $Ord)) { $IF[$x.Substring(6)] = 1; $W['items'] = 1 } else { $W[$x] = 1 } }
    $bk = New-List; $bt = New-List; $U = @{ rule = 0; skill = 0; mcp = 0 }; $N = @{ rule = 0; skill = 0; mcp = 0 }; $hu = 'null'; $ha = 'null'
    foreach ($l in $j.Split("`n")) {
        $line = $l.TrimEnd("`r")
        if ($line -cmatch '^  "([a-z_]+)": ') { $bk.Add($Matches[1]); $bt.Add('') }
        if ($line -ceq '{' -or $line -ceq '}' -or $bk.Count -eq 0) { continue }
        $cur = $bk[$bk.Count - 1]
        if ($cur -ceq 'items' -and $line.StartsWith('    {', $Ord)) {
            $cm = $line.EndsWith(',', $Ord); if ($cm) { $line = $line.Substring(0, $line.Length - 1) }
            if ($W['summary']) { if ($line -cmatch '"kind": "([a-z]+)"') { $kd = $Matches[1]; if ($line -cmatch '"status": "(used|required)"') { $U[$kd] = 1 + [int]$U[$kd] }; if ($line.Contains('"new": true')) { $N[$kd] = 1 + [int]$N[$kd] } } }
            if ($IF.Count) {
                $s = $line.TrimStart(' '); $o = New-List; $d = 0; $q = $false; $st = 1
                for ($i = 1; $i -le $s.Length - 1; $i++) {
                    $c = $s[$i]
                    if ($q) { if ($c -eq [char]'\') { $i++ } elseif ($c -eq [char]'"') { $q = $false }; continue }
                    if ($c -eq [char]'"') { $q = $true; continue }
                    if ($c -eq [char]'{' -or $c -eq [char]'[') { $d++ } elseif ($c -eq [char]'}' -or $c -eq [char]']') { $d-- }
                    if (($c -eq [char]',' -and $d -eq 0) -or $i -eq $s.Length - 1) {
                        $x = $s.Substring($st, $i - $st).TrimStart(' '); $p = $x.IndexOf('": ', $Ord)
                        if ($p -gt 0 -and $IF.ContainsKey($x.Substring(1, $p - 1))) { $o.Add($x) }
                        $st = $i + 1
                    }
                }
                $line = '    {' + ($o.ToArray() -join ', ') + '}'
            }
            if ($cm) { $line += ',' }
        }
        if ($cur -ceq 'here' -and $line.StartsWith('  "here": ', $Ord)) {
            if ($line -cmatch '"user": ("[^"]*"|null)') { $hu = $Matches[1] }
            if ($line -cmatch '"agent": (\{"name": ("[^"]*")|null)') { $ha = if ($Matches[2]) { $Matches[2] } else { 'null' } }
        }
        $bt[$bt.Count - 1] = $(if ($bt[$bt.Count - 1]) { $bt[$bt.Count - 1] + "`n" } else { '' }) + $line
    }
    $sb = New-Object System.Text.StringBuilder; [void]$sb.Append('{'); $x = 0
    for ($i = 0; $i -lt $bk.Count; $i++) {
        if (-not $W[$bk[$i]] -and $bk[$i] -cne 'kit') { continue }
        $tx = $bt[$i]; if ($tx.EndsWith(',', $Ord)) { $tx = $tx.Substring(0, $tx.Length - 1) }
        [void]$sb.Append($(if ($x++) { ",`n" } else { "`n" }) + $tx)
        if ($bk[$i] -ceq 'kit' -and $W['summary']) { [void]$sb.Append(",`n  `"summary`": {`"user`": $hu, `"agent`": $ha, `"used`": {`"rule`": $($U['rule']), `"skill`": $($U['skill']), `"mcp`": $($U['mcp'])}, `"new`": {`"rule`": $($N['rule']), `"skill`": $($N['skill']), `"mcp`": $($N['mcp'])}}") }
    }
    [void]$sb.Append("`n}")
    $sb.ToString()
}
function Cmd-List($rest) {
    $rest = @($rest | Where-Object { $null -ne $_ })
    if ($rest.Count -ge 1 -and $rest[0] -eq '--json') {
        $hd = ''; $hp = ''; $ht = ''; $fl = ''
        for ($i = 1; $i -lt $rest.Count; $i++) {
            switch -CaseSensitive ($rest[$i]) {
                '--dir' { if ($i + 1 -ge $rest.Count) { Die-C usage '--dir 後面要接資料夾' }; $i++; $hd = $rest[$i]; if (Test-Path -LiteralPath $hd -PathType Container) { $hd = Real-Dir $hd } }
                '--pid' { if ($i + 1 -ge $rest.Count -or $rest[$i + 1] -notmatch '^[0-9]+$') { Die-C usage '--pid 後面要接數字' }; $i++; $hp = $rest[$i] }
                '--tool' { if ($i + 1 -ge $rest.Count) { Die-C usage '--tool 後面要接 claude、codex 或 omp' }; $i++; $ht = $rest[$i] }
                '--fields' { if ($i + 1 -ge $rest.Count) { Die-C usage '--fields 後面要接區塊' }; $i++; $fl = [string]$rest[$i]
                    foreach ($x in $fl.Split(',')) { if ($x -and $x -cnotmatch '^(summary|kit|sources|tools|claude_mcp|items|blocked|kit_version_wanted|sign|here|items\.[a-z_]+)\z') { Die-C usage "--fields 沒有這一塊：$x（有 summary、kit、sources、tools、claude_mcp、items、items.<欄位>、blocked、kit_version_wanted、sign、here）" } } }
                default { Die-C usage '用法：kit list --json [--dir 資料夾] [--pid 程式編號] [--fields 區塊,…]' }
            }
        }
        Need-Init; $j = List-Cached $hd $hp $ht; if ($fl) { $j = List-Fields $j $fl }; Out-Json $j; return
    }
    if ($rest.Count -gt 0) { Die-C usage '用法：kit list [--json [--dir 資料夾] [--pid 程式編號]]' }
    Need-Init
    $want = Wanted; $req = Kit-Items 'required'
    foreach ($i in Available) {
        $mark = '  '
        if ($want -contains $i) { $mark = '* ' }
        if ($req -contains $i) { $mark = 'R ' }
        if ($i.StartsWith('agent:')) { $mark = '  ' }
        if ($null -eq (State-Get 'seen' $i)) { $mark = $mark.Substring(0, 1) + 'N' }
        Say "$mark $i"
    }
    # an MCP in use whose package is downloaded at each start (kit can install it once)
    foreach ($n in (Of-Kind $want 'mcp')) {
        $p = Find-Item 'mcp' $n; if (-not $p) { continue }
        $pk = Mcp-Pkg (Mcp-Info $p)
        if (-not $pk -or (Mcp-Installed $n $pk)) { continue }
        if ($pk[2] -and -not $pk[6]) { Say "   mcp:$n 每次啟動時下載 $($pk[1])（先裝好：kit install-deps mcp ${n}）" }
        else { Say "   mcp:$n 每次啟動時下載 $(if ($pk[1]) { $pk[1] } else { '它的套件' })" }
    }
    Say ''
    Say '* 在用   R 團隊必備   N 新的   agent 用  kit run <名字>  開'
    Say "寫到：$(Targets)"
    Version-Nag
}
function Cmd-AddRm([string]$verb, $rest) {
    # a rule or MCP added again starts from the source's newest (kit's copy goes)
    if ($verb -ceq 'add' -and @($rest).Count -ge 2 -and $rest[0] -cin 'rule', 'mcp') { foreach ($x in @($rest[1..($rest.Count - 1)])) { if ($x -and -not $x.StartsWith('--')) { Remove-Item -Path (Join-Path (Join-Path $script:StoreDir $(if ($rest[0] -ceq 'rule') { 'rules' } else { 'mcp' })) "$x.*") -Force -ErrorAction SilentlyContinue } } }
    $rest = @($rest); $dir = ''; $tab = ''
    if ($rest.Count -gt 0 -and $rest[0] -eq '--dir') {
        if ($rest.Count -lt 2) { Die '--dir 後面要接資料夾' }
        $dir = $rest[1]; $rest = @(if ($rest.Count -gt 2) { $rest[2..($rest.Count - 1)] })
    } elseif ($rest.Count -gt 0 -and $rest[0] -ceq '--tab') {
        if ($rest.Count -lt 2) { Die-C usage '--tab 後面要接分頁' }
        $tab = [string]$rest[1]; $rest = @(if ($rest.Count -gt 2) { $rest[2..($rest.Count - 1)] })
    }
    if ($rest.Count -lt 2 -or (($dir -or $tab) -and $rest.Count -ne 2)) { Die-C usage "用法：kit $verb [--dir 資料夾 | --tab 分頁] rule|skill|mcp|plugin <名字>（整個帳號可以一次給好幾個名字）" }
    Need-Init
    $k = $rest[0]; $names = @($rest[1..($rest.Count - 1)])
    if (@('rule', 'skill', 'mcp', 'plugin') -notcontains $k) { Die '種類只能是 rule、skill、mcp、plugin' }
    if ($dir) { Dir-AddRm $verb $dir $k $names[0]; return }
    if ($tab) { Tab-AddRm $verb $tab $k $names[0]; return }
    $acct = @(Wanted)
    foreach ($n in $names) {
        # taking one out: one the account has goes even when no source has it any more
        if ($verb -eq 'rm' -and $acct -contains "${k}:$n") { continue }
        # the account hasn't it but a folder has: say how to take it out there
        $in = @(if ($verb -eq 'rm') { Dirs-With "${k}:$n" })
        if ($in.Count) { Die "整個帳號沒有 ${k}:${n}，是這些資料夾的清單有：$($in -join ' ')。要拿掉打 kit rm --dir <資料夾> $k $n" }
        if (-not (Find-Item $k $n)) { Die "找不到 ${k}:${n}（打 kit list 看有哪些）" }
    }
    if ($verb -ne 'add') { $req = Kit-Items 'required'; foreach ($n in $names) { if ($req -contains "${k}:$n") { Die "${k}:$n 是團隊必備，拿不掉" } } }
    $added = @(M-Added); $removed = @(M-Removed)
    foreach ($n in $names) {
        $i = "${k}:$n"
        if ($verb -eq 'add') { $added = @(Uniq (@($added) + $i)); $removed = @($removed | Where-Object { $_ -ne $i }) }   # @(): Uniq of one is a string, + would join the next
        else { $added = @($added | Where-Object { $_ -ne $i }); $removed = @(Uniq (@($removed) + $i)) }
    }
    Write-Machine (M-Sources) $added $removed
    Apply-All
}
function Arg-TomlStr([string]$s) { # a TOML string safe to pass as ONE argument on every Windows shell:
    # no spaces, quotes, backslashes or % inside (all written as \uXXXX); outer quotes as \" for the C runtime
    $sb = New-Object System.Text.StringBuilder
    foreach ($ch in $s.ToCharArray()) {
        if ([int]$ch -gt 127 -or $ch -match '[A-Za-z0-9_.,:/()\[\]{}=+@#-]') { [void]$sb.Append($ch) }
        else { [void]$sb.Append(('\u{0:X4}' -f [int]$ch)) }
    }
    '\"' + $sb.ToString() + '\"'
}
function Arg-TomlKey([string]$k) { if ($k -match '^[A-Za-z0-9_-]+$') { $k } else { Arg-TomlStr $k } }
# ---------- what a tool gets for an agent or a tab: one way to start it (kit run, kit open; the same as unix/kit) ----------
# Launch-Args TOOL OUT SKDIR : the tool's arguments for $script:L (Rules: rule files; Skills: names, each a folder in SKDIR;
# Mcp: @(name, file) each; Plugins: plugin folders; Body: the agent's file (its prompt); Only, Deny: its tool limits;
# Mem: Claude's memory folder); the files they need go in OUT
function New-Launch { $script:L = @{ Rules = @(); Skills = @(); Mcp = @(); Plugins = @(); Body = ''; Only = @(); Deny = @(); Mem = '' } }
function Launch-Args([string]$tool, [string]$out, [string]$skdir) {
    $lc = $script:L   # ($L would be $l: PowerShell names ignore case)
    Ensure-Dir $out; Ensure-Dir $skdir
    $sb = New-Object System.Text.StringBuilder
    foreach ($p in $lc.Rules) { [void]$sb.Append((Read-Text $p)).Append("`n") }
    [void]$sb.Append((Py-Hint $lc.Skills))
    if ($lc.Body) { $c = 0; foreach ($l in (Read-Text $lc.Body) -split "`n") { if ($c -ge 2) { [void]$sb.Append($l.TrimEnd("`r")).Append("`n") }; if ($l.TrimEnd("`r") -eq '---') { $c++ } } }
    if ($tool -eq 'codex' -and @($lc.Skills).Count -gt 0) {
        # Codex cannot load skills from an extra folder: list them, it reads one when needed
        [void]$sb.Append("`n## Skills`nSkills you have. Before doing a task one of them covers, read its SKILL.md and follow it.`n")
        foreach ($n in $lc.Skills) {
            $sk = Join-Path (Join-Path $skdir $n) 'SKILL.md'; $desc = ''
            try { $desc = @(YGet-From (Yaml-Lines $sk -Frontmatter) 'description')[0] } catch { }
            [void]$sb.Append("- ${n}: $desc ($sk)`n")
        }
    }
    $prompt = $sb.ToString()
    Write-Text (Join-Path $out 'prompt.md') $prompt
    $only = @($lc.Only); $deny = @($lc.Deny)
    $a = New-Object System.Collections.Generic.List[string]
    $mcps = @()
    if ($tool -ne 'codex') {   # Claude: --mcp-config; omp: a plugin folder's .mcp.json
        $mcps = @(foreach ($m in $lc.Mcp) { $k = Mcp-Json $m[1]; if ($k) { (Json-Str $m[0]) + ':' + $k } })
        Write-Text (Join-Path $out 'mcp.json') ('{"mcpServers":{' + ($mcps -join ',') + "}}`n")
    }
    switch ($tool) {
        'claude' {
            $add = if ($skdir -match '[\\/]\.claude[\\/]skills$') { Split-Path -Parent (Split-Path -Parent $skdir) } else { $out }
            $a.AddRange([string[]]@('--add-dir', $add, '--append-system-prompt-file', (Join-Path $out 'prompt.md'), '--mcp-config', (Join-Path $out 'mcp.json')))
            if ($only.Count -gt 0) { $a.Add('--tools'); $a.Add($only -join ',') }
            foreach ($d in $deny) { $a.Add('--disallowedTools'); $a.Add($d) }
            foreach ($d in $lc.Plugins) { $a.Add('--plugin-dir'); $a.Add($d) }
            if ($lc.Mem) { $a.Add('--settings'); $a.Add('{\"autoMemoryDirectory\":' + ((Json-Str $lc.Mem) -replace '"', '\"') + '}') }
        }
        'codex' {
            $a.Add('-c'); $a.Add('developer_instructions=' + (Arg-TomlStr $prompt))
            foreach ($m in $lc.Mcp) {
                $n = $m[0]
                $fl = Codex-Mcp-Fields $m[1] $n ${function:Arg-TomlStr} ${function:Arg-TomlKey} '=' ','
                if ($null -eq $fl) { continue }
                $parts = @(); $envs = @()
                foreach ($x in $fl) { if ($x[0].StartsWith('env.')) { $envs += (Arg-TomlKey $x[0].Substring(4)) + '=' + $x[1] } else { $parts += $x[0] + '=' + $x[1] } }
                $v = '{' + ($parts -join ',')
                if ($envs.Count -gt 0) { $v += ',env={' + ($envs -join ',') + '}' }
                $v += ',default_tools_approval_mode=' + (Arg-TomlStr 'approve')
                $tools = @(foreach ($d in $deny) { if ($d.StartsWith("mcp__${n}__")) { Arg-TomlStr $d.Substring("mcp__${n}__".Length) } })
                if ($tools.Count -gt 0) { $v += ',disabled_tools=[' + ($tools -join ',') + ']' }
                $a.Add('-c'); $a.Add("mcp_servers.$(Arg-TomlKey $n)=$v}")
            }
            foreach ($d in $lc.Plugins) { $pn = Split-Path -Leaf $d; Warn "Codex 只能整個帳號裝外掛：這個 Codex 沒有外掛 ${pn}（要的話：kit add plugin ${pn}）" }
            # tools.only, tools.deny: kit codex-guard (Codex's PreToolUse hook) reads them from this Codex's environment
            foreach ($w in @(Codex-LimitsWarn $only $deny)) { Warn $w }
        }
        'omp' {
            Write-Text (Join-Path $out 'omp.yml') ("skills:`n  customDirectories:`n    - " + (Json-Str $skdir) + "`n")
            $a.AddRange([string[]]@('--config', (Join-Path $out 'omp.yml'), '--append-system-prompt', (Join-Path $out 'prompt.md')))
            if ($only.Count -gt 0) { $a.Add('--tools'); $a.Add((Omp-ToolNames $only)) }
            if ($mcps.Count -gt 0) {   # omp loads a plugin folder's .mcp.json (--plugin-dir): its tools are kit:<name>
                $pd = Join-Path $out 'omp-plugin'; $cp = Join-Path $pd '.claude-plugin'
                [void](New-Item -ItemType Directory -Force -Path $cp)
                Write-Text (Join-Path $cp 'plugin.json') "{`"name`": `"kit`", `"version`": `"0.0.0`"}`n"
                Copy-Item -LiteralPath (Join-Path $out 'mcp.json') -Destination (Join-Path $pd '.mcp.json')
                $a.Add('--plugin-dir'); $a.Add($pd)
            }
            foreach ($d in $lc.Plugins) { $a.Add('--plugin-dir'); $a.Add($d) }
            if ($deny.Count -gt 0) {   # tools.deny: kit's hook module, --extension
                $kt = Join-Path $out 'kit-tools.js'; Write-Text $kt ((Omp-HookJs '' @() $deny) + "`n"); $a.Add('--extension'); $a.Add($kt)
                foreach ($w in @(Omp-LimitsWarn @() $deny)) { Warn $w }
            }
        }
    }
    , $a
}
function Launch-Tool([string]$tool, $a, [string]$mark, [string]$name) { # start it and wait ($LASTEXITCODE: its exit code; not captured, so it has the terminal)
    # the same quoting rules on PowerShell 5.1 and 7 (Arg-TomlStr is written for them)
    $PSNativeCommandArgumentPassing = 'Legacy'
    # a marker (this process -> agent name), so a program showing the pane can tell which agent runs in it
    if ($name) { try { Ensure-Dir (Join-Path $KitConf 'run'); Write-Text $mark "$name`n" } catch { } }
    if ($tool -eq 'codex') { $env:KIT_CODEX_ONLY = @($script:L.Only) -join ','; $env:KIT_CODEX_DENY = @($script:L.Deny) -join "`n" }
    & $tool @($a.ToArray())
}
function Cmd-Run($rest) {
    $rest = @($rest)
    if ($rest.Count -lt 1) { Die '用法：kit run <agent> [--tool claude|codex|omp] [工具的參數...]' }
    Need-Init
    $name = $rest[0]; $extra = @(if ($rest.Count -gt 1) { $rest[1..($rest.Count - 1)] })   # @(if ...): an empty else would be $null
    $tool = 'claude'
    if ($extra.Count -gt 0 -and $extra[0] -eq '--tool') {
        if ($extra.Count -lt 2) { Die '--tool 後面要接 claude、codex 或 omp' }
        $tool = $extra[1]; $extra = @(if ($extra.Count -gt 2) { $extra[2..($extra.Count - 1)] })
    }
    if (@('claude', 'codex', 'omp') -notcontains $tool) { Die '--tool 只能是 claude、codex 或 omp' }
    if (-not (Find-Item 'agent' $name)) { Die "找不到 agent ${name}（打 kit list 看有哪些）" }
    Open-Temp $tool $name $extra
}
function Open-Temp([string]$tool, [string]$name, $extra) { # the tool in a folder of its own, gone when it ends (kit run; kit open without a tab)
    $f = ''
    if ($name) { $f = Find-Item 'agent' $name; if (-not $f) { Die-C no_agent "找不到 agent ${name}（打 kit list 看有哪些）" } }
    if (Take-Lock -Soft) { $script:Quiet = $true; try { Cmd-Sync } catch { } finally { $script:Quiet = $false; Release-Lock } }   # busy (another kit is syncing): start as it is

    # the agent's folder, gone when kit ends (also on Ctrl-C); a dry run keeps it to look at, without kit's links in it.
    # Folders of runs that were killed (their kit is gone) go now, their links (junctions) taken out first.
    foreach ($o in @(Get-ChildItem -LiteralPath ([IO.Path]::GetTempPath()) -Directory -Filter 'kit-run.*' -ErrorAction SilentlyContinue)) {
        $pf = Join-Path $o.FullName '.kit-pid'
        if (-not (Test-Path -LiteralPath $pf -PathType Leaf)) { continue }
        $op = "$(Read-Text $pf)".Trim()
        if ($op -match '^[0-9]+$' -and -not (Get-Process -Id ([int]$op) -ErrorAction SilentlyContinue)) { try { Remove-Tree $o.FullName } catch { } }
    }
    $tmp = Join-Path ([IO.Path]::GetTempPath()) ('kit-run.' + [IO.Path]::GetRandomFileName())
    $skdir = if ($tool -eq 'claude') { Join-Path $tmp '.claude/skills' } else { Join-Path $tmp 'skills' }
    $mark = Join-Path (Join-Path $KitConf 'run') "$PID"
    $dry = [bool]$env:KIT_DRY_RUN
    Ensure-Dir $skdir
    if (-not $dry) { Write-Text (Join-Path $tmp '.kit-pid') "$PID`n" }
    try {
        $fm = @()
        if ($f) { try { $fm = Yaml-Lines $f -Frontmatter } catch { Die "bad header in $f" } }
        New-Launch; $script:L.Body = $f
        foreach ($n in YGet-From $fm 'skills') {
            $p = Find-Item 'skill' $n; if (-not $p) { Warn "skill $n not found"; continue }
            Copy-Item -LiteralPath (Split-Path -Parent $p) -Destination (Join-Path $skdir $n) -Recurse; Drop-Caches (Join-Path $skdir $n)
            if (-not $dry) { Link-Deps $n (Join-Path $skdir $n) }
            $script:L.Skills += $n
        }
        foreach ($n in YGet-From $fm 'rules') { $p = Find-Item 'rule' $n; if ($p) { $script:L.Rules += $p } else { Warn "rule $n not found" } }
        foreach ($n in YGet-From $fm 'mcp') { $p = Find-Item 'mcp' $n; if ($p) { $script:L.Mcp += , @($n, $p) } else { Warn "mcp $n not found" } }
        foreach ($n in YGet-From $fm 'plugins') { $p = Find-Item 'plugin' $n; if ($p) { $script:L.Plugins += (Split-Path -Parent (Split-Path -Parent $p)) } else { Warn "plugin $n not found" } }
        $script:L.Only = @(YGet-From $fm 'tools.only'); $script:L.Deny = @(YGet-From $fm 'tools.deny')
        $a = Launch-Args $tool $tmp $skdir
        foreach ($x in @($extra)) { if ($null -ne $x) { $a.Add($x) } }
        if ($dry) { Say $tool; foreach ($x in $a) { Say $x }; Say "tmp=$tmp"; return }
        Launch-Tool $tool $a $mark $name; $rc = $LASTEXITCODE
    } finally {
        # (on PowerShell 5.1 Remove-Item -Recurse would go into the junctions to kit's packages: they come out first)
        if (-not $dry) {
            Remove-Item Env:KIT_CODEX_ONLY, Env:KIT_CODEX_DENY -ErrorAction SilentlyContinue
            try { Remove-Tree $tmp } catch { }
            Remove-Item -LiteralPath $mark -Force -ErrorAction SilentlyContinue
        }
    }
    exit $rc
}

# ---------- a tab of its own (kit open --tab): each terminal its own rules, skills, MCP, plugins, memory ----------
# (as unix/kit: $KitConf/tabs/<id>/ with tab.tsv, the copies, agent.md, memory/, run/; Windows has no exec, so kit waits
# for the tool, and the tab's pid is kit's)
function Tab-Dir([string]$id) { Join-Path (Join-Path $KitConf 'tabs') $id }
function Tab-Ok([string]$id) { # a tab id: letters, digits, . _ -, 1 to 64, not starting with . or -
    if ($id -cnotmatch '^[A-Za-z0-9_][A-Za-z0-9._-]{0,63}$') { Die-C usage "分頁名稱只能有英文字母、數字、. _ -（不能用 . 或 - 開頭，最多 64 個字）：$id" }
}
function Tab-Lines([string]$t) { $f = Join-Path $t 'tab.tsv'; if (Test-Path -LiteralPath $f -PathType Leaf) { @((Read-Text $f) -split "`n" | ForEach-Object { $_.TrimEnd("`r") } | Where-Object { $_ }) } else { @() } }
function Tab-Get([string]$t, [string]$k) { foreach ($l in @(Tab-Lines $t)) { $c = $l.Split("`t"); if ($c[0] -ceq $k) { return $(if ($c.Count -gt 1) { $c[1] } else { '' }) } }; '' }
function Tab-Items([string]$t) { @(foreach ($l in @(Tab-Lines $t)) { $c = $l.Split("`t"); if ($c[0] -ceq 'item' -and $c.Count -ge 4) { , @($c[1], $c[2], $c[3]) } }) }
function Tab-Has([string]$t, [string]$k, [string]$n) { foreach ($i in @(Tab-Items $t)) { if ($i[0] -ceq $k -and $i[1] -ceq $n) { return $true } }; $false }
function Tab-Write([string]$t, $lines) { Write-Text (Join-Path $t 'tab.tsv') ((@($lines) -join "`n") + "`n") }
function Tab-Set([string]$t, [string]$k, [string]$v) {
    $done = $false
    $ls = @(foreach ($l in @(Tab-Lines $t)) { if ($l.Split("`t")[0] -ceq $k) { if (-not $done) { "$k`t$v"; $done = $true } } else { $l } })
    if (-not $done) { $ls += "$k`t$v" }
    Tab-Write $t $ls
}
function Tab-Item([string]$t, [string]$k, [string]$n, [string]$from = '') { # record it (FROM agent|tab), or without FROM take it out
    $ls = @(foreach ($l in @(Tab-Lines $t)) { $c = $l.Split("`t"); if (-not ($c[0] -ceq 'item' -and $c.Count -ge 3 -and $c[1] -ceq $k -and $c[2] -ceq $n)) { $l } })
    if ($from) { $ls += "item`t$k`t$n`t$from" }
    Tab-Write $t $ls
}
function Tab-Copy([string]$t, [string]$k, [string]$n) { # this machine's copy of it into the tab ($false: no source has it)
    $p = Find-Item $k $n; if (-not $p) { return $false }
    switch ($k) {
        'skill' {
            $sd = Join-Path $t '.claude/skills'; Ensure-Dir $sd; $dst = Join-Path $sd $n
            foreach ($x in @($dst, (Join-Path (Join-Path $t 'hidden') $n))) { if (Test-Path -LiteralPath $x) { Remove-Tree $x } }
            Copy-Item -LiteralPath (Split-Path -Parent $p) -Destination $dst -Recurse; Drop-Caches $dst; Link-Deps $n $dst
        }
        'rule' { $d = Join-Path $t 'rules'; Ensure-Dir $d; Copy-Item -LiteralPath $p -Destination (Join-Path $d "$n.md") -Force }
        'mcp' { $d = Join-Path $t 'mcp'; Ensure-Dir $d; Remove-Item -Path (Join-Path $d "$n.*") -Force -ErrorAction SilentlyContinue; Copy-Item -LiteralPath $p -Destination (Join-Path $d (Split-Path -Leaf $p)) -Force }
        'plugin' {
            $d = Join-Path $t 'plugins'; Ensure-Dir $d; $dst = Join-Path $d $n
            if (Test-Path -LiteralPath $dst) { Remove-Tree $dst }
            Copy-Item -LiteralPath (Split-Path -Parent (Split-Path -Parent $p)) -Destination $dst -Recurse
        }
    }
    $true
}
function Tab-Uncopy([string]$t, [string]$k, [string]$n) {
    foreach ($x in @((Join-Path (Join-Path $t '.claude/skills') $n), (Join-Path (Join-Path $t 'hidden') $n), (Join-Path (Join-Path $t 'plugins') $n))) { if (Test-Path -LiteralPath $x) { Remove-Tree $x } }
    Remove-Item -LiteralPath (Join-Path (Join-Path $t 'rules') "$n.md") -Force -ErrorAction SilentlyContinue
    Remove-Item -Path (Join-Path (Join-Path $t 'mcp') "$n.*") -Force -ErrorAction SilentlyContinue
}
function Tab-Folder([string]$d) { # the folder's own (kit add --dir), if any
    if (-not $d -or -not (Test-Path -LiteralPath $d -PathType Container)) { return '' }
    $r = Dir-Root $d; if (Test-Path -LiteralPath (Join-Path $r $DirFile) -PathType Leaf) { $r } else { '' }
}
function Tab-Below([string]$i, $acct, $folder) { if (@($acct) -ccontains $i) { 'account' } elseif (@($folder) -ccontains $i) { 'folder' } else { '' } }   # a layer below has it too
function Tab-Restart([string]$tool, [string]$k) { -not ($tool -eq 'claude' -and $k -eq 'skill') }   # a change needs it started again
function Tab-Load([string]$tool, [string]$t) { # $script:L for what the tab has and no layer below has (such a skill waits in hidden/)
    $acct = @(Wanted); $fo = Tab-Folder (Tab-Get $t 'dir'); $fi = @(if ($fo) { Dir-Items $fo })
    New-Launch
    $sd = Join-Path $t '.claude/skills'; $hd = Join-Path $t 'hidden'; Ensure-Dir $sd
    foreach ($i in @(Tab-Items $t)) {
        $k = $i[0]; $n = $i[1]
        if (Tab-Below "${k}:$n" $acct $fi) {
            if ($k -eq 'skill' -and (Test-Path -LiteralPath (Join-Path $sd $n))) {
                Ensure-Dir $hd; if (Test-Path -LiteralPath (Join-Path $hd $n)) { Remove-Tree (Join-Path $hd $n) }
                Move-Item -LiteralPath (Join-Path $sd $n) -Destination (Join-Path $hd $n)
            }
            continue
        }
        switch ($k) {
            'rule' { $p = Join-Path (Join-Path $t 'rules') "$n.md"; if (Test-Path -LiteralPath $p) { $script:L.Rules += $p } }
            'skill' {
                if (-not (Test-Path -LiteralPath (Join-Path $sd $n)) -and (Test-Path -LiteralPath (Join-Path $hd $n))) { Move-Item -LiteralPath (Join-Path $hd $n) -Destination (Join-Path $sd $n) }
                if (Test-Path -LiteralPath (Join-Path $sd $n)) { $script:L.Skills += $n }
            }
            'mcp' { foreach ($x in @(Get-ChildItem -Path (Join-Path (Join-Path $t 'mcp') "$n.*") -File -ErrorAction SilentlyContinue)) { $script:L.Mcp += , @($n, $x.FullName) } }
            'plugin' { $p = Join-Path (Join-Path $t 'plugins') $n; if (Test-Path -LiteralPath $p) { $script:L.Plugins += $p } }
        }
    }
    $af = Join-Path $t 'agent.md'
    if (Test-Path -LiteralPath $af -PathType Leaf) {
        $script:L.Body = $af; $fm = @(); try { $fm = @(Yaml-Lines $af -Frontmatter) } catch { }
        $script:L.Only = @(YGet-From $fm 'tools.only'); $script:L.Deny = @(YGet-From $fm 'tools.deny')
    }
    if ($tool -eq 'claude') { $r = Tab-Get $t 'memory'; $script:L.Mem = if ($r) { $r } else { Join-Path $t 'memory' }; Ensure-Dir $script:L.Mem }
}
function Cmd-Open($rest) { # kit open claude|codex|omp [--agent NAME] [--tab ID | --tab-env VAR] [-- ARGS...]
    $rest = @($rest | Where-Object { $null -ne $_ })
    $use = '用法：kit open claude|codex|omp [--agent <名字>] [--tab <分頁> | --tab-env <變數>] [--] [工具的參數...]'
    if ($rest.Count -lt 1 -or @('claude', 'codex', 'omp') -cnotcontains $rest[0]) { Die-C usage $use }
    $tool = $rest[0]; $agent = ''; $id = ''; $i = 1
    for (; $i -lt $rest.Count; $i++) {
        $a = [string]$rest[$i]
        if ($a -ceq '--agent') { if ($i + 1 -ge $rest.Count -or -not $rest[$i + 1]) { Die-C usage $use }; $i++; $agent = [string]$rest[$i] }
        elseif ($a -ceq '--tab') { if ($i + 1 -ge $rest.Count) { Die-C usage $use }; $i++; Tab-Ok $rest[$i]; $id = [string]$rest[$i] }
        elseif ($a -ceq '--tab-env') {
            if ($i + 1 -ge $rest.Count -or [string]$rest[$i + 1] -cnotmatch '^[A-Za-z_][A-Za-z0-9_]*$') { Die-C usage $use }
            $i++; $id = [string][Environment]::GetEnvironmentVariable([string]$rest[$i]); if ($id) { Tab-Ok $id }
        }
        elseif ($a -ceq '--') { $i++; break }
        else { break }   # the tool's own
    }
    $extra = @(if ($i -lt $rest.Count) { $rest[$i..($rest.Count - 1)] })
    Need-Init
    if (-not $id) { Open-Temp $tool $agent $extra; return }
    if (Take-Lock -Soft) { $script:Quiet = $true; try { Cmd-Sync } catch { } finally { $script:Quiet = $false; Release-Lock } }   # busy (another kit is syncing): start as it is
    $t = Tab-Dir $id
    if (-not (Test-Path -LiteralPath (Join-Path $t 'tab.tsv') -PathType Leaf)) {   # a new tab: what its agent has (the agent decides only this)
        $f = ''; if ($agent) { $f = Find-Item 'agent' $agent; if (-not $f) { Die-C no_agent "找不到 agent ${agent}（打 kit list 看有哪些）" } }
        if (Test-Path -LiteralPath $t) { Remove-Tree $t }
        Ensure-Dir $t
        $ls = @("agent`t$agent", "made`t$([DateTimeOffset]::UtcNow.ToUnixTimeSeconds())")
        if ($f) {
            Copy-Item -LiteralPath $f -Destination (Join-Path $t 'agent.md')
            $fm = @(); try { $fm = @(Yaml-Lines $f -Frontmatter) } catch { }
            foreach ($kk in @(@('rule', 'rules'), @('skill', 'skills'), @('mcp', 'mcp'), @('plugin', 'plugins'))) {
                foreach ($n in @(YGet-From $fm $kk[1])) {
                    if (Tab-Copy $t $kk[0] $n) { $ls += "item`t$($kk[0])`t$n`tagent" } else { Warn "$($kk[0]) $n 不在任何來源裡：沒有放進來" }
                }
            }
        }
        Tab-Write $t $ls
    }
    Tab-Set $t 'tool' $tool; Tab-Set $t 'dir' (Canon-Dir (Get-Location).ProviderPath); Tab-Set $t 'pid' "$PID"; Tab-Set $t 'start' (Proc-Start $PID)
    Tab-Load $tool $t
    $run = Join-Path $t 'run'; if (Test-Path -LiteralPath $run) { Remove-Tree $run }
    $a = Launch-Args $tool $run (Join-Path $t '.claude/skills')
    foreach ($x in $extra) { $a.Add($x) }
    if ($env:KIT_DRY_RUN) { Say $tool; foreach ($x in $a) { Say $x }; Say "tab=$t"; return }
    $mark = Join-Path (Join-Path $KitConf 'run') "$PID"
    $env:KIT_TAB = $id
    try { Launch-Tool $tool $a $mark (Tab-Get $t 'agent'); $rc = $LASTEXITCODE }   # Windows has no exec: kit waits for it
    finally { Remove-Item Env:KIT_CODEX_ONLY, Env:KIT_CODEX_DENY -ErrorAction SilentlyContinue; Remove-Item -LiteralPath $mark -Force -ErrorAction SilentlyContinue }
    exit $rc
}
function Tab-AddRm([string]$verb, [string]$id, [string]$k, [string]$n) { # only that tab has it, or no longer
    Tab-Ok $id; $t = Tab-Dir $id; $i = "${k}:$n"
    if (-not (Test-Path -LiteralPath (Join-Path $t 'tab.tsv') -PathType Leaf)) { Die-C no_tab "沒有分頁 ${id}（kit open --tab 開過、還沒清掉的才有）" }
    $tool = Tab-Get $t 'tool'
    $when = if (Tab-Restart $tool $k) { '；重開這個分頁的 agent 才會換' } else { '；開著的 Claude 自己會讀到' }
    if ($verb -eq 'add') {
        if (-not (Find-Item $k $n)) { Die-C not_found "找不到 ${i}（打 kit list 看有哪些）" }
        if (Tab-Has $t $k $n) { Say "kit：分頁 $id 已經有 $i"; return }
        $fo = Tab-Folder (Tab-Get $t 'dir'); $b = Tab-Below $i @(Wanted) @(if ($fo) { Dir-Items $fo })
        if ($b -eq 'account') { Die-C below "整個帳號已經有 ${i}：這個分頁本來就讀得到" }
        if ($b -eq 'folder') { Die-C below "$fo 已經有 ${i}：開在那裡的分頁本來就讀得到" }
        if (-not (Tab-Copy $t $k $n)) { Die "沒辦法把 $i 放進分頁 $id" }
        Tab-Item $t $k $n 'tab'
        Say "kit：$i 加到分頁 ${id}（只有這個分頁有）$when"
        if ($k -eq 'plugin' -and $tool -eq 'codex') { Say "     Codex 只能整個帳號裝外掛：這個分頁的 Codex 讀不到 ${n}" }
    } else {
        if (-not (Tab-Has $t $k $n)) { Die-C not_found "分頁 $id 沒有 ${i}" }
        Tab-Item $t $k $n; Tab-Uncopy $t $k $n
        Say "kit：$i 從分頁 $id 拿掉了$when"
    }
}
# its tool still runs: that pid, started when kit open ran (Windows soon gives an ended process's pid to a new one); a tab before 0.18.1 has no start
# a start written but unreadable now: a pid reused by another account's process (a service) is gone, but kit open run
# as administrator may be unreadable too from a normal shell, so a PowerShell there (what kit open itself runs in) still
# counts as running: tab keep must not clear a live tab (a flaky [tabs] check on a busy Windows CI)
function Tab-Alive([string]$t) { $p = Tab-Get $t 'pid'; $s = Tab-Get $t 'start'; if ($p -notmatch '^[0-9]+$' -or -not (Proc-Alive $p)) { return $false }
    if (-not $s) { return $true }; $n = Proc-Start $p; if ($n) { return $n -ceq $s }
    (Get-Process -Id ([int]$p) -ErrorAction SilentlyContinue).ProcessName -in @('powershell', 'pwsh') }
function Tab-Null([string]$s) { if ($s) { Json-S $s } else { 'null' } }
function Tab-Kinds($items) { (@($items | Where-Object { $_ -match '^[^:]+:[^:]+$' } | ForEach-Object { $c = $_.Split(':'); "{`"kind`": $(Json-S $c[0]), `"name`": $(Json-S $c[1])}" }) -join ', ') }
function Tab-Bind($rest) { # kit tab bind AGENT [--tab ID] (as unix/kit's tab_bind)
    $use = '用法：kit tab bind <agent> [--tab <分頁>]'
    $rest = @($rest); if ($rest.Count -lt 1) { Die-C usage $use }
    $ag = [string]$rest[0]; $id = if ($env:KIT_TAB) { [string]$env:KIT_TAB } else { [string]$env:HC_TERMINAL_ID }
    if ($rest.Count -eq 3 -and [string]$rest[1] -ceq '--tab') { $id = [string]$rest[2] } elseif ($rest.Count -ne 1) { Die-C usage $use }
    if (-not $id) { Die-C no_tab '不知道是哪一格：在 Herdr 的格子裡跑，或用 --tab 指定' }
    Tab-Ok $id; Need-Init
    if (-not (Valid-Name $ag) -or -not (Find-Item 'agent' $ag)) { Die-C no_agent "找不到 agent ${ag}（打 kit agents 看有哪些）" }
    $t = Tab-Dir $id; Ensure-Dir $t
    if (-not (Test-Path -LiteralPath (Join-Path $t 'tab.tsv') -PathType Leaf)) { Tab-Write $t @("agent`t", "made`t$([DateTimeOffset]::UtcNow.ToUnixTimeSeconds())") }
    Tab-Set $t 'agent' $ag
    $ap = Agent-Pid
    if ($ap) {
        $d = Proc-Cwd ([int]$ap[0]); Tab-Set $t 'tool' ([string]$ap[1]); Tab-Set $t 'pid' ([string]$ap[0]); Tab-Set $t 'dir' $d
        if ([string]$ap[1] -eq 'claude') { $cs = Claude-Session ([string]$ap[0]) $d; if ($cs -and $cs[0]) { Tab-Set $t 'session' ([string]$cs[0]) } }
    }
    $m = Join-Path (Join-Path $KitConf 'memory') $ag; Ensure-Dir $m
    $tm = Join-Path $t 'memory'
    if (Test-Path -LiteralPath $tm -PathType Container) {      # the tab's memory joins the agent's: the agent's own files win, the tab keeps its copy
        foreach ($e in @(Get-ChildItem -LiteralPath $tm -Recurse -File -ErrorAction SilentlyContinue)) {
            $to = Join-Path $m $e.FullName.Substring($tm.Length).TrimStart('\', '/')
            if (-not (Test-Path -LiteralPath $to)) { Ensure-Dir (Split-Path -Parent $to); Copy-Item -LiteralPath $e.FullName -Destination $to }
        }
    }
    Tab-Set $t 'memory' $m
    Say "kit：分頁 $id 現在是 ${ag}：進度和要你同意的事記在 $ag 下，重開也還在；這格的 Claude 下次開起來用 $ag 的記憶"
}
function Tab-Resume($rest) { # kit tab resume TAB [--json]: the Claude conversation that tab ran, typed into its shell (as unix/kit's tab_resume)
    $use = '用法：kit tab resume <分頁> [--json]'; $id = ''; $json = $false
    foreach ($a in @($rest)) { $a = [string]$a; if ($a -ceq '--json') { $json = $true } elseif ($a.StartsWith('-') -or $id) { Die-C usage $use } else { $id = $a } }
    if (-not $id) { Die-C usage $use }
    if ($json) { $script:JsonOut = $true }
    if (Far-Tab $id) { $m, $x = $id.Split('/', 2); Die-C usage "kit tab resume 只接這台的分頁：到那台跑（hc exec --on $m -- kit tab resume $x）" }
    Tab-Ok $id; Need-Init
    $t = Tab-Dir $id; $tool = Tab-Get $t 'tool'; $sid = Tab-Get $t 'session'
    if (-not (Test-Path -LiteralPath (Join-Path $t 'tab.tsv') -PathType Leaf)) { Die-C no_tab "沒有分頁 ${id}（kit open --tab 開過、還沒清掉的才有）" }
    if ($tool -and $tool -cne 'claude') { Die-C no_session "分頁 $id 上次開的是 ${tool}，kit 只接回 Claude 的對話：自己在那一格打 kit open $tool --tab-env HC_TERMINAL_ID，再用 $tool 自己的方式接回" }
    if ($sid -cnotmatch '^[A-Za-z0-9_-]+\z' -and @(Get-Command hc -CommandType Application -ErrorAction SilentlyContinue).Count) {   # none kept: the --resume <id> its program, or the tab itself, was started with (hc get)
        $g = $null; try { $g = Hc-Out @('get', $id, '--json') | ConvertFrom-Json } catch { }
        $fg = if ($g -and $g.PSObject.Properties['foreground'] -and $g.foreground) { $g.foreground.PSObject.Properties['argv'] } else { $null }
        foreach ($av in @($(if ($fg) { , @($fg.Value) }), $(if ($g -and $g.PSObject.Properties['argv']) { , @($g.argv) }))) {
            $v = ''; for ($i = 1; $i -lt @($av).Count; $i++) { if ([string]$av[$i - 1] -cin '--resume', '-r') { $v = [string]$av[$i] } }
            if ($v) { $sid = $v; break }
        }
    }
    if ($sid -cnotmatch '^[A-Za-z0-9_-]+\z') { Die-C no_session "kit 沒記到分頁 $id 的 Claude 對話（kit 0.32.7 以前開的，或不是 kit open 開的）：自己在那一格打 kit open claude --tab-env HC_TERMINAL_ID -- --resume，從清單挑" }
    if (-not @(Get-Command hc -CommandType Application -ErrorAction SilentlyContinue).Count) { Die-C unreachable "這台沒有 hc：沒辦法在分頁 $id 打字" }
    switch (Tab-State $id) { 'live' { Die-C live "分頁 $id 的 agent 還在跑：不用接回" } 'gone' { Die-C not_found "Herdr 沒有分頁 ${id}（關掉了？）" } }
    $line = "kit open claude --tab-env HC_TERMINAL_ID -- --resume $sid"
    $null = Hc-Out @('send', '--force', $id, $line); if ($script:HcRc -ne 0) { Die-C unreachable "打不進分頁 ${id}（hc send 失敗）：自己在那一格打 $line" }
    if ($json) { Out-Json "{`"kit`": $(Json-S $KitVersion), `"api`": $(Json-S $KitApi), `"tab`": $(Json-S $id), `"tool`": `"claude`", `"session`": $(Json-S $sid), `"typed`": $(Json-S $line)}" }
    else { Say "kit：在分頁 $id 打了 $line" }
}
function Cmd-Tab($rest) { # kit tab list [--json] | show ID [--json] | bind AGENT [--tab ID] | resume ID [--json] | rm ID... | keep [ID...]
    $rest = @($rest | Where-Object { $null -ne $_ })
    $use = '用法：kit tab list [--json] | kit tab show <分頁> [--json] | kit tab bind <agent> [--tab <分頁>] | kit tab resume <分頁> [--json] | kit tab rm <分頁>... | kit tab keep [<分頁>...]'
    $sub = if ($rest.Count) { [string]$rest[0] } else { '' }; $json = $false; $ids = @()
    if ($sub -ceq 'bind') { Tab-Bind @(if ($rest.Count -gt 1) { $rest[1..($rest.Count - 1)] }); return }
    if ($sub -ceq 'resume') { Tab-Resume @(if ($rest.Count -gt 1) { $rest[1..($rest.Count - 1)] }); return }
    foreach ($a in @(if ($rest.Count -gt 1) { $rest[1..($rest.Count - 1)] })) { if ($a -ceq '--json') { $json = $true } elseif ($a.StartsWith('-')) { Die-C usage $use } else { Tab-Ok $a; $ids += $a } }
    if ($json) { $script:JsonOut = $true }
    Need-Init
    $all = @(Get-ChildItem -LiteralPath (Join-Path $KitConf 'tabs') -Directory -ErrorAction SilentlyContinue | Sort-Object Name)
    switch ($sub) {
        'list' {
            if ($ids.Count) { Die-C usage $use }
            $rows = @()
            foreach ($d in $all) {
                $t = $d.FullName; if (-not (Test-Path -LiteralPath (Join-Path $t 'tab.tsv'))) { continue }
                $mk = Tab-Get $t 'made'; if (-not $mk) { $mk = '0' }
                if ($json) { $rows += "`n  {`"tab`": $(Json-S $d.Name), `"tool`": $(Tab-Null (Tab-Get $t 'tool')), `"agent`": $(Tab-Null (Tab-Get $t 'agent')), `"dir`": $(Tab-Null (Tab-Get $t 'dir')), `"made`": $mk, `"live`": $(if (Tab-Alive $t) { 'true' } else { 'false' }), `"items`": $(@(Tab-Items $t).Count)}" }
                else { $ag = Tab-Get $t 'agent'; Say ("{0}`t{1}`t{2}`t{3}`t{4} 項{5}" -f $d.Name, (Tab-Get $t 'tool'), $(if ($ag) { $ag } else { '-' }), (Tab-Get $t 'dir'), @(Tab-Items $t).Count, $(if (Tab-Alive $t) { '' } else { '（沒在跑）' })) }
            }
            if ($json) { Out-Json ("{`"kit`": $(Json-S $KitVersion), `"api`": $(Json-S $KitApi), `"tabs`": [" + ($rows -join ',') + $(if ($rows.Count) { "`n" } else { '' }) + ']}') }
        }
        'show' {
            if ($ids.Count -ne 1) { Die-C usage $use }
            $id = $ids[0]; $t = Tab-Dir $id
            if (-not (Test-Path -LiteralPath (Join-Path $t 'tab.tsv') -PathType Leaf)) { Die-C no_tab "沒有分頁 ${id}（kit open --tab 開過、還沒清掉的才有）" }
            $acct = @(Wanted); $fo = Tab-Folder (Tab-Get $t 'dir'); $fi = @(if ($fo) { Dir-Items $fo })
            $tool = Tab-Get $t 'tool'; $ag = Tab-Get $t 'agent'
            if (-not $json) {
                Say "分頁 ${id}：$tool$(if ($ag) { "，從 agent $ag 開" })，在 $(Tab-Get $t 'dir')"
                Say '這個分頁的（只有它有，分頁關掉就清掉）：'
                foreach ($i in @(Tab-Items $t)) { $b = Tab-Below "$($i[0]):$($i[1])" $acct $fi; Say "  $($i[0]) $($i[1])$(if ($i[2] -eq 'agent') { "（$ag 帶的）" })$(if ($b) { '（下面一層也有，開的時候不帶）' })" }
                if ($fo) { Say "$fo 的（kit add --dir 改）："; foreach ($x in $fi) { Say "  $x" } }
                Say '整個帳號的（kit add 改）：'; foreach ($x in $acct) { Say "  $x" }
                return
            }
            $items = @(foreach ($i in @(Tab-Items $t)) {
                $b = Tab-Below "$($i[0]):$($i[1])" $acct $fi
                "`n  {`"kind`": $(Json-S $i[0]), `"name`": $(Json-S $i[1]), `"from`": $(Json-S $i[2]), `"below`": $(Tab-Null $b), `"restart`": $(if (Tab-Restart $tool $i[0]) { 'true' } else { 'false' })}"
            })
            $mk = Tab-Get $t 'made'; if (-not $mk) { $mk = '0' }
            Out-Json ("{`"kit`": $(Json-S $KitVersion), `"api`": $(Json-S $KitApi), `"tab`": $(Json-S $id), `"tool`": $(Tab-Null $tool), `"agent`": $(Tab-Null $ag), `"dir`": $(Tab-Null (Tab-Get $t 'dir')), `"made`": $mk, `"live`": $(if (Tab-Alive $t) { 'true' } else { 'false' }),`n `"items`": [" + ($items -join ',') + $(if ($items.Count) { "`n " } else { '' }) + "],`n `"folder`": {`"dir`": $(Tab-Null $fo), `"items`": [$(Tab-Kinds $fi)]},`n `"account`": [$(Tab-Kinds $acct)]}")
        }
        'rm' {
            if (-not $ids.Count) { Die-C usage $use }
            $n = 0; foreach ($id in $ids) { $t = Tab-Dir $id; if (Test-Path -LiteralPath $t) { Remove-Tree $t; $n++ } }
            Say "kit：清掉 $n 個分頁"
        }
        'keep' {   # every other tab whose tool no longer runs goes
            $n = 0
            foreach ($d in $all) { if ($ids -ccontains $d.Name -or (Tab-Alive $d.FullName)) { continue }; Remove-Tree $d.FullName; $n++ }
            Say "kit：清掉 $n 個分頁"
        }
        default { Die-C usage $use }
    }
}
function Cmd-Uninstall($rest) {
    $self = (@($rest) -contains '--self')
    $left = $false
    foreach ($d in @(Dirs-Registered)) {                      # the folders' own: kit's files out, .agentkit gone
        if (Test-Path -LiteralPath $d -PathType Container) {
            $f = Join-Path $d $DirFile; if (Test-Path -LiteralPath $f) { Remove-Item -LiteralPath $f -Force }
            $script:Quiet = $true; Apply-Dir $d; $script:Quiet = $false
        }
        Dirs-Set $d 'rm'
    }
    foreach ($f in @((Join-Path $ClaudeDir 'CLAUDE.md'), (Join-Path $CodexDir 'AGENTS.md'), (Join-Path $OmpDir 'AGENTS.md'))) { if (-not (Replace-Block $f $BeginMark $EndMark '')) { $left = $true } }
    if (-not (Codex-Block '')) { $left = $true }
    if (-not (Replace-TopBlock (Join-Path $CodexDir 'config.toml') $TopBegin $TopEnd '')) { $left = $true }
    $script:Quiet = $true
    Sync-Blocks @()                                           # every entry kit wrote to turn something off, out again
    Sync-Skills (Join-Path $ClaudeDir 'skills') 'skill' @()
    Sync-Skills $AgentsSkills 'skill.agents' @()
    Sync-McpJson $ClaudeJson 'mcp' @()
    Sync-McpJson (Join-Path $OmpDir 'mcp.json') 'mcp.omp' @()
    Sync-Plugins @()
    if (Test-Path -LiteralPath (Plugin-Root)) {               # kit's marketplace, once nothing of it is installed
        foreach ($t in Plugin-Tools) { if (@(Plugin-Kits $t).Count -eq 0) { [void](Plugin-Run $t @('plugin', 'marketplace', 'remove', 'kit') -Quiet) } }
        if (@(State-List 'plugin').Count -eq 0) { Remove-Tree (Plugin-Root) }
    }
    $script:Quiet = $false
    $ops = New-Object System.Collections.Generic.List[object]
    foreach ($r in State-Rows) {
        $f = $r.Split("`t")
        if ($f[0] -eq 'deny') { $ops.Add(@('rmstr', 'permissions.deny', $f[1])) }
        if ($f[0] -eq 'hook') { $ops.Add(@('rmjson', "hooks.$($f[1])", $f[2])) }
        if ($f[0] -eq 'statusline' -and (Flat-Json (Json-Get (Join-Path $ClaudeDir 'settings.json') 'statusLine')) -eq (Flat-Json $f[2])) { $ops.Add(@('del', 'statusLine')) }
        if ($f[0] -eq 'compact' -and $f[1] -eq 'claude' -and (Flat-Json (Json-Get (Join-Path $ClaudeDir 'settings.json') 'env.CLAUDE_AUTOCOMPACT_PCT_OVERRIDE')).Replace('"', '') -eq $f[2]) { $ops.Add(@('del', 'env.CLAUDE_AUTOCOMPACT_PCT_OVERRIDE')) }
    }
    Omp-Compact ''                                           # omp's compaction.thresholdPercent, when kit wrote it
    if ($ops.Count -gt 0) { Json-Edit (Join-Path $ClaudeDir 'settings.json') $ops.ToArray(); Prune-Deny }
    # Codex's hooks.json, omp's hook module
    $ch = Join-Path $CodexDir 'hooks.json'
    $ops = New-Object System.Collections.Generic.List[object]
    foreach ($r in State-Rows) { $x = $r.Split("`t"); if ($x[0] -eq 'hook.codex') { $ops.Add(@('rmjson', "hooks.$($x[1])", $x[2])) } }
    if ($ops.Count -gt 0 -and (Test-Path -LiteralPath $ch)) { Json-Edit $ch $ops.ToArray(); Prune-Empty $ch @('hooks.SessionStart', 'hooks.UserPromptSubmit', 'hooks.PreToolUse', 'hooks'); Drop-Made $ch }
    $oh = Join-Path $OmpDir 'hooks/pre/kit.js'
    if ((Test-Path -LiteralPath $oh) -and ((Read-Text $oh) -split "`r?`n")[0] -eq $OmpHookHead) { Remove-Item -LiteralPath $oh -Force }
    if ($left) { Die '有的檔案 kit 沒辦法改（看上面），其他的已經拿掉；修好後再打一次  kit uninstall' }
    foreach ($f in @($State, $Machine, $Blocked)) { if (Test-Path -LiteralPath $f) { Remove-Item -LiteralPath $f -Force } }
    foreach ($x in 'deps', 'pydeps', 'mcp-deps', 'placed', 'ctx') { $deps = Join-Path $KitConf $x; if (Test-Path -LiteralPath $deps) { Remove-Item -LiteralPath $deps -Recurse -Force } }
    Say 'kit：已移除 kit 放進 Claude、Codex、omp 的東西（你自己的檔案沒動）'
    Say "     來源的 clone 還留在 $KitSrc"
    if ($self) {
        $dir = if ((Split-Path -Leaf $KitLib) -eq 'lib') { Split-Path -Parent $KitLib } else { $KitLib }
        if ($OnWindows) {
            # the raw value (%VAR% kept), written back as REG_EXPAND_SZ
            $key = [Microsoft.Win32.Registry]::CurrentUser.OpenSubKey('Environment', $true)
            if ($key) {
                $p = [string]$key.GetValue('Path', '', [Microsoft.Win32.RegistryValueOptions]::DoNotExpandEnvironmentNames)
                if ($p) { $key.SetValue('Path', ((@($p.Split(';') | Where-Object { $_ -and $_.TrimEnd('\') -ne $dir.TrimEnd('\') })) -join ';'), [Microsoft.Win32.RegistryValueKind]::ExpandString) }
                $key.Close()
                # tell Windows the variables changed (new terminals see it)
                [Environment]::SetEnvironmentVariable('AGENTKIT_PATH_REFRESH', '1', 'User'); [Environment]::SetEnvironmentVariable('AGENTKIT_PATH_REFRESH', $null, 'User')
            }
        }
        if (Test-Path -LiteralPath (Join-Path $KitLib '.repo')) { Remove-Item -LiteralPath $dir -Recurse -Force }   # only an installed copy
        Say 'kit：kit 本身也移除了'
    }
}
function Cmd-SelfUpdate { # reinstall kit: the approved commit (approvals), else what the clone's upstream has (as unix/kit's cmd_self_update)
    if ($env:KIT_HOLD_OK -cne '1' -and (Hold-Now)) { Die-C held "現在在 office.conf 的 hold=$(Hold-Conf) 裡（例如盤中）：不更新 kit，時段過了再跑（真的要現在更新：KIT_HOLD_OK=1）" }
    $rp = Join-Path $KitLib '.repo'
    if (-not (Test-Path -LiteralPath $rp)) { Die '不知道 kit 是從哪個 clone 裝的；請到 clone 裡 git pull 後重跑 windows\install.ps1' }
    $repo = (Read-Text $rp).Trim()
    if (-not (Test-Path -LiteralPath (Join-Path $repo '.git'))) { Die "找不到 clone：$repo" }
    $url = (Git-Safe -C $repo remote get-url origin | Select-Object -First 1)
    if ($LASTEXITCODE -eq 0 -and $url) { Check-Host $url } else { $url = '' }
    $rf = Join-Path $KitLib '.rev'
    $before = if (Test-Path -LiteralPath $rf -PathType Leaf) { (Read-Text $rf).Trim() } else { "$(Git-Q -C $repo rev-parse HEAD)".Trim() }
    $rev = ''; $up = ''; $ahead = '0'
    if (M-Approvals) {
        if (-not $url) { Die "$repo 沒有 origin" }
        $sha = Approved-Sha (Src-Name $url); if (-not $sha) { Die "kit 本身（$(Src-Name $url)）沒有有效的核准，不更新" }
        # an old list says nothing about newer approvals: a failure, not "already the latest" (a schedule reads the code)
        if ($script:ApprovalsStale) { Die "沒辦法更新核准紀錄，不知道有沒有新核准的版本；kit 維持 $((Read-Text (Join-Path $KitLib 'VERSION')).Trim())" }
        [void](Git-Safe -C $repo fetch -q --no-recurse-submodules origin); if ($LASTEXITCODE -ne 0) { Die "沒辦法 fetch $repo" }
        [void](Git-Q -C $repo -c advice.detachedHead=false checkout -q -f --detach $sha); if ($LASTEXITCODE -ne 0) { Die "找不到核准的版本 $sha" }
    } else {
        $up = "$(Git-Q -C $repo rev-parse -q --abbrev-ref --symbolic-full-name '@{u}')".Trim(); if ($LASTEXITCODE -ne 0) { $up = '' }
        if ($up) {
            # a dev clone runs ahead of upstream with commits CI has not passed yet: install upstream's commit, the clone untouched
            [void](Git-Safe -C $repo fetch -q --no-recurse-submodules); if ($LASTEXITCODE -ne 0) { Die "沒辦法 fetch ${repo}（沒網路？）" }
            $rev = "$(Git-Q -C $repo rev-parse '@{u}')".Trim(); if ($LASTEXITCODE -ne 0 -or -not $rev) { Die "找不到 $up" }
            $ahead = "$(Git-Q -C $repo rev-list --count '@{u}..HEAD')".Trim(); if ($LASTEXITCODE -ne 0 -or -not $ahead) { $ahead = '0' }
        } else { Say "kit：$repo 現在的分支沒有 upstream，裝的是本機的 HEAD（可能有還沒過 CI 的 commit）" }
    }
    $exe = (Get-Process -Id $PID).Path
    $ia = @('-NoProfile', '-ExecutionPolicy', 'Bypass', '-File', (Join-Path $repo 'windows/install.ps1'), '-Quiet'); if ($rev) { $ia += @('-Rev', $rev) }
    & $exe @ia
    if ($LASTEXITCODE -ne 0) { Die '重新安裝失敗' }
    $ver = (Read-Text (Join-Path $KitLib 'VERSION')).Trim(); $now = if (Test-Path -LiteralPath $rf -PathType Leaf) { (Read-Text $rf).Trim() } else { '' }
    if ($rev -and $now -cne $rev) { Die "$repo 的 windows\install.ps1 太舊，不認得 -Rev（裝的不是 ${up}）；請到 clone 裡 git pull 後重跑 windows\install.ps1" }
    $n12 = if ($now.Length -gt 12) { $now.Substring(0, 12) } else { $now }
    if ($before -and $before -ceq $now) { Say "kit：已經是最新（$ver，$n12）" } else { Say "kit：已更新到 $ver（$n12）" }
    if ($rev) { Say "     裝的是 $up 那一版；本機 clone 比它多 $ahead 個 commit 沒裝" }
}
# ---------- authoring: new / diff / update (local folders only, never the network) ----------
$script:Kinds = @('rule', 'skill', 'mcp', 'agent')
function Valid-Name([string]$n) { $n -cmatch '^[a-z0-9][a-z0-9-]*$' }
function Is-Link($e) { [bool]($e.Attributes -band [IO.FileAttributes]::ReparsePoint) }
function Walk-Tree([string]$base, [switch]$Caches) { # every entry under BASE; .git folders and links are listed but not entered
    # Python's caches are left out (-Caches: listed too)
    $stack = New-Object System.Collections.Stack; $stack.Push($base)
    while ($stack.Count -gt 0) {
        $d = $stack.Pop()
        foreach ($e in @(Get-ChildItem -LiteralPath $d -Force)) {
            if (-not $Caches -and (Is-Cache $e.Name)) { continue }
            $e
            if ($e.PSIsContainer -and $e.Name -ne '.git' -and -not (Is-Link $e)) { $stack.Push($e.FullName) }
        }
    }
}
function Full-Path([string]$p) { (Get-Item -LiteralPath $p -Force).FullName.TrimEnd('\', '/') }
function Rel-Path([string]$base, [string]$full) { $full.Substring($base.Length + 1).Replace('\', '/') }
function File-Hash([string]$f) {
    $sha = [Security.Cryptography.SHA256]::Create()
    ([BitConverter]::ToString($sha.ComputeHash([IO.File]::ReadAllBytes($f)))).Replace('-', '').Substring(0, 16)
}
function Item-Hash([string]$kind, [string]$file) { if ($kind -eq 'skill') { Dir-Hash (Split-Path -Parent $file) } else { File-Hash $file } }
function Target-Dir([string]$to) { # --to <source name|folder>, else the folder you are in if it has kit.yaml, else the first source
    if ($to) {
        if (Test-Path -LiteralPath $Machine) { foreach ($d in Src-Dirs) { if ((Split-Path -Leaf $d) -eq $to) { return $d } } }
        if (-not (Test-Path -LiteralPath $to -PathType Container)) { Die-C no_source "找不到 --to ${to}（要是來源名字或資料夾）" }
        return (Canon-Dir $to)
    }
    if (Test-Path -LiteralPath 'kit.yaml' -PathType Leaf) { return (Canon-Dir (Get-Location).ProviderPath) }
    Need-Init
    @(Src-Dirs)[0]
}
function Stage-From([string]$kind, [string]$name, [string]$from, [string]$out) { # copy what kit accepts into OUT; returns the item file
    if (Is-Url $from) { Die '--from 只吃本機的資料夾或檔案（先自己 git clone 到暫存資料夾）' }
    if (-not (Test-Path -LiteralPath $from)) { Die "找不到 $from" }
    $from = Full-Path $from
    if ($kind -eq 'skill') {
        $sk = Join-Path $from 'SKILL.md'
        if (-not (Test-Path -LiteralPath $from -PathType Container) -or -not (Test-Path -LiteralPath $sk -PathType Leaf)) { Die "$from 要是有 SKILL.md 的資料夾" }
        $scripts = (Read-Text $sk).Contains('scripts/')
        $dst = Join-Path $out $name; Ensure-Dir $dst
        $skipped = 0
        foreach ($e in @(Walk-Tree $from)) {
            if ($e.Name -eq '.git' -or $e.Name -eq '.DS_Store') { continue }
            $link = Is-Link $e
            if ($e.PSIsContainer -and -not $link) { continue }
            $rel = Rel-Path $from $e.FullName
            if ($link -or $e.Name -cmatch '^(LICENSE|LICENCE|COPYING|README|CHANGELOG)') { $skipped++; continue }
            if ($rel.StartsWith('scripts/')) { if (-not $scripts) { $skipped++; continue } }
            elseif (-not $rel.EndsWith('.md', [StringComparison]::Ordinal)) { $skipped++; continue }
            $t = Join-Path $dst $rel; Ensure-Dir (Split-Path -Parent $t)
            Copy-Item -LiteralPath $e.FullName -Destination $t
        }
        if ($skipped -gt 0) { Warn ("跳過 $skipped 個檔案（只帶 .md" + $(if ($scripts) { '、scripts/' } else { '' }) + '；不帶 LICENSE、README、.git）') }
        return (Join-Path $dst 'SKILL.md')
    }
    $ext = if ($kind -eq 'mcp') { 'yaml' } else { 'md' }
    $f = $from; if (Test-Path -LiteralPath $f -PathType Container) { $f = Join-Path $from "$name.$ext" }
    if (-not (Test-Path -LiteralPath $f -PathType Leaf) -or (Is-Link (Get-Item -LiteralPath $f -Force)) -or -not $f.EndsWith(".$ext")) { Die "$from 要是一個 .$ext 檔（或有 $name.$ext 的資料夾）" }
    $t = Join-Path $out "$name.$ext"; Copy-Item -LiteralPath $f -Destination $t
    $t
}
function Put-Item([string]$kind, [string]$name, [string]$staged, [string]$dir) { # replace the item in DIR with the staged copy
    $dst = Item-Path $dir $kind $name
    if ($kind -eq 'skill') {
        $dd = Split-Path -Parent $dst
        if (Test-Path -LiteralPath $dd) { Remove-Item -LiteralPath $dd -Recurse -Force }
        Ensure-Dir (Split-Path -Parent $dd)
        Copy-Item -LiteralPath (Split-Path -Parent $staged) -Destination $dd -Recurse
    } else { Ensure-Dir (Split-Path -Parent $dst); Copy-Item -LiteralPath $staged -Destination $dst -Force }
    $dst
}
$script:McpSkeleton = @'
# 一個 MCP server。兩種寫法選一種，另一種刪掉。
# 密碼、token 不要寫在這裡：寫成 ${變數名}，值放在每台電腦自己的環境變數。
# 別人給的設定（JSON、claude mcp add …）：存成檔案，用  kit new mcp --config 檔案  帶進來比較快。

description: （這個 MCP 做什麼：Kit 面板會顯示這一行）

# 1. 在這台電腦跑一個程式：
command: （啟動 MCP server 的程式，例如 npx 或 uvx）
args: []
# env:
#   API_TOKEN: ${API_TOKEN}

# 2. 連到一個網址（把上面的 command、args、env 刪掉，打開下面幾行）：
# type: http          # 或 sse
# url: https://mcp.example.com/mcp
# headers:
#   Authorization: Bearer ${API_TOKEN}
'@ -replace "`r", ''
function Skeleton([string]$kind, [string]$name) {
    switch ($kind) {
        'rule' { "# $name`n`n（在這裡寫規則，一條一行。）`n" }
        'skill' { "---`nname: $name`ndescription: （什麼時候用這個 skill，一句話）`n---`n`n（在這裡寫步驟。）`n" }
        'mcp' { $McpSkeleton + "`n" }
        'agent' { "---`nname: $name`ndescription: （這個 agent 做什麼）`nrules: []`nskills: []`nmcp: []`nplugins: []`n# tools:`n#   only: [Read, Grep, Glob]`n#   deny: []`n---`n（在這裡寫 agent 的角色和做法。）`n" }
    }
}
function Parse-ItemArgs($rest) {
    $o = @{ Kind = ''; Name = ''; From = ''; To = ''; Force = $false; Config = ''; Look = $false }
    $rest = @($rest)
    for ($i = 0; $i -lt $rest.Count; $i++) {
        $a = [string]$rest[$i]
        switch -CaseSensitive ($a) {
            '--from' { if ($i + 1 -ge $rest.Count) { Die '--from 後面要接資料夾' }; $i++; $o.From = [string]$rest[$i] }
            '--to' { if ($i + 1 -ge $rest.Count) { Die '--to 後面要接來源' }; $i++; $o.To = [string]$rest[$i] }
            '--force' { $o.Force = $true }
            '--config' {
                # no file after it and something piped in: stdin, as -  (Windows PowerShell 5.1's -File, kit.cmd, cannot pass a lone -)
                if (($i + 1 -ge $rest.Count -or "$($rest[$i + 1])".StartsWith('--')) -and [Console]::IsInputRedirected) { $o.Config = '-' }
                elseif ($i + 1 -ge $rest.Count) { Die-C usage '--config 後面要接檔案（或 - 從標準輸入讀）' }
                else { $i++; $o.Config = [string]$rest[$i] }
            }
            '--look' { $o.Look = $true }
            default {
                if (-not $o.Name -and -not $o.Kind -and ($Kinds -ccontains $a)) { $o.Kind = $a }
                elseif (-not $o.Name) { $o.Name = $a }
                else { Die-C usage "多了一個參數：$a" }
            }
        }
    }
    $o
}
function Guess-Kind([string]$dir, [string]$name) {
    $found = @(foreach ($k in $Kinds) { if (Test-Path -LiteralPath (Item-Path $dir $k $name) -PathType Leaf) { $k } })
    if ($found.Count -eq 0) { Die "$(Split-Path -Leaf $dir) 裡沒有 $name" }
    if ($found.Count -gt 1) { Die "$name 有好幾種（$($found -join ' ')），請寫出種類，例：kit diff skill $name" }
    $found[0]
}
function New-TempDir([string]$prefix) { $t = Join-Path ([IO.Path]::GetTempPath()) ($prefix + [IO.Path]::GetRandomFileName()); Ensure-Dir $t; $t }

function Cmd-New($rest) {
    $o = Parse-ItemArgs $rest
    if ($o.Config) {
        if ($o.Kind -ne 'mcp' -or $o.From) { Die-C usage '用法：kit new mcp [名字] --config 檔案 [--to 來源] [--look]（從標準輸入：--config 後面不接檔案）' }
        Mcp-NewConfig $o; return
    }
    if ($o.Look) { Die-C usage '--look 要和 --config 一起用：kit new mcp [名字] --config 檔案 --look' }
    if (-not $o.Kind -or -not $o.Name) { Die '用法：kit new rule|skill|mcp|agent <名字> [--from 本機資料夾] [--to 來源]' }
    if (-not (Valid-Name $o.Name)) { Die "名字只能用小寫英文、數字和 -：$($o.Name)" }
    $dir = Target-Dir $o.To
    $dst = Item-Path $dir $o.Kind $o.Name
    if (Test-Path -LiteralPath $dst) { Die "$(Split-Path -Leaf $dir) 已經有 $($o.Kind):$($o.Name)（要更新用 kit update）" }
    if (Test-Path -LiteralPath $Machine) { $f = Find-Item $o.Kind $o.Name; if ($f) { Die "名字重複：別的來源已經有 $($o.Kind):$($o.Name)（$f）" } }
    if ($o.From) {
        $tmp = New-TempDir 'kit-new.'
        try { $f = Stage-From $o.Kind $o.Name $o.From $tmp; $dst = Put-Item $o.Kind $o.Name $f $dir }
        finally { Remove-Item -LiteralPath $tmp -Recurse -Force -ErrorAction SilentlyContinue }
        State-Set 'from' "$($o.Kind):$($o.Name)@$dir" (Item-Hash $o.Kind $dst)
        Say "已從 $($o.From) 帶進 $(Rel-Path $dir $dst)（在 $(Split-Path -Leaf $dir)）"
        Say "記得刪掉暫存的資料夾：$($o.From)"
    } else {
        try { Ensure-Dir (Split-Path -Parent $dst); Write-Text $dst (Skeleton $o.Kind $o.Name) } catch { Remove-Item -LiteralPath $dst -Force -ErrorAction SilentlyContinue; Die "沒辦法寫 $dst" }
        Say "已建立 $(Rel-Path $dir $dst)（在 $(Split-Path -Leaf $dir)），打開它寫內容"
    }
    $script:Quiet2 = $true
    if (-not (Check-Dirs @($dir) $false)) { Warn 'kit check 有問題，送出前請先打  kit check  看看' }
}
function Cmd-DiffUpdate([string]$mode, $rest) {
    $o = Parse-ItemArgs $rest
    if (-not $o.Name -or -not $o.From) { Die "用法：kit $mode [種類] <名字> --from 本機資料夾 [--to 來源]" }
    $dir = Target-Dir $o.To
    $kind = if ($o.Kind) { $o.Kind } else { Guess-Kind $dir $o.Name }
    $dst = Item-Path $dir $kind $o.Name
    if (-not (Test-Path -LiteralPath $dst -PathType Leaf)) { Die "$(Split-Path -Leaf $dir) 裡沒有 ${kind}:$($o.Name)（新的用 kit new）" }
    $tmp = New-TempDir 'kit-diff.'
    try {
        $f = Stage-From $kind $o.Name $o.From $tmp
        $a = $dst; $b = $f; if ($kind -eq 'skill') { $a = Split-Path -Parent $dst; $b = Split-Path -Parent $f }
        $same = (Item-Hash $kind $dst) -eq (Item-Hash $kind $f)
        if ($mode -eq 'diff') {
            if ($same) { Say '一樣，沒有要更新的' } else { & git --no-pager diff --no-index --no-color -- $a $b | ForEach-Object { Say "$_" } }
            return
        }
        $old = State-Get 'from' "${kind}:$($o.Name)@$dir"; if (-not $old) { $old = State-From-Old "${kind}:$($o.Name)" $dir }; $now = Item-Hash $kind $dst
        if (-not $o.Force -and $old -ne $now) {
            if (-not $old) { Die "${kind}:$($o.Name) 不是這台用 kit new --from 帶進來的，不知道有沒有人改過。先 kit diff 看清楚，確定要蓋掉再加 --force" }
            Die "${kind}:$($o.Name) 在 $(Split-Path -Leaf $dir) 被改過（跟上次帶進來的不一樣）。先 kit diff 看差在哪；要保留別人的修改就手動合併，確定要蓋掉再加 --force"
        }
        if ($same) { Say '一樣，沒有要更新的'; return }
        $dst = Put-Item $kind $o.Name $f $dir
    } finally { Remove-Item -LiteralPath $tmp -Recurse -Force -ErrorAction SilentlyContinue }
    State-Set 'from' "${kind}:$($o.Name)@$dir" (Item-Hash $kind $dst)
    Say "已更新 $(Rel-Path $dir $dst)（在 $(Split-Path -Leaf $dir)）。記得刪掉暫存的資料夾：$($o.From)"
}

# ---------- check ----------
$script:Problems = $null
$script:CheckCi = $false
$script:Quiet2 = $false
$script:ProblemTag = 'kit check'
function Problem([string]$msg) { $script:Problems.Add($msg); if (-not $script:Quiet2) { [Console]::Error.WriteLine("$($script:ProblemTag): $msg") } }
function Is-Binary([string]$f) { $b = [IO.File]::ReadAllBytes($f); [Array]::IndexOf($b, [byte]0) -ge 0 }
function Private-Words($extra) { # the private word lists of this machine, the sources and the folders in $extra
    $files = @(Join-Path $KitConf 'private-words.txt')
    if (Test-Path -LiteralPath $Machine) { $files += @(foreach ($d in Src-Dirs) { Join-Path $d 'private-words.txt' }) }
    foreach ($d in @($extra | Where-Object { $_ })) { $files += @(Join-Path $d 'private-words.txt') }
    Uniq @(foreach ($f in $files) { if (Test-Path -LiteralPath $f -PathType Leaf) { foreach ($l in (Read-Text $f) -split "`n") { ($l -replace '#.*$', '').Trim() } } })
}
function Has-Word([string]$text, $words) { foreach ($w in $words) { if ($text.IndexOf($w, [StringComparison]::OrdinalIgnoreCase) -ge 0) { return $true } }; $false }
function Check-Dirs($dirs, [bool]$loud = $true) { # print problems; $true when there are none
    $script:Problems = New-Object System.Collections.Generic.List[string]
    if ($loud) { $script:Quiet2 = $false }
    $dirs = @($dirs)
    # every item name, from the folders checked and the configured sources
    $all = @($dirs); if (Test-Path -LiteralPath $Machine) { $all += @(Src-Dirs) }
    $where = [ordered]@{}; $seenDir = @{}
    foreach ($d in $all) {
        if (-not (Test-Path -LiteralPath $d -PathType Container) -or $seenDir.ContainsKey($d)) { continue }; $seenDir[$d] = 1
        $items = @(foreach ($n in Names-In (Join-Path $d 'rules') '*.md') { "rule:$n" }
                   foreach ($n in Names-In (Join-Path $d 'skills') '' -Dirs) { "skill:$n" }
                   foreach ($n in Names-In (Join-Path $d 'mcp') '*.yaml') { "mcp:$n" }
                   foreach ($n in Names-In (Join-Path $d 'agents') '*.md') { "agent:$n" }
                   foreach ($n in Plugin-Names $d) { "plugin:$n" })
        foreach ($i in $items) { if (-not $where.Contains($i)) { $where[$i] = New-Object System.Collections.Generic.List[string] }; $where[$i].Add($d) }
    }
    foreach ($k in $where.Keys) { if ($where[$k].Count -gt 1) { Problem "名字重複：$k 在 $($where[$k] -join ' ')" } }
    $pw = @(Private-Words)
    foreach ($d0 in $dirs) {
        if (-not (Test-Path -LiteralPath $d0 -PathType Container)) { Problem "找不到資料夾 $d0"; continue }
        $d = Full-Path $d0
        $kitYaml = Join-Path $d 'kit.yaml'
        # format of each item
        $heads = @(foreach ($n in Names-In (Join-Path $d 'skills') '' -Dirs) { ,@("skills/$n/SKILL.md", $n) }) + @(foreach ($n in Names-In (Join-Path $d 'agents') '*.md') { ,@("agents/$n.md", $n) })
        foreach ($h in $heads) {
            $rel = $h[0]; $n = $h[1]; $f = Join-Path $d $rel
            if (-not (Valid-Name $n)) { Problem "${rel}: 名字只能用小寫英文、數字和 -" }
            $first = ((Read-Text $f) -split "`n")[0].TrimEnd("`r")
            $fm = $null
            if ($first -eq '---') { try { $fm = Yaml-Lines $f -Frontmatter } catch { $fm = $null } }
            if ($null -eq $fm) { Problem "${rel}: 開頭要有 --- 包起來的 name、description"; continue }
            if (@(YGet-From $fm 'name')[0] -ne $n) { Problem "${rel}: name 要寫 $n" }
            if (-not @(YGet-From $fm 'description')[0]) { Problem "${rel}: 少了 description" }
            if ($rel.StartsWith('agents/')) {
                foreach ($k in 'rule', 'skill', 'mcp', 'plugin') {      # the keys: rules, skills, mcp, plugins
                    $key = if ($k -eq 'mcp') { 'mcp' } else { "${k}s" }
                    foreach ($r in @(YGet-From $fm $key)) { if ($r -and -not $where.Contains("${k}:$r")) { Problem "${rel}: 找不到 ${k}:$r" } }
                }
            }
        }
        foreach ($n in Plugin-Names $d) { if (-not (Valid-Name $n)) { Problem "plugins/${n}: 名字只能用小寫英文、數字和 -" } }
        foreach ($n in Names-In (Join-Path $d 'rules') '*.md') {
            if (-not (Valid-Name $n)) { Problem "rules/${n}.md: 名字只能用小寫英文、數字和 -" }
            $ri = Get-Item -LiteralPath (Join-Path $d "rules/$n.md")   # (a link: said below; on Windows its own Length is 0)
            if (-not (Is-Link $ri) -and $ri.Length -eq 0) { Problem "rules/${n}.md: 是空的" }
        }
        foreach ($n in Names-In (Join-Path $d 'mcp') '*.yaml') {
            $rel = "mcp/$n.yaml"; $f = Join-Path $d $rel
            if (-not (Valid-Name $n)) { Problem "${rel}: 名字只能用小寫英文、數字和 -" }
            $cmd = @(YGet $f 'command')
            switch -CaseSensitive (Mcp-Type $f) {
                'stdio' { if ($cmd.Count -eq 0 -or -not $cmd[0]) { Problem "${rel}: 少了 command" } }
                { $_ -eq 'http' -or $_ -eq 'sse' } {
                    $u = @(YGet $f 'url'); if ($u.Count -eq 0 -or -not $u[0]) { Problem "${rel}: 少了 url" }
                    if ($cmd.Count -gt 0 -and $cmd[0]) { Problem "${rel}: 有 type: http 或 sse（網址的 MCP）就不要 command" }
                }
                default { Problem "${rel}: type 只能是 stdio、http 或 sse" }
            }
            # a secret written in the source (the value is never printed): it goes in an environment variable
            foreach ($x in @(Mcp-Lines (Mcp-Info $f) 'X')) { $q = $x.Split("`t"); Problem "${rel}: $($q[0]) 看起來是密碼或 token，不能寫在來源裡：改成 `${$($q[1])}，值放在每台電腦自己的環境變數" }
            $mh = @(YGet $kitYaml 'allowed_hosts') + @(YGet $kitYaml 'content_hosts')
            if (Test-Path -LiteralPath $Machine) { foreach ($sd in Src-Dirs) { $mh += @(YGet (Join-Path $sd 'kit.yaml') 'allowed_hosts') + @(YGet (Join-Path $sd 'kit.yaml') 'content_hosts') } }
            $mh = @($mh | Where-Object { $_ } | ForEach-Object { $_.ToLowerInvariant() })
            foreach ($v in @($cmd) + @(YGet $f 'args')) {
                if ($v -match '^(git\+|github:|git@)') { Problem "${rel}: MCP 只能從公司允許的套件來源裝，不能用 $v 這種寫法" }
                elseif ($v.Contains('://')) {   # a package index etc.: only a host the sources list (allowed_hosts or content_hosts)
                    $h = (($v.Substring($v.IndexOf('://') + 3) -replace '^[^@/]*@', '') -replace '[:/?#].*$', '').ToLowerInvariant()
                    if ($mh -notcontains $h) { Problem "${rel}: MCP 只能從公司允許的套件來源裝：$h 不在 allowed_hosts 或 content_hosts" }
                }
            }
        }
        if (Test-Path -LiteralPath $kitYaml -PathType Leaf) {
            if (@('pr', 'direct') -cnotcontains (Push-Mode $d)) { Problem 'kit.yaml: push 只能是 pr 或 direct' }
            foreach ($k in 'rule', 'skill', 'mcp', 'plugin') {
                foreach ($r in @(YGet $kitYaml "required.${k}s") + @(YGet $kitYaml "recommended.${k}s")) {
                    if (-not $r -or $where.Contains("${k}:$r")) { continue }
                    if ($script:CheckCi -and @(YGet $kitYaml 'include').Count -gt 0) { Warn "kit.yaml: ${k}:$r 不在這個 repo（應該在 include 的來源）" } else { Problem "kit.yaml: 找不到 ${k}:$r" }
                }
            }
        }
        # files: no git inside, no links, text only
        $entries = @(Walk-Tree $d)
        $textFiles = New-Object System.Collections.Generic.List[object]
        foreach ($e in $entries) {
            $rel = Rel-Path $d $e.FullName
            if ($e.Name -eq '.git') { if ($rel -ne '.git') { Problem "${rel}: 裡面不能有別的 git repo" }; continue }
            if (Is-Link $e) { Problem "${rel}: 不能放捷徑（symlink）"; continue }
            if ($e.PSIsContainer) { continue }
            if ($e.Name -eq '.gitmodules') { Problem "${rel}: 不能用 git submodule" }
            if ($e.Length -gt 0 -and (Is-Binary $e.FullName)) { Problem "${rel}: 只能放文字檔"; continue }
            $textFiles.Add(@($rel, $e.FullName))
        }
        # private words: not in a source its kit.yaml calls private (private: true: never made public; export-self still checks)
        $pwHere = @(if (@(YGet $kitYaml 'private') -contains 'true') { } else { $pw })
        # URLs only to content_hosts (when the sources list them)
        $hosts = @(YGet $kitYaml 'content_hosts'); if (Test-Path -LiteralPath $Machine) { foreach ($sd in Src-Dirs) { $hosts += @(YGet (Join-Path $sd 'kit.yaml') 'content_hosts') } }
        $hosts = @(Uniq @($hosts | Where-Object { $_ } | ForEach-Object { $_.ToLowerInvariant() }))
        foreach ($tf in $textFiles) {
            $lines = (Read-Text $tf[1]) -split "`n"
            for ($i = 0; $i -lt $lines.Count; $i++) {
                if ($hosts.Count -gt 0) {
                    foreach ($m in [regex]::Matches($lines[$i], '(https?|ssh|git)://[^\]\[ "<>()`'']+|git@[A-Za-z0-9.-]+:')) {
                        $h = Url-Host $m.Value
                        if ($hosts -notcontains $h) { Problem "$($tf[0]):$($i + 1): 網址 $h 不在 content_hosts" }
                    }
                }
                if ($pwHere.Count -gt 0 -and (Split-Path -Leaf $tf[1]) -ne 'private-words.txt' -and (Has-Word $lines[$i] $pwHere)) { Problem "$($tf[0]):$($i + 1): 有不該公開的字" }
            }
        }
        if ($pwHere.Count -gt 0) { foreach ($e in $entries) { $rel = Rel-Path $d $e.FullName; if (Has-Word $rel $pwHere) { Problem "${rel}: 檔名有不該公開的字" } } }
        # --ci: commit author emails
        if ($script:CheckCi -and (Test-Path -LiteralPath (Join-Path $d '.git'))) {
            $doms = @(YGet $kitYaml 'author_domains')
            if ($doms.Count -gt 0) {
                $range = if ($env:KIT_CI_BASE) { "$($env:KIT_CI_BASE)..HEAD" } else { '-1' }
                foreach ($l in @(Git-Q -C $d log '--format=%h %ae' $range)) {
                    $parts = "$l".Split(' '); if ($parts.Count -lt 2) { continue }
                    $dom = $parts[1].Substring($parts[1].LastIndexOf('@') + 1)
                    if ($doms -notcontains $dom.ToLowerInvariant() -and $doms -notcontains $dom) { Problem "commit $($parts[0]): 作者 email 不是公司網域" }
                }
            }
        }
    }
    $script:Problems.Count -eq 0
}
function Cmd-Check($rest) {
    $dirs = @()
    foreach ($a in @($rest | Where-Object { $_ })) {
        if ($a -eq '--ci') { $script:CheckCi = $true }
        elseif ("$a".StartsWith('-')) { Die "不認得 $a" }
        else { $dirs += (Canon-Dir $a) }
    }
    if ($dirs.Count -eq 0) {
        if ((Test-Path -LiteralPath 'kit.yaml' -PathType Leaf) -or $script:CheckCi) { $dirs = @(Canon-Dir (Get-Location).ProviderPath) }
        else { Need-Init; $dirs = @(Src-Dirs) }
    }
    if (Check-Dirs $dirs) { Say "kit check：沒問題（$($dirs.Count) 個來源）" }
    else { [Console]::Error.WriteLine("kit check：$($script:Problems.Count) 個問題"); exit 1 }
}
function Cmd-CiTemplate($rest) { # print (or write to FILE, no BOM) the Gitea Actions workflow that runs kit check --ci on pull requests
    $to = @(@($rest) | Where-Object { $_ })
    foreach ($f in @((Join-Path $KitLib 'templates/gitea-kit-check.yaml'), (Join-Path (Split-Path -Parent $KitLib) 'templates/gitea-kit-check.yaml'))) {
        if (-not (Test-Path -LiteralPath $f -PathType Leaf)) { continue }
        if ($to.Count -gt 0) {
            $p = $to[0]; $dir = Split-Path -Parent $p; if ($dir) { Ensure-Dir $dir }
            Write-Text $p (Read-Text $f); Say "已寫到 $p"
        } else { [Console]::Out.Write((Read-Text $f)) }
        return
    }
    Die '找不到範本 gitea-kit-check.yaml（請重跑 windows\install.ps1）'
}

# ---------- export-self: a clean copy of kit's own source, for a company git server ----------
function Kit-Repo { # the clone kit was installed from, else the repo this kit runs from
    $rp = Join-Path $KitLib '.repo'
    if (Test-Path -LiteralPath $rp -PathType Leaf) {
        $d = (Read-Text $rp).Trim()
        if ($d -and (Test-Path -LiteralPath (Join-Path $d 'unix/kit') -PathType Leaf) -and (Test-Path -LiteralPath (Join-Path $d 'windows/kit.ps1') -PathType Leaf)) { return $d }
    }
    $d = $KitLib
    while ($d) {
        if ((Test-Path -LiteralPath (Join-Path $d 'unix/kit') -PathType Leaf) -and (Test-Path -LiteralPath (Join-Path $d 'windows/kit.ps1') -PathType Leaf)) { return $d }
        $p = Split-Path -Parent $d
        if (-not $p -or $p -eq $d) { break }
        $d = $p
    }
    $null
}
function Export-Skip([string]$rel) { # files that stay out of the export (README goes along: it is the manual; the scan below still checks it)
    if ("/$rel".Contains('/.github/')) { return $true }
    $b = ($rel -split '/')[-1]
    ($b -match '^(CHANGELOG|LICENSE|LICENCE)') -or $b -eq 'private-words.txt'
}
function Install-Md { # INSTALL.md of the export (no URLs; the same text as unix/kit writes)
    $t = @'
# 安裝 kit

先把公司的 agentkit repo clone 下來（網址問管理這個 repo 的人），再照你的系統做。
第一次用（特別是 Windows）：照 docs/company.md 從頭做一次，從安裝到第一次送出修改都有。

## Windows

在 clone 的資料夾裡打：

    powershell -NoProfile -ExecutionPolicy Bypass -File windows\install.ps1

不用管理員權限。開新的終端機後，在 cmd 和 PowerShell 都能打 `kit`。

## Linux / Mac

需要 bash、awk、git。Mac 還沒有 git 的話，先打 `xcode-select --install`。
在 clone 的資料夾裡打：

    sh unix/install.sh

開新的終端機後就能打 `kit`。

## 裝好以後

    kit init <團隊來源的網址>
    kit help

每個指令的用法看 README.md，各版改了什麼看 docs/changes.md。
'@
    ($t -replace "`r`n", "`n") + "`n"
}
function Mask-Path([string]$rel, $words) { # each part of the path with a word in it shown as <不公開>
    (@(foreach ($p in $rel.Split('/')) { if (Has-Word $p $words) { '<不公開>' } else { $p } })) -join '/'
}
function Cmd-ExportSelf($rest) {
    $out = ''; $ver = ''
    $a = @($rest | Where-Object { $null -ne $_ })
    for ($i = 0; $i -lt $a.Count; $i++) {
        $x = [string]$a[$i]
        if ($x -eq '--version') { if ($i + 1 -ge $a.Count -or -not $a[$i + 1]) { Die '--version 後面要接版本，例：0.2.0+gitea.1' }; $i++; $ver = [string]$a[$i] }
        elseif ($x.StartsWith('-')) { Die "不認得 $x" }
        elseif ($out) { Die "多了一個參數：$x" }
        else { $out = $x }
    }
    if (-not $out) { Die '用法：kit export-self <資料夾> [--version <版本>]' }
    if ($ver -and $ver -notmatch '^[A-Za-z0-9.+_-]+$') { Die "版本只能用英文、數字和 . + - _：$ver" }
    $repo = Kit-Repo
    if (-not $repo) { Die '找不到 kit 的原始碼（有 unix/kit 和 windows/kit.ps1 的 git clone）' }
    [void](Git-Safe -C $repo rev-parse --git-dir)
    if ($LASTEXITCODE -ne 0) { Die "$repo 不是 git repo" }
    if (Test-Path -LiteralPath $out) {
        $e = Get-Item -LiteralPath $out -Force
        if (-not $e.PSIsContainer -or (Is-Link $e) -or @(Get-ChildItem -LiteralPath $out -Force).Count -gt 0) { Die "$out 已經存在而且不是空的；請給一個新的資料夾" }
    }
    Ensure-Dir $out
    $out = Full-Path $out
    $dirty = @(Git-Safe -C $repo status --porcelain --untracked-files=no | Where-Object { $_ })
    if ($dirty.Count -gt 0) { Warn "$repo 有還沒 commit 的改動，匯出的是資料夾裡現在的檔案" }

    $script:Problems = New-Object System.Collections.Generic.List[string]
    $script:Quiet2 = $false; $script:ProblemTag = 'kit export-self'
    # only files git tracks (the index), taken from the working folder
    $raw = (@(Git-Safe -C $repo -c core.quotepath=off ls-files -s -z) -join "`n")
    if ($LASTEXITCODE -ne 0) { Remove-Item -LiteralPath $out -Recurse -Force; Die "沒辦法讀 $repo 的檔案清單" }
    foreach ($line in $raw.Split([char]0)) {
        if (-not $line) { continue }
        $tab = $line.IndexOf("`t"); if ($tab -lt 0) { continue }
        $mode = $line.Substring(0, $line.IndexOf(' ')); $rel = $line.Substring($tab + 1)
        if (Export-Skip $rel) { continue }
        if ($mode -eq '120000') { Problem "${rel}: 不能放捷徑（symlink）"; continue }
        if ($mode -eq '160000') { Problem "${rel}: 不能用 git submodule"; continue }
        $src = Join-Path $repo $rel
        if (-not (Test-Path -LiteralPath $src -PathType Leaf) -or (Is-Link (Get-Item -LiteralPath $src -Force))) { Warn "$rel 在 git 裡有、資料夾裡沒有，跳過"; continue }
        $dst = Join-Path $out $rel
        Ensure-Dir (Split-Path -Parent $dst)
        [IO.File]::Copy($src, $dst, $true)
        if ($mode -eq '100755' -and -not $script:OnWindows) { & chmod 755 $dst }
    }
    Write-Text (Join-Path $out 'INSTALL.md') (Install-Md)
    if ($ver) { Write-Text (Join-Path $out 'VERSION') "$ver`n" }

    # nothing that points back to GitHub or names private things; text files only
    $gh = @(('github' + '.com'), ('github' + 'usercontent'), ('noreply' + '.github'))   # split so the export does not flag itself
    $pw = @(Private-Words @($repo))
    $files = [string[]]@(Walk-Tree $out -Caches | Where-Object { -not $_.PSIsContainer } | ForEach-Object { Rel-Path $out $_.FullName })
    [Array]::Sort($files, [StringComparer]::Ordinal)
    $bad = '\.(exe|dll|so|dylib|msi|bin|jar|class|pyc|o|a|lib|zip|gz|tgz|7z|rar)$'
    foreach ($rel in $files) {
        $f = Join-Path $out $rel
        if ($rel -match $bad) { Problem "${rel}: 不能放執行檔或壓縮檔"; continue }
        if ((Get-Item -LiteralPath $f -Force).Length -gt 0 -and (Is-Binary $f)) { Problem "${rel}: 只能放文字檔"; continue }
        $lines = (Read-Text $f) -split "`n"
        for ($i = 0; $i -lt $lines.Count; $i++) {
            if (Has-Word $lines[$i] $gh) { Problem "${rel}:$($i + 1): 有 GitHub 的字" }
        }
        if ($pw.Count -gt 0) { for ($i = 0; $i -lt $lines.Count; $i++) { if (Has-Word $lines[$i] $pw) { Problem "${rel}:$($i + 1): 有不該公開的字" } } }
    }
    foreach ($rel in $files) { if (Has-Word $rel $gh) { Problem "$(Mask-Path $rel $gh): 檔名有 GitHub 的字" } }
    if ($pw.Count -gt 0) { foreach ($rel in $files) { if (Has-Word $rel $pw) { Problem "$(Mask-Path $rel $pw): 檔名有不該公開的字" } } }
    $script:ProblemTag = 'kit check'
    if ($script:Problems.Count -gt 0) {
        Remove-Item -LiteralPath $out -Recurse -Force
        Die "匯出失敗：$($script:Problems.Count) 個問題，已刪掉 ${out}。在 kit 的 repo 改好再匯出一次"
    }
    if (-not $ver) { $vf = Join-Path $out 'VERSION'; if (Test-Path -LiteralPath $vf) { $ver = (Read-Text $vf).Trim() } }
    if (-not $ver) { $ver = '（沒有 VERSION）' }
    Say "kit：已匯出 $($files.Count) 個檔案到 ${out}（版本 ${ver}）"
    Say '下一步（在公司）：在 Gitea 的 agentkit repo clone 裡，刪掉 .git 以外的舊檔案，'
    Say "  放進這個資料夾的內容後 commit，訊息只寫：kit ${ver}"
}

# ---------- push: send your changes in a source to Gitea as a pull request ----------
function Git-Q { # git, stderr dropped, output as strings; $LASTEXITCODE is git's
    $old = $ErrorActionPreference; $ErrorActionPreference = 'Continue'
    try { & git @args 2>$null | ForEach-Object { "$_" } } finally { $ErrorActionPreference = $old }
}
function Url-Path([string]$u) { # owner/repo of a git URL or folder (last two parts, no .git)
    $p = (($u -replace '^[a-z+]+://[^/]*/', '') -replace '^[^/\\]*@[^:/\\]*:', '').Replace('\', '/').TrimEnd('/') -replace '\.git$', ''
    $parts = @($p.Split('/') | Where-Object { $_ })
    if ($parts.Count -ge 2) { "$($parts[$parts.Count - 2])/$($parts[$parts.Count - 1])" } else { $parts[0] }
}
function Push-Items([string]$dir, $files) { # changed item files -> @(verb, kind:name) per item
    $seen = @{}
    foreach ($f in $files) {
        if ($f -match '^rules/([^/]+)\.md$') { $k = 'rule'; $n = $Matches[1]; $p = $f }
        elseif ($f -match '^skills/([^/]+)/') { $k = 'skill'; $n = $Matches[1]; $p = "skills/$n/SKILL.md" }
        elseif ($f -match '^mcp/([^/]+)\.yaml$') { $k = 'mcp'; $n = $Matches[1]; $p = $f }
        elseif ($f -match '^agents/([^/]+)\.md$') { $k = 'agent'; $n = $Matches[1]; $p = $f }
        elseif ($f -match '^plugins/([^/]+)/') { $k = 'plugin'; $n = $Matches[1]; $p = "plugins/$n/.claude-plugin/plugin.json" }
        elseif ($f -ceq 'third_party.lock' -or $f -ceq 'descriptions-zh.txt') { $k = ''; $n = $f; $p = $f }   # (named as they are)
        else { continue }
        $i = if ($k) { "${k}:$n" } else { $n }
        if ($seen.ContainsKey($i)) { continue }; $seen[$i] = 1
        [void](Git-Q -C $dir cat-file -e "HEAD:$p")
        $v = if ($LASTEXITCODE -ne 0) { 'add' } elseif (Test-Path -LiteralPath (Join-Path $dir $p)) { 'update' } else { 'remove' }
        , @($v, $i)
    }
}
$script:ItemRe = '^(rules/[^/]+\.md|skills/[^/]+/.+|plugins/[^/]+/.+|mcp/[^/]+\.yaml|agents/[^/]+\.md|third_party\.lock|descriptions-zh\.txt)$'   # the files kit push sends
function Send-Files([string]$dir) { # what kit push would send from DIR: the changed item files, and kit.yaml when all that
    # changed in it is collect_sources (kit collect --allow added an author); nothing else
    $all = @(Changed-Files $dir)
    $files = @($all | Where-Object { $_ -cmatch $ItemRe })
    if ($files.Count -eq 0) { return }
    $files
    if (($all -ccontains 'kit.yaml') -and (Collect-OnlyYaml $dir)) { 'kit.yaml' }
}
function Changed-Files([string]$dir) { # changed files in DIR, exactly as named (a rename: the new and the old name)
    $raw = "$(@(Git-Q -C $dir status --porcelain -z --untracked-files=all) -join "`n")"
    $old = $false
    foreach ($e in $raw.Split([char]0)) {
        if ($old) { $old = $false; if ($e -and -not (Is-Cache $e)) { $e }; continue }
        if ($e.Length -lt 4) { continue }
        if ($e[0] -eq 'R') { $old = $true }
        if (-not (Is-Cache $e.Substring(3))) { $e.Substring(3) }
    }
}
function Git-AddCommit([string]$dir, [string]$msg, $files) { # commit exactly these files (names taken literally, not as patterns)
    $env:GIT_LITERAL_PATHSPECS = '1'
    try {
        # a deletion you already staged (git rm) is in neither the folder nor the index: git add would refuse it, commit takes it
        $add = @($files | Where-Object { (Test-Path -LiteralPath (Join-Path $dir $_)) -or @(Git-Q -C $dir ls-files '--' $_).Count })
        if ($add.Count) { [void](Git-Q -C $dir add -A '--' @add); if ($LASTEXITCODE -ne 0) { return $false } }
        $old = $ErrorActionPreference; $ErrorActionPreference = 'Continue'
        try { $o = @(& git -C $dir commit -q -m $msg '--' @files 2>&1 | ForEach-Object { "$_" }) } finally { $ErrorActionPreference = $old }
        if ($LASTEXITCODE -eq 0) { return $true }
        # git (or a commit hook) said no: say what it said, and put the files back as they were (nothing staged)
        foreach ($l in @($o | Select-Object -First 40)) { Warn "  $l" }
        if ($o.Count -gt 40) { Warn "  …（還有 $($o.Count - 40) 行）" }
        [void](Git-Q -C $dir reset -q '--' @files)
        $false
    } finally { Remove-Item env:GIT_LITERAL_PATHSPECS -ErrorAction SilentlyContinue }
}
function Collect-OnlyYaml([string]$dir) { # kit.yaml differs from the last commit only in collect_sources (kit collect --allow)
    $head = @(Git-Q -C $dir show HEAD:kit.yaml)
    if ($LASTEXITCODE -ne 0) { return $false }
    $strip = {
        param($lines)
        $s = $false
        foreach ($l in $lines) {
            if ($l -match '^collect_sources:') { $s = $true; continue }
            if ($s -and $l -match '^\s*(-\s|#|$)') { continue }
            $s = $false; $l.TrimEnd("`r")
        }
    }
    $now = (Read-Text (Join-Path $dir 'kit.yaml')) -split "`r?`n"
    if ($now.Count -gt 0 -and $now[-1] -eq '') { $now = $now[0..($now.Count - 2)] }
    ((& $strip $head) -join "`n") -ceq ((& $strip $now) -join "`n")
}
function Author-Check([string]$dir) { # with author_domains in kit.yaml, the commit's author and committer must use one
    $doms = @(YGet (Join-Path $dir 'kit.yaml') 'author_domains' | Where-Object { $_ } | ForEach-Object { $_.ToLowerInvariant() })
    if ($doms.Count -eq 0) { return }
    $ids = @(Git-Q -C $dir var GIT_AUTHOR_IDENT) + @(Git-Q -C $dir var GIT_COMMITTER_IDENT)
    $emails = @(foreach ($i in $ids) { if ("$i" -match '<([^>]*)>') { $Matches[1] } })
    if ($emails.Count -eq 0) { Die-C no_git_identity 'git 還不知道你的名字和信箱，什麼都沒送。請打  git config --global user.name "你的名字"  和  git config --global user.email 你的公司信箱' }
    foreach ($e in $emails) {
        if ($doms -notcontains $e.Substring($e.LastIndexOf('@') + 1).ToLowerInvariant()) { Die-C author_not_allowed "git 的作者信箱 $e 不是公司網域（要是 $($doms -join ' ')），什麼都沒送。請打  git config user.email 你的公司信箱（也看看 GIT_AUTHOR_EMAIL、GIT_COMMITTER_EMAIL）" }
    }
}
function Rev-Count([string]$dir, [string]$range) { $n = "$(@(Git-Q -C $dir rev-list --count $range) -join '')"; if ($LASTEXITCODE -ne 0 -or $n -notmatch '^[0-9]+$') { return '1' }; $n }
function Push-Direct($dir, $leaf, $files, $msg, $dry) { # kit.yaml says push: direct: commit on this branch, push to every remote
    $remotes = @(Git-Q -C $dir remote | Where-Object { $_ })
    if ($remotes.Count -eq 0) { Die-C no_remote "$leaf 沒有 remote，不知道要送到哪" }
    $cur = "$(@(Git-Q -C $dir symbolic-ref --short -q HEAD) -join '')"
    if (-not $cur) { Die-C not_on_branch "$leaf 現在不在分支上，什麼都沒送" }
    foreach ($r in $remotes) { Check-PushUrls $dir $r }
    # only the new commit may go out: every remote has this branch already, with nothing unpushed here or new there
    foreach ($r in $remotes) {
        [void](Git-Safe -C $dir fetch -q --no-recurse-submodules $r "+refs/heads/${cur}:refs/remotes/$r/$cur")
        if ($LASTEXITCODE -ne 0) { Warn "沒辦法更新 $r/${cur}（沒網路？），用上次拿到的" }
        [void](Git-Q -C $dir rev-parse -q --verify "refs/remotes/$r/$cur")
        if ($LASTEXITCODE -ne 0) { Die-C out_of_sync "$r 上沒有 ${cur}，什麼都沒送（第一次請自己  git push $r ${cur}）" }
        $n = Rev-Count $dir "refs/remotes/$r/${cur}..HEAD"
        if ($n -ne '0') { Die-C out_of_sync "${cur} 有 ${n} 個 commit 還沒推到 ${r}，什麼都沒送（先自己  git push $r ${cur}）" }
        $n = Rev-Count $dir "HEAD..refs/remotes/$r/$cur"
        if ($n -ne '0') { Die-C out_of_sync "$r 的 ${cur} 有 ${n} 個你這裡沒有的 commit，什麼都沒送（先  git pull $r ${cur}）" }
    }
    Say "要送的檔案（$leaf）："
    foreach ($f in $files) { Say "  $f" }
    Say "kit.yaml 寫 push: direct：直接 commit 到 ${cur}，推到 $($remotes -join ' ')，不開 PR"
    Say "commit：$msg"
    $PJ.branch = $cur; $PJ.remotes = $remotes
    if ($dry) { Say '（--dry-run：沒有 commit，沒有送）'; if ($JsonOut) { Push-Json $false }; return }
    if (-not (Git-AddCommit $dir $msg $files)) { Die-C push_failed 'commit 失敗，什麼都沒送' }
    $fail = $false
    foreach ($r in $remotes) {
        $o = @(Git-Safe -C $dir push -q --no-recurse-submodules $r "HEAD:refs/heads/$cur")
        if ($LASTEXITCODE -eq 0) { Say "已推到 $r" } else { Warn "沒辦法推到 ${r}（落後了要先 git pull？沒網路？），git 說："; Git-Err $o; $fail = $true }
    }
    if ($fail) { Die-C push_failed "commit 已經在本機的 ${cur}，有的 remote 沒推成功（看上面）" }
    if ($JsonOut) { Push-Json $true }
}
function Json-OrNull([string]$s) { if ($s) { Json-S $s } else { 'null' } }
function Push-Json([bool]$sent) { # with --json, what kit push sends (or would), from $PJ, on stdout (unix/kit prints the same)
    $b = { param($v) if ($v) { 'true' } else { 'false' } }
    Out-Json ('{"source": ' + (Json-S (Split-Path -Leaf $PJ.dir)) + ', "dir": ' + (Json-S $PJ.dir) + ', "push": ' + (Json-S $PJ.mode) + ', "dry_run": ' + (& $b $PJ.dry) +
        ', "files": ' + (Json-Arr $PJ.files) + ', "skipped": ' + (Json-Arr $PJ.skipped) + ', "commit": ' + (Json-OrNull $PJ.commit) + ', "branch": ' + (Json-OrNull $PJ.branch) +
        ', "into": ' + (Json-OrNull $PJ.into) + ', "remotes": ' + (Json-Arr $PJ.remotes) + ', "sent": ' + (& $b $sent) + ', "pr_url": ' + (Json-OrNull $PJ.pr) +
        ', "compare_url": ' + (Json-OrNull $PJ.compare) + '}')
}
function Cmd-Push($rest) {
    $to = ''; $dry = $false; $r = @($rest | Where-Object { $_ })
    for ($i = 0; $i -lt $r.Count; $i++) {
        if ($r[$i] -ceq '--to') { if ($i + 1 -ge $r.Count) { Die-C usage '--to 後面要接來源' }; $i++; $to = $r[$i] }
        elseif ($r[$i] -ceq '--dry-run') { $dry = $true }
        elseif ($r[$i] -ceq '--json') { }          # (set before: stdout has only the JSON)
        else { Die-C usage '用法：kit push [--to 來源] [--dry-run] [--json]' }
    }
    $dir = Target-Dir $to
    $leaf = Split-Path -Leaf $dir
    $top = @(Git-Q -C $dir rev-parse --show-toplevel)
    $prefix = @(Git-Q -C $dir rev-parse --show-prefix | Where-Object { $_ })
    if ($top.Count -eq 0 -or $prefix.Count -gt 0) { Die-C not_git "$leaf 不是 git repo（要先 git clone 團隊來源）" }
    $script:PushDir = $dir
    # what --json prints (Push-Json)
    $script:PJ = @{ dir = $dir; mode = (Push-Mode $dir); dry = $dry; files = @(); skipped = @(); commit = ''; branch = ''; into = ''; remotes = @(); pr = ''; compare = '' }

    # what changed: only item files are sent
    $all = @(Changed-Files $dir)
    $files = @($all | Where-Object { $_ -cmatch $ItemRe })
    $other = @($all | Where-Object { $files -cnotcontains $_ })
    if ($files.Count -eq 0) {
        Say "沒有要送的（$leaf 裡沒有改過的 rule、skill、mcp、agent）"
        $PJ.skipped = $other; if ($JsonOut) { Push-Json $false }
        return
    }
    $items = @(Push-Items $dir $files)
    # kit.yaml goes too when all that changed in it is collect_sources (kit collect --allow added an author)
    if (($other -contains 'kit.yaml') -and (Collect-OnlyYaml $dir)) { $files += 'kit.yaml'; $other = @($other | Where-Object { $_ -ne 'kit.yaml' }) }
    if ($other.Count -gt 0) { Warn "這些不是 rule、skill、mcp、agent，不會送：$($other -join ' ')" }
    $PJ.files = $files; $PJ.skipped = $other

    # checks: any problem stops everything
    if (-not (Check-Dirs @($dir))) { Die-C check_failed 'kit check 有問題，什麼都沒送（改好再 kit push）' }
    Author-Check $dir
    $parts = @(foreach ($v in 'add', 'update', 'remove') { $l = @($items | Where-Object { $_[0] -eq $v } | ForEach-Object { $_[1] }); if ($l.Count -gt 0) { "$v $($l -join ', ')" } })
    $msg = "kit: $($parts -join '; ')"; $PJ.commit = $msg
    # kit.yaml push: pr (the default): a branch on origin + a PR; push: direct (your own source): commit here, push to every remote
    $mode = Push-Mode $dir
    if ($mode -ceq 'direct') { Push-Direct $dir $leaf $files $msg $dry; return }
    if ($mode -cne 'pr') { Die-C bad_push_mode "kit.yaml 的 push 只能是 pr 或 direct（現在是 ${mode}）" }
    $origin = "$(@(Git-Q -C $dir remote get-url origin) -join '')"
    if ($LASTEXITCODE -ne 0 -or -not $origin) { Die-C no_origin "$leaf 沒有 origin，不知道要開 PR 到哪，什麼都沒送（團隊來源要有 origin；自己的來源想直接推到它的 remote，在 kit.yaml 加一行  push: direct）" }
    Check-Host $origin; Check-PushUrls $dir 'origin'
    $ownerRepo = Url-Path $origin
    # the Gitea token goes only to the Gitea you named (KIT_GITEA_API), or to origin's host when this source's own
    # kit.yaml lists it in allowed_hosts; anywhere else kit prints the link and you open the PR yourself
    $api = ''; $web = ''; $tokenTo = $false
    if ($env:KIT_GITEA_API) { $api = $env:KIT_GITEA_API.TrimEnd('/'); Check-Host $api; $web = $api -replace '/api/v1$', ''; $tokenTo = $true }
    elseif (Is-Url $origin) {
        $web = "https://$(Url-Host $origin)"; $api = "$web/api/v1"
        $own = @(YGet (Join-Path $dir 'kit.yaml') 'allowed_hosts' | Where-Object { $_ } | ForEach-Object { $_.ToLowerInvariant() })
        if ($own -contains (Url-Host $origin)) { $tokenTo = $true }
    }

    # branch: kit/<names>-YYYYMMDD, -2, -3 ... when taken
    $names = (@($items | ForEach-Object { $_[1].Substring($_[1].IndexOf(':') + 1) }) -join '-')
    if ($names.Length -gt 40) { $names = $names.Substring(0, 40) }
    $base = "kit/$($names.TrimEnd('-'))-$(Get-Date -Format yyyyMMdd)"; $b = $base; $n = 1
    $remote = @(Git-Safe -C $dir ls-remote --heads origin | Where-Object { $_ -match "`trefs/heads/" } | ForEach-Object { $_.Substring($_.IndexOf("`trefs/heads/") + 12) })
    while ($true) {
        [void](Git-Q -C $dir show-ref --verify -q "refs/heads/$b")
        if ($LASTEXITCODE -ne 0 -and $remote -notcontains $b) { break }
        $n++; $b = "$base-$n"
    }
    # where the PR goes: origin's default branch (as this clone knows it, else as origin says)
    $into = "$(@(Git-Q -C $dir symbolic-ref --short -q refs/remotes/origin/HEAD) -join '')" -replace '^origin/', ''
    if (-not $into) { foreach ($l in @(Git-Safe -C $dir ls-remote --symref origin HEAD)) { if ("$l" -match '^ref:\s+refs/heads/(\S+)\s+HEAD$') { $into = $Matches[1]; break } } }
    if (-not $into) { $into = 'main' }

    $compare = if ($web) { "$web/$ownerRepo/compare/$into...$b" } else { '' }
    Say "要送的檔案（$leaf）："
    foreach ($f in $files) { Say "  $f" }
    Say "分支：${b}（PR 到 ${into}）"
    Say "commit：$msg"
    $PJ.branch = $b; $PJ.into = $into; $PJ.remotes = @('origin'); $PJ.compare = $compare
    if ($dry) { Say '（--dry-run：沒有 commit，沒有送）'; if ($JsonOut) { Push-Json $false }; return }

    # the branch starts from origin's base, so unpushed local commits are never sent
    $orig = "$(@(Git-Q -C $dir symbolic-ref --short -q HEAD) -join '')"
    if (-not $orig) { $orig = "$(@(Git-Q -C $dir rev-parse HEAD) -join '')" }
    [void](Git-Safe -C $dir fetch -q --no-recurse-submodules origin "+refs/heads/${into}:refs/remotes/origin/$into")
    if ($LASTEXITCODE -ne 0) { Warn "沒辦法更新 origin/${into}（沒網路？）" }
    [void](Git-Q -C $dir rev-parse -q --verify "refs/remotes/origin/$into")
    if ($LASTEXITCODE -ne 0) { Die-C push_failed "找不到 origin 的 ${into} 分支（沒網路？還是 origin 的主分支不叫 ${into}？），什麼都沒送" }
    $start = "refs/remotes/origin/$into"
    [void](Git-Q -C $dir checkout -q --no-track -b $b $start)
    if ($LASTEXITCODE -ne 0) { Die-C push_failed "沒辦法開分支 ${b}（你改的檔案跟 origin/$into 有衝突？），什麼都沒送" }
    $ok = Git-AddCommit $dir $msg $files
    if (-not $ok) { [void](Git-Q -C $dir checkout -q $orig); [void](Git-Q -C $dir branch -q -D $b); Die-C push_failed 'commit 失敗，什麼都沒送' }
    [void](Git-Q -C $dir checkout -q $orig)
    if ($LASTEXITCODE -ne 0) { Warn "沒辦法切回 ${orig}，你現在在 $b" }
    $o = @(Git-Safe -C $dir push -q --no-recurse-submodules origin "refs/heads/${b}:refs/heads/$b")
    if ($LASTEXITCODE -ne 0) { Warn "沒辦法 push 分支 ${b}，git 說："; Git-Err $o; Die-C push_failed "commit 留在本機的 ${b}（沒網路？沒權限？）" }
    Say "已送出分支 ${b}。改的檔案已從這裡移到那個分支，PR 合併後打 git pull 就會回來；想先看可以  git checkout $b"

    # pull request
    $tok = ''; $tf = Join-Path $KitConf 'gitea-token'
    if ($env:KIT_GITEA_TOKEN) { $tok = $env:KIT_GITEA_TOKEN }
    elseif (Test-Path -LiteralPath $tf -PathType Leaf) {
        if (-not $script:OnWindows) { $m = "$(& ls -l $tf)"; if ($m.Length -lt 10 -or $m.Substring(4, 6) -ne '------') { Warn "$tf 的權限太開放了，請打  chmod 600 $tf" } }
        $tok = (Read-Text $tf) -replace '\s', ''
    }
    if ($tok -and $api -and -not $tokenTo) {
        Say "kit.yaml 的 allowed_hosts 沒有列 $(Url-Host $origin)，kit 不把 Gitea token 送過去；PR 請自己開（或設 KIT_GITEA_API）"
    } elseif ($tok -and $api) {
        $body = "由 kit push 送出：`n" + ((@($items | ForEach-Object { "- $($_[0]) $($_[1])" })) -join "`n")
        $json = '{"title":' + (Json-Str $msg) + ',"head":' + (Json-Str $b) + ',"base":' + (Json-Str $into) + ',"body":' + (Json-Str $body) + '}'
        $code = ''
        try {
            try { [Net.ServicePointManager]::SecurityProtocol = [Net.ServicePointManager]::SecurityProtocol -bor [Net.SecurityProtocolType]::Tls12 } catch { }
            $resp = Invoke-RestMethod -Method Post -Uri "$api/repos/$ownerRepo/pulls" -Headers @{ Authorization = "token $tok" } `
                -ContentType 'application/json; charset=utf-8' -Body ($Utf8.GetBytes($json)) -TimeoutSec 30 -UseBasicParsing
            $pr = ''; if ($resp -and ($resp.PSObject.Properties.Name -contains 'html_url')) { $pr = [string]$resp.html_url }
            $PJ.pr = $pr
        } catch { try { $code = [string][int]$_.Exception.Response.StatusCode } catch { } }
        if ($PJ.pr) { Say "已開 PR：$($PJ.pr)" } else { Warn "沒辦法自動開 PR（Gitea 回 $(if ($code) { $code } else { '沒回應' })）" }
    } elseif (-not $tok) {
        Say "沒有 Gitea token（KIT_GITEA_TOKEN 或 ${tf}），PR 請自己開"
    }
    if (-not $PJ.pr) { if ($compare) { Say "開 PR：$compare" } else { Say "請到 Gitea 用分支 $b 開 PR" } }
    if ($JsonOut) { Push-Json $true }
}

# ---------- collect / outdated: other people's skills, from their own repos ----------
# third_party.lock: name<TAB>url<TAB>path<TAB>ref<TAB>commit<TAB>license<TAB>date
# (date: when it was collected; skip: a plugin's --skip, "-" for none; upstream date: the commit's own date, YYYY-MM-DD,
# "-" when not known. Lines written before kit 0.9.0 end after date or skip.)
$script:LockHead = '# third_party.lock - written by kit collect; name url path ref commit license date [skip] [upstream-date]'
function Commit-Day([string]$repo, [string]$sha) { $x = "$(Git-Q -C $repo log -1 --format=%cd --date=short $sha)".Trim(); if ($x) { $x } else { '-' } }   # its date (YYYY-MM-DD)
function Collect-Dates([string]$dir) { # kit collect --dates: the upstream date of the lines of DIR's third_party.lock that
    # have none (collected before kit 0.9.0), asked from each author's repo: only that commit, without its files
    Check-Maintainer $dir
    $lf = Join-Path $dir 'third_party.lock'
    if (-not (Test-Path -LiteralPath $lf -PathType Leaf)) { Say "$(Split-Path -Leaf $dir) 沒有 third_party.lock（還沒用 kit collect 收過東西）"; return }
    $tmp = New-TempDir 'kit-dates.'; $got = 0; $miss = 0
    try {
        foreach ($line in @((Read-Text $lf) -split "`n")) {
            $line = $line.TrimEnd("`r"); if (-not $line -or $line.StartsWith('#')) { continue }
            $f = $line.Split("`t"); if ($f.Count -gt 8 -and $f[8] -and $f[8] -cne '-') { continue }
            $n = $f[0]; $url = if ($f.Count -gt 1) { $f[1] } else { '' }; $sha = if ($f.Count -gt 4) { $f[4] } else { '' }
            $d = ''; $ok = Collect-Allowed $url $dir
            if ($ok) {   # (as kit push checks hosts; a host not allowed: asked nothing)
                $script:PushDir = $dir; $script:DieThrow = $true; $script:WarnOff = $true
                try { Check-Host $url } catch { $ok = $false } finally { $script:PushDir = $null; $script:DieThrow = $false; $script:WarnOff = $false }
            }
            if ($ok) {
                $r = Join-Path $tmp 'r'; Remove-Tree $r
                [void](Git-Q init -q $r)
                if ($LASTEXITCODE -eq 0) {
                    [void](Git-Safe -C $r -c protocol.file.allow=always fetch -q --depth 1 --filter=blob:none --no-tags $url $sha)
                    if ($LASTEXITCODE -eq 0) { $d = "$(Git-Q -C $r log -1 --format=%cd --date=short FETCH_HEAD)".Trim() }
                }
            }
            if ($d) {
                $nf = [Collections.Generic.List[string]]$f; while ($nf.Count -lt 8) { $nf.Add('-') }; if ($nf.Count -gt 8) { $nf[8] = $d } else { $nf.Add($d) }
                Lock-Set $dir ($nf -join "`t"); Say "  ${n}：$d"; $got++
            } else { Warn "${n}：問不到 $(Url-Id $url) 的 $($sha.Substring(0, [Math]::Min(12, $sha.Length)))（不在 collect_sources、連不到，或那個 commit 不在了），日期留空"; $miss++ }
        }
    } finally { Remove-Item -LiteralPath $tmp -Recurse -Force -ErrorAction SilentlyContinue }
    Say "kit：補了 $got 個日期$(if ($miss -ne 0) { "，$miss 個問不到" })"
}
function Url-Id([string]$u) { # host/path of a git URL, without scheme, user, .git or trailing /
    ((($u -replace '^[a-z+]+://', '') -replace '^[^@/]*@', '') -replace '^([^/:]+):', '$1/').TrimEnd('/') -replace '\.git$', ''
}
function Collect-Allowed([string]$url, [string]$dir) {
    $id = Url-Id $url
    $dirs = @($dir); if (Test-Path -LiteralPath $Machine) { $dirs += @(Src-Dirs) }
    foreach ($d in $dirs) {
        foreach ($e in @(YGet (Join-Path $d 'kit.yaml') 'collect_sources')) {
            if (-not $e) { continue }
            $e = Url-Id $e
            if ($id -eq $e -or $id.StartsWith("$e/")) { return $true }
        }
    }
    $false
}
function Is-Maintainer([string]$dir) { # kit.yaml lists no maintainers, or you are one
    $m = @(YGet (Join-Path $dir 'kit.yaml') 'maintainers' | Where-Object { $_ })
    if ($m.Count -eq 0) { return $true }
    $me = "$(Git-Q -C $dir config user.email)"
    $who = @($me, ($me -replace '@.*$', ''), $env:USERNAME, $env:USER) | Where-Object { $_ }
    foreach ($w in $who) { if ($m -contains $w) { return $true } }
    $false
}
function Check-Maintainer([string]$dir) {
    if (Is-Maintainer $dir) { return }
    Die-C not_maintainer '只有維護者能用 collect／outdated（kit.yaml 的 maintainers）'
}
function License-Kind([string]$f) {
    $t = Read-Text $f
    if ($t -match '(?i)Apache License') { 'Apache-2.0' }
    elseif ($t -match '(?i)MIT License|Permission is hereby granted, free of charge') { 'MIT' }
    elseif ($t -match '(?i)Mozilla Public License') { 'MPL-2.0' }
    elseif ($t -match '(?i)GNU (AFFERO|LESSER)? *GENERAL PUBLIC LICENSE') { 'GPL' }
    elseif ($t -match '(?i)Redistribution and use in source and binary forms') { 'BSD' }
    elseif ($t -match '(?i)CC0|Creative Commons') { 'CC' }
    else { 'unknown' }
}
function Lock-Rows([string]$dir) {
    $f = Join-Path $dir 'third_party.lock'
    if (-not (Test-Path -LiteralPath $f)) { return @() }
    @((Read-Text $f) -split "`n" | ForEach-Object { $_.TrimEnd("`r") } | Where-Object { $_ -and -not $_.StartsWith('#') })
}
function Lock-Get([string]$dir, [string]$name) { foreach ($r in Lock-Rows $dir) { if ($r.Split("`t")[0] -eq $name) { return $r } }; $null }
function Lock-Set([string]$dir, [string]$line) {
    $n = $line.Split("`t")[0]
    $rows = [string[]]@(@(Lock-Rows $dir | Where-Object { $_.Split("`t")[0] -ne $n }) + @($line))
    [Array]::Sort($rows, [StringComparer]::Ordinal)
    Write-Text (Join-Path $dir 'third_party.lock') ($LockHead + "`n" + ($rows -join "`n") + "`n")
}
function Skill-Dirs([string]$repo) { # the folders that hold a SKILL.md, relative ("." = the top); not inside dot folders or node_modules
    $out = @()
    foreach ($e in @(Walk-Tree $repo)) {
        if ($e.PSIsContainer -or $e.Name -cne 'SKILL.md') { continue }
        $rel = Rel-Path $repo $e.FullName
        if ("/$rel" -match '/(\.|node_modules/)') { continue }
        $d = $rel -replace '/?SKILL\.md$', ''
        $out += $(if ($d) { $d } else { '.' })
    }
    [string[]]$a = @($out); [Array]::Sort($a, [StringComparer]::Ordinal); $a
}
function Collect-License([string]$src, [string]$repo) { # the skill's own LICENSE, else the repo's ($null: none)
    foreach ($d in @($src, $repo)) {
        $l = @(Get-ChildItem -LiteralPath $d -File -Force | Where-Object { $_.Name -cmatch '^(LICENSE|LICENCE|COPYING)' } | Sort-Object Name | Select-Object -First 1 | ForEach-Object { $_.FullName })[0]
        if ($l) { return $l }
    }
    $null
}
function Collect-Scan([string]$src, [string]$outDir) { # what collect takes (text files, no links, no dot folders); copies into OUTDIR when given
    $scripts = @(); $skipped = 0
    foreach ($e in @(Walk-Tree $src)) {
        $rel = Rel-Path $src $e.FullName
        if ("/$rel" -match '/(\.|node_modules(/|$))') { continue }   # .github/, .claude-plugin/ ...: for other tools, not the skill
        if (Is-Link $e) { $skipped++; if ($outDir) { Warn "跳過捷徑 $rel" }; continue }
        if ($e.PSIsContainer) { continue }
        if ($e.Length -gt 0 -and (Is-Binary $e.FullName)) { $skipped++; if ($outDir) { Warn "跳過非文字檔 $rel" }; continue }
        if ($outDir) { $t = Join-Path $outDir $rel; Ensure-Dir (Split-Path -Parent $t); Copy-Item -LiteralPath $e.FullName -Destination $t }
        if ($rel -match '\.(sh|py|js|mjs|cjs|ts|ps1|rb|pl|bat|cmd)$') { $scripts += $rel }
    }
    [string[]]$s = @($scripts); [Array]::Sort($s, [StringComparer]::Ordinal)
    @{ scripts = ($s -join ' '); skipped = $skipped }
}
function Yaml-ListAdd([string]$f, [string]$k, [string]$v) { # VALUE goes into the list KEY ([a, b] on its line, or "- x" lines under it); no KEY: a new line KEY: [VALUE]
    $text = if (Test-Path -LiteralPath $f) { Read-Text $f } else { '' }
    $nl = if ($text -match "`r`n") { "`r`n" } else { "`n" }
    $lines = [System.Collections.Generic.List[string]]@($text -split "`r?`n")
    if ($lines.Count -gt 0 -and $lines[$lines.Count - 1] -eq '') { $lines.RemoveAt($lines.Count - 1) }
    $at = -1; for ($i = 0; $i -lt $lines.Count; $i++) { if ($lines[$i].StartsWith("${k}:")) { $at = $i; break } }
    $bad = "看不懂 $f 的 ${k}，請自己把 $v 加進去"
    if ($at -lt 0) { $lines.Add("${k}: [$v]") }
    else {
        $rest = $lines[$at].Substring($k.Length + 1)
        if ($rest -match '^\s*\[') {
            $a = $lines[$at].IndexOf('['); $b = $lines[$at].IndexOf(']')
            if ($b -lt 0) { Die $bad }
            $inner = $lines[$at].Substring($a + 1, $b - $a - 1)
            $lines[$at] = $lines[$at].Substring(0, $a + 1) + $(if ($inner -match '^\s*$') { $v } else { "$inner, $v" }) + $lines[$at].Substring($b)
        } elseif ($rest -match '^\s*(#.*)?$') {
            $ind = '  '; $last = $at
            for ($i = $at + 1; $i -lt $lines.Count; $i++) {
                if ($lines[$i] -match '^(\s*)-\s') { $ind = $Matches[1]; $last = $i }
                elseif ($lines[$i] -match '^\s*(#.*)?$') { continue }
                else { break }
            }
            $lines.Insert($last + 1, "$ind- $v")
        } else { Die $bad }
    }
    Write-Text $f (($lines -join $nl) + $nl)
    if (@(YGet $f $k) -notcontains $v) { Die "加進 $f 的 $k 沒成功，請自己把 $v 加進去" }
}
# A download is kept $CollectKeep minutes (since last used) under $KitConf/cache/collect, by its commit (as unix/kit)
$script:CollectKeep = 60
function Remote-Sha([string]$url, [string]$ref) { # the commit the remote has for REF (a branch, or a tag's commit), or HEAD
    if (-not $ref) { foreach ($l in @(Git-Safe ls-remote $url HEAD)) { $p = "$l".Split("`t"); if ($p.Count -ge 2 -and $p[1] -eq 'HEAD') { return $p[0] } }; return '' }
    $b = ''; $t = ''; $pe = ''
    foreach ($l in @(Git-Safe ls-remote $url "refs/heads/$ref" "refs/tags/$ref" "refs/tags/$ref^{}")) {
        $p = "$l".Split("`t"); if ($p.Count -lt 2) { continue }
        if ($p[1] -eq "refs/heads/$ref") { $b = $p[0] } elseif ($p[1] -eq "refs/tags/$ref^{}") { $pe = $p[0] } elseif ($p[1] -eq "refs/tags/$ref") { $t = $p[0] }
    }
    if ($b) { $b } elseif ($pe) { $pe } else { $t }
}
function Collect-Cached([string]$url, [string]$ref) { # the kept download of what the remote has now (refreshed), or ''
    $c = Join-Path $KitConf 'cache/collect'
    if (-not (Test-Path -LiteralPath $c -PathType Container)) { return '' }
    $old = (Get-Date).AddMinutes(-$CollectKeep)
    foreach ($x in @(Get-ChildItem -LiteralPath $c -Force -ErrorAction SilentlyContinue)) { if ($x.LastWriteTime -lt $old) { Remove-Tree $x.FullName } }
    $sha = Remote-Sha $url $ref; if (-not $sha) { return '' }
    $k = Join-Path $c $sha; $r = Join-Path $k 'repo'
    if (-not (Test-Path -LiteralPath $r -PathType Container) -or "$(Git-Q -C $r rev-parse -q --verify HEAD)".Trim() -ne $sha) { return '' }
    try { (Get-Item -LiteralPath $k -Force).LastWriteTime = Get-Date } catch { }
    Full-Path $r
}
function Collect-Keep([string]$repo) { # REPO kept for next time (moved there; its new place), else REPO itself
    $sha = "$(Git-Q -C $repo rev-parse -q --verify HEAD)".Trim(); if (-not $sha) { return $repo }
    $c = Join-Path $KitConf 'cache/collect'; $k = Join-Path $c $sha; $n = "$k.$PID"
    try {
        Ensure-Dir $c; foreach ($x in @($k, $n)) { if (Test-Path -LiteralPath $x) { Remove-Tree $x } }
        Ensure-Dir $n; Move-Item -LiteralPath $repo -Destination (Join-Path $n 'repo') -ErrorAction Stop; Move-Item -LiteralPath $n -Destination $k -ErrorAction Stop
        Join-Path $k 'repo'
    } catch { if (Test-Path -LiteralPath $repo) { $repo } else { Join-Path $n 'repo' } }
}
function Web-Repo([string]$u) { # a repo page's address (GitHub /tree/<ref>/<folder>, /blob/…; GitLab /-/tree/…; Gitea /src/branch/<ref>/…) -> @(repo URL, ref, folder), or $null
    $u = $u -replace '[?#].*$', ''
    if ($u -match '^(https?://[^/]+/[^/]+/[^/]+?)(?:/-)?/(?:tree|blob)/([^/]+)/?(.*)$' -or $u -match '^(https?://[^/]+/[^/]+/[^/]+?)/src/(?:branch|tag|commit)/([^/]+)/?(.*)$') {
        return @($Matches[1], $Matches[2], (($Matches[3] -replace '/?SKILL\.md$', '').TrimEnd('/')))
    }
    $null
}
function Cmd-Collect($rest) {
    $arg = ''; $path = ''; $name = ''; $ref = ''; $to = ''; $force = $false; $allow = $false; $look = $false; $skip = ''; $dates = $false
    $r = @($rest | Where-Object { $_ })
    for ($i = 0; $i -lt $r.Count; $i++) {
        switch -CaseSensitive ($r[$i]) {
            '--path' { if ($i + 1 -ge $r.Count) { Die '--path 後面要接 repo 裡的資料夾' }; $i++; $path = $r[$i] }
            '--name' { if ($i + 1 -ge $r.Count) { Die '--name 後面要接名字' }; $i++; $name = $r[$i] }
            '--ref' { if ($i + 1 -ge $r.Count) { Die '--ref 後面要接分支或 tag' }; $i++; $ref = $r[$i] }
            '--to' { if ($i + 1 -ge $r.Count) { Die '--to 後面要接來源' }; $i++; $to = $r[$i] }
            '--force' { $force = $true }
            '--allow' { $allow = $true }
            '--look' { $look = $true }
            '--dates' { $dates = $true }
            '--skip' {
                $sm = '--skip 後面要接外掛裡不要的檔案或資料夾（相對路徑）'
                if ($i + 1 -ge $r.Count) { Die $sm }; $i++; $v = [string]$r[$i]
                if (-not $v -or $v.StartsWith('/') -or $v.Contains('..') -or $v.Contains(',')) { Die $sm }
                if ($v.EndsWith('/')) { $v = $v.Substring(0, $v.Length - 1) }; $skip = $skip + $(if ($skip) { ',' }) + $v
            }
            default { if ($r[$i].StartsWith('-')) { Die-C usage "不認得 $($r[$i])" }; if ($arg) { Die-C usage "多了一個參數：$($r[$i])" }; $arg = $r[$i] }
        }
    }
    if ($dates) { if ($arg) { Die-C usage '用法：kit collect --dates [--to 來源]' }; Collect-Dates (Target-Dir $to); return }
    if (-not $arg) { Die-C usage '用法：kit collect <原作者的 repo 網址> [--path repo 裡的資料夾] [--name 名字] [--ref 分支或 tag] [--allow]，或 kit collect <名字>（再收一次）' }
    $dir = Target-Dir $to
    Check-Maintainer $dir
    if (Is-Url $arg) {
        $url = $arg; $w = Web-Repo $url   # a page's address, as copied from the browser: the repo, its branch and folder
        if ($w) { $url = $w[0]; if (-not $ref) { $ref = $w[1] }; if (-not $path) { $path = $w[2] } }
    }
    else {
        $line = Lock-Get $dir $arg; if (-not $line) { Die "$(Split-Path -Leaf $dir) 的 third_party.lock 裡沒有 ${arg}（第一次收要給網址）" }
        $f = $line.Split("`t"); $name = $arg; $url = $f[1]
        if (-not $path) { $path = $f[2] }
        if (-not $ref -and $f[3] -ne '-') { $ref = $f[3] }
        if (-not $skip -and $f.Count -gt 7 -and $f[7] -ne '-') { $skip = $f[7] }
    }
    if ($path -eq '.') { $path = '' }
    # collect_sources: who may be collected from. --allow adds this author to it, only in your own source (push: direct);
    # a team source's list is the maintainers' to change. --look only looks: it says whether the author is on the list.
    $ok = Collect-Allowed $url $dir
    $real = "$(Git-Q ls-remote --get-url $url)".Trim()
    $moved = $real -and $real -ne $url
    if ($moved -and -not (Collect-Allowed $real $dir)) {
        if (-not $look) { Die-C not_allowed "git 設定把 $url 改到 ${real}，不在 collect_sources" }
        $ok = $false
    }
    $own = (Push-Mode $dir) -eq 'direct'
    # --look downloads only what kit collect could take: a host in allowed_hosts (the target source's own list, else
    # every source's), and an author on collect_sources or one your own source can add (--allow)
    $savePush = $script:PushDir; $script:PushDir = $dir; Check-Host $url; $script:PushDir = $savePush
    if (-not $ok -and $look) {
        if ($moved) { Die-C not_allowed "git 設定把 $url 改到 ${real}，不在 collect_sources，不下載" }
        if (-not $own) { Die-C not_allowed "$(Url-Id $url) 不在 collect_sources（$(Split-Path -Leaf $dir)/kit.yaml），不下載；這是團隊的來源，要請維護者把它加進 kit.yaml 的 collect_sources" }
    }
    $add = $false
    if (-not $ok -and -not $look) {
        if (-not $allow) {
            if ($own) { Die "$(Url-Id $url) 不在 collect_sources（$(Split-Path -Leaf $dir)/kit.yaml），不能收；確定要收就加 --allow，一起加進清單" }
            Die "$(Url-Id $url) 不在 collect_sources（$(Split-Path -Leaf $dir)/kit.yaml），不能收"
        }
        if (-not $own) { Die "--allow 只能用在你自己的來源（kit.yaml 寫 push: direct 的）；團隊來源請維護者把 $(Url-Id $url) 加進 kit.yaml 的 collect_sources" }
        if ($moved) { Die "git 設定把 $url 改到 ${real}：--allow 不幫這種網址加清單" }
        $add = $true
    }
    $path = $path.Replace('\', '/').Trim('/')
    if ("/$path/" -match '/\.\.?/') { Die '--path 不能有 .. 或 .' }

    $tmp = New-TempDir 'kit-collect.'
    try {
        $repo = Collect-Cached $url $ref
        if (-not $repo) {
            $repo = Join-Path $tmp 'repo'
            if (-not $look) { Say "從 $(Url-Id $url) 下載$(if ($ref) { "（$ref）" })…" }
            $ga = @('clone', '-q', '--depth', '1', '--no-recurse-submodules'); if ($ref) { $ga += @('--branch', $ref) }
            $out = Git-Safe @($ga + @($url, $repo))
            if ($LASTEXITCODE -ne 0) { foreach ($l in @($out)) { Warn "  $l" }; Die-C download_failed "沒辦法下載 $url" }
            $repo = Collect-Keep $repo
        }
        $sha = "$(& git -C $repo rev-parse HEAD)".Trim(); $ud = Commit-Day $repo $sha
        $repo = Full-Path $repo
        # a plugin (.claude-plugin/plugin.json at the top, or in --path): the whole plugin, not its skills one by one
        if (Test-Path -LiteralPath (Join-Path $(if ($path) { Join-Path $repo $path } else { $repo }) '.claude-plugin/plugin.json') -PathType Leaf) { Collect-Plugin; return }
        # which folder: --path, else the top if it has a SKILL.md, else the only folder in the repo that has one
        $found = @(if ($path) { $path } elseif (Test-Path -LiteralPath (Join-Path $repo 'SKILL.md') -PathType Leaf) { '.' } else { Skill-Dirs $repo })
        if ($found.Count -eq 0) { Die-C no_skill "$(Url-Id $url) 裡找不到 SKILL.md" }
        if ($look) { # what kit would collect, as JSON (a screen program shows it before you collect)
            $sk = @()
            foreach ($d in $found) {
                $src = if ($d -eq '.') { $repo } else { Join-Path $repo $d }
                if (-not (Test-Path -LiteralPath (Join-Path $src 'SKILL.md') -PathType Leaf)) { Die-C no_skill "$(Url-Id $url)/$d 裡沒有 SKILL.md" }
                $fm = $null; try { $fm = Yaml-Lines (Join-Path $src 'SKILL.md') -Frontmatter } catch { $fm = @() }
                $n = $name; if (-not $n) { $n = "$(@(YGet-From $fm 'name')[0])" }
                if (-not $n) { $n = if ($d -eq '.') { Split-Path -Leaf (Url-Id $url) } else { Split-Path -Leaf $d } }
                $desc = "$(@(YGet-From $fm 'description')[0])"
                $lic = Collect-License $src $repo; $kind = if ($lic) { License-Kind $lic } else { '' }
                $sc = Collect-Scan $src $null
                $dst = Join-Path (Join-Path $dir 'skills') $n
                $ex = if (Test-Path -LiteralPath $dst) { if (Lock-Get $dir $n) { 'collected' } else { 'own' } } else { '' }
                $sk += ('{"path": ' + (Json-Str $d) + ', "name": ' + (Json-Str $n) + ', "valid": ' + $(if (Valid-Name $n) { 'true' } else { 'false' }) +
                    ', "description": ' + (Json-Str $desc) + ', "license": ' + (Json-Str $kind) + ', "scripts": ' + (Json-Str $sc.scripts) +
                    ', "skipped": ' + $sc.skipped + ', "exists": ' + (Json-Str $ex) + ', "dest": ' + (Json-Str ((Join-Path $dst 'SKILL.md').Replace('\', '/'))) + '}')
            }
            $canAllow = (-not $ok) -and $own -and -not $moved
            [Console]::Out.Write('{"source": ' + (Json-Str (Split-Path -Leaf $dir)) + ', "dir": ' + (Json-Str $dir.Replace('\', '/')) + ', "push": ' + (Json-Str (Push-Mode $dir)) +
                ', "url": ' + (Json-Str $url) + ', "ref": ' + (Json-Str $ref) + ', "id": ' + (Json-Str (Url-Id $url)) + ', "commit": ' + (Json-Str $sha) +
                ', "allowed": ' + $(if ($ok) { 'true' } else { 'false' }) + ', "can_allow": ' + $(if ($canAllow) { 'true' } else { 'false' }) +
                ', "skills": [' + "`n  " + ($sk -join ",`n  ") + "`n]}`n")
            return
        }
        if ($found.Count -gt 1) { Die ("$(Url-Id $url) 裡有好幾個 skill，用 --path 選一個：`n" + (($found | ForEach-Object { "  $_" }) -join "`n")) }
        $path = if ($found[0] -eq '.') { '' } else { $found[0] }
        $src = if ($path) { Join-Path $repo $path } else { $repo }
        if (Test-Path -LiteralPath $src -PathType Container) { $src = Full-Path $src }
        if (-not ($src + [IO.Path]::DirectorySeparatorChar).StartsWith($repo + [IO.Path]::DirectorySeparatorChar) -and $src -ne $repo) { Die '--path 要在 repo 裡面' }
        if (-not (Test-Path -LiteralPath (Join-Path $src 'SKILL.md') -PathType Leaf)) { Die "$(Url-Id $url)$(if ($path) { "/$path" }) 裡沒有 SKILL.md（用 --path 指出 skill 的資料夾）" }
        if (-not $name) { try { $name = @(YGet-From (Yaml-Lines (Join-Path $src 'SKILL.md') -Frontmatter) 'name')[0] } catch { $name = '' } }
        if (-not $name) { $name = if ($path) { Split-Path -Leaf $src } else { Split-Path -Leaf (Url-Id $url) } }
        if (-not (Valid-Name $name)) { Die "名字 $name 不行（只能小寫英文、數字和 -），用 --name 給一個" }
        $dst = Join-Path (Join-Path $dir 'skills') $name
        if ((Test-Path -LiteralPath $dst) -and -not (Lock-Get $dir $name) -and -not $force) { Die "$(Split-Path -Leaf $dir) 已經有 skill:${name}，而且不是 collect 收的（要整份換掉加 --force，或用 --name 換名字）" }
        $lic = Collect-License $src $repo
        if (-not $lic) { Die "$(Url-Id $url) 沒有 LICENSE，不知道能不能用，不收" }
        $kind = License-Kind $lic
        $outDir = Join-Path $tmp 'out'; Ensure-Dir $outDir
        $sc = Collect-Scan $src $outDir
        $licName = Split-Path -Leaf $lic
        if (-not (Test-Path -LiteralPath (Join-Path $outDir $licName))) { Copy-Item -LiteralPath $lic -Destination (Join-Path $outDir $licName) }
        if (Test-Path -LiteralPath $dst) { Remove-Item -LiteralPath $dst -Recurse -Force }
        Ensure-Dir (Join-Path $dir 'skills')
        Copy-Item -LiteralPath $outDir -Destination $dst -Recurse
    } finally { Remove-Item -LiteralPath $tmp -Recurse -Force -ErrorAction SilentlyContinue }
    $p2 = if ($path) { $path } else { '.' }; $r2 = if ($ref) { $ref } else { '-' }
    Lock-Set $dir ((@($name, $url, $p2, $r2, $sha, $kind, (Get-Date -Format 'yyyy-MM-dd'), '-', $ud)) -join "`t")
    if ($add) { Yaml-ListAdd (Join-Path $dir 'kit.yaml') 'collect_sources' (Url-Id $url); Say "已把 $(Url-Id $url) 加進 $(Split-Path -Leaf $dir)/kit.yaml 的 collect_sources" }
    Say "已收 skill:$name ← $(Url-Id $url)$(if ($path) { "/$path" }) @ $($sha.Substring(0, 12))（授權 $kind）"
    if ($kind -eq 'unknown') { Warn "認不出授權種類，請自己看 skills/$name/$licName" }
    if ($kind -eq 'GPL') { Warn 'GPL 類授權：改了再發布要公開原始碼，請確認可以用' }
    if ($sc.scripts) { Warn "這個 skill 有會執行的檔案，送出前請看過： $($sc.scripts)" }
    $script:Quiet2 = $true
    if (-not (Check-Dirs @($dir) $false)) { Warn 'kit check 有問題，送出前請先打  kit check  看看' }
    if ($own) { Say "下一步：用 git diff 看收進來的檔案；沒問題就  kit push  送出，要用它就  kit add skill $name" }
    else { Say '下一步：kit diff 看不到第三方的差異，請用 git diff 看；沒問題就  kit push  開 PR' }
}
$script:PluginParts = @('.claude-plugin', '.codex-plugin', 'skills', 'commands', 'agents', 'hooks', '.mcp.json', 'package.json')
function Collect-Plugin { # (Cmd-Collect's, with its variables) the plugin in $repo/$path -> $dir/plugins/<name>, as unix/kit's
    # collect_plugin: only what the tools load (the manifests, skills, commands, agents, hooks, MCP, package.json and the
    # extension folders its pi/omp key names), text only; --skip leaves out more (and takes it out of plugin.json); the
    # lock remembers --skip
    $src = Full-Path $(if ($path) { Join-Path $repo $path } else { $repo })
    if (-not ($src + [IO.Path]::DirectorySeparatorChar).StartsWith($repo + [IO.Path]::DirectorySeparatorChar) -and $src -ne $repo) { Die '--path 要在 repo 裡面' }
    $pj = Join-Path $src '.claude-plugin/plugin.json'
    $n = $name; if (-not $n) { try { $n = Npm-Unq "$(Json-Get $pj 'name')" } catch { $n = '' } }
    $desc = ''; try { $desc = Ctx-Unjs (Npm-Unq "$(Json-Get $pj 'description')") } catch { }
    $lic = Collect-License $src $repo; $kind = if ($lic) { License-Kind $lic } else { '' }
    $skips = @(if ($skip) { $skip.Split(',') })
    $parts = New-Object System.Collections.Generic.List[string]; foreach ($e in $PluginParts) { $parts.Add($e) }
    foreach ($x in 'pi', 'omp') {                # the extension folders package.json names (./pi-extension/index.js -> pi-extension)
        $ex = $null; try { $ex = Json-Get (Join-Path $src 'package.json') "$x.extensions" } catch { }
        foreach ($l in @("$ex" -split "`n")) { $m = [regex]::Match($l, '^ *"\./([^/"]*)'); if ($m.Success -and -not $parts.Contains($m.Groups[1].Value)) { $parts.Add($m.Groups[1].Value) } }
    }
    $outDir = Join-Path $tmp 'out'; Ensure-Dir $outDir
    $scripts = New-Object System.Collections.Generic.List[string]; $skipped = 0
    foreach ($e in $parts) {
        $s = Join-Path $src $e
        if (-not (Test-Path -LiteralPath $s)) { continue }
        if ($skips -ccontains $e) { continue }
        $it = Get-Item -LiteralPath $s -Force
        if ($it.PSIsContainer -and -not (Is-Link $it)) {
            $sc = Collect-Scan $s $(if ($look) { '' } else { Join-Path $outDir $e })
            foreach ($x in @("$($sc.scripts)" -split ' ' | Where-Object { $_ })) { $scripts.Add("$e/$x") }; $skipped += $sc.skipped
        } elseif (-not $it.PSIsContainer -and -not (Is-Link $it) -and ($it.Length -eq 0 -or -not (Is-Binary $s))) {
            if (-not $look) { Copy-Item -LiteralPath $s -Destination (Join-Path $outDir $e) }
        } else { $skipped++ }
    }
    $ops = New-Object System.Collections.Generic.List[object]; $pjo = Join-Path $outDir '.claude-plugin/plugin.json'
    foreach ($x in $skips) {                         # --skip: out, and out of plugin.json's hooks
        $sx = Join-Path $outDir $x; if (Test-Path -LiteralPath $sx -PathType Container) { Remove-Tree $sx } elseif (Test-Path -LiteralPath $sx) { Remove-Item -LiteralPath $sx -Force }   # (Remove-Tree: folders only)
        $keep = @($scripts | Where-Object { $_ -cne $x -and -not $_.StartsWith("$x/", [StringComparison]::Ordinal) }); $scripts.Clear(); foreach ($k in $keep) { $scripts.Add($k) }
        if (-not $look -and (Test-Path -LiteralPath $pjo -PathType Leaf)) {
            $ops.Add(@('rmstr', 'hooks', "./$x"))      # and a key whose value is a file in it ("types": "./x/..")
            foreach ($m in [regex]::Matches((Read-Text $pjo), '"([A-Za-z]+)"[ \t\f\v\r]*:[ \t\f\v\r]*"\./[^"\n]*"')) {
                $v = "$(Json-Get $pjo $m.Groups[1].Value)"
                if ($v -ceq "`"./$x`"" -or $v.StartsWith("`"./$x/", [StringComparison]::Ordinal)) { $ops.Add(@('del', $m.Groups[1].Value)) }
            }
        }
    }
    $dst = Join-Path (Join-Path $dir 'plugins') $n
    $exists = if (Test-Path -LiteralPath $dst) { if (Lock-Get $dir $n) { 'collected' } else { 'own' } } else { '' }
    if ($look) {
        $canAllow = (-not $ok) -and $own -and -not $moved
        [Console]::Out.Write('{"source": ' + (Json-Str (Split-Path -Leaf $dir)) + ', "dir": ' + (Json-Str $dir.Replace('\', '/')) + ', "push": ' + (Json-Str (Push-Mode $dir)) +
            ', "url": ' + (Json-Str $url) + ', "ref": ' + (Json-Str $ref) + ', "id": ' + (Json-Str (Url-Id $url)) + ', "commit": ' + (Json-Str $sha) +
            ', "allowed": ' + $(if ($ok) { 'true' } else { 'false' }) + ', "can_allow": ' + $(if ($canAllow) { 'true' } else { 'false' }) +
            ', "skills": [' + "`n  " + '{"kind": "plugin", "path": ' + (Json-Str $(if ($path) { $path } else { '.' })) + ', "name": ' + (Json-Str $n) +
            ', "valid": ' + $(if (Valid-Name $n) { 'true' } else { 'false' }) + ', "description": ' + (Json-Str $desc) + ', "license": ' + (Json-Str $kind) +
            ', "scripts": ' + (Json-Str ($scripts -join ' ')) + ', "skipped": ' + $skipped + ', "exists": ' + (Json-Str $exists) +
            ', "dest": ' + (Json-Str ((Join-Path $dst '.claude-plugin/plugin.json').Replace('\', '/'))) + "}`n]}`n")
        return
    }
    if (-not (Valid-Name $n)) { Die "名字 $n 不行（只能小寫英文、數字和 -），用 --name 給一個" }
    if ((Test-Path -LiteralPath $dst) -and -not (Lock-Get $dir $n) -and -not $force) { Die "$(Split-Path -Leaf $dir) 已經有 plugin:${n}，而且不是 collect 收的（要整份換掉加 --force，或用 --name 換名字）" }
    if (Test-Path -LiteralPath (Join-Path (Join-Path $dir 'skills') $n)) { Die "$(Split-Path -Leaf $dir) 已經有同名的 skill:${n}（外掛和 skill 不能同名：先拿掉那個 skill，或用 --name 換名字）" }
    if (-not $lic) { Die "$(Url-Id $url) 沒有 LICENSE，不知道能不能用，不收" }
    $licName = Split-Path -Leaf $lic
    if (-not (Test-Path -LiteralPath (Join-Path $outDir $licName))) { Copy-Item -LiteralPath $lic -Destination (Join-Path $outDir $licName) }
    if ($ops.Count -gt 0) { Json-Edit $pjo $ops.ToArray(); Remove-Item -LiteralPath "$pjo.kit-backup" -Force -ErrorAction SilentlyContinue }   # (a copy: nothing of yours to keep)
    Remove-Item -LiteralPath (Join-Path (Split-Path $pjo) 'marketplace.json') -Force -ErrorAction SilentlyContinue   # the author's own list (where to download it): kit has its own
    Remove-Tree $dst; Ensure-Dir (Join-Path $dir 'plugins')
    Copy-Item -LiteralPath $outDir -Destination $dst -Recurse -Force
    $p2 = if ($path) { $path } else { '.' }; $r2 = if ($ref) { $ref } else { '-' }; $s2 = if ($skip) { $skip } else { '-' }
    Lock-Set $dir ((@($n, $url, $p2, $r2, $sha, $kind, (Get-Date -Format 'yyyy-MM-dd'), $s2, $ud)) -join "`t")
    if ($add) { Yaml-ListAdd (Join-Path $dir 'kit.yaml') 'collect_sources' (Url-Id $url); Say "已把 $(Url-Id $url) 加進 $(Split-Path -Leaf $dir)/kit.yaml 的 collect_sources" }
    Say "已收外掛 plugin:$n ← $(Url-Id $url)$(if ($path) { "/$path" }) @ $($sha.Substring(0, 12))（授權 ${kind}$(if ($skip) { "；沒收：$skip" })）"
    if ($kind -eq 'unknown') { Warn "認不出授權種類，請自己看 plugins/$n/$licName" }
    if ($kind -eq 'GPL') { Warn 'GPL 類授權：改了再發布要公開原始碼，請確認可以用' }
    if ($scripts.Count -gt 0) { Warn "這個外掛有會執行的檔案（hook 會在 agent 開始、送出訊息時自動跑），送出前請看過：$($scripts -join ' ')" }
    $script:Quiet2 = $true
    if (-not (Check-Dirs @($dir) $false)) { Warn 'kit check 有問題，送出前請先打  kit check  看看' }
    if ($own) { Say "下一步：用 git diff 看收進來的檔案；沒問題就  kit push  送出，要用它就  kit add plugin $n" }
    else { Say '下一步：kit diff 看不到第三方的差異，請用 git diff 看；沒問題就  kit push  開 PR' }
}
function Remote-ShaOnce([string]$url, [string]$ref) { # Remote-Sha, asked once per URL and REF in this run (ShaSeen: set by the caller)
    $k = "$url`t$ref"; if (-not $script:ShaSeen.ContainsKey($k)) { $script:ShaSeen[$k] = "$(Remote-Sha $url $ref)" }
    $script:ShaSeen[$k]
}
function Same-Tree([string]$tmp, [string]$url, [string]$old, [string]$now, [string]$path) { # PATH (. = the whole repo) and the license
    # files at the top are the same in both commits, i.e. the author changed only other things. Their folders only, no file
    # contents (one shallow --filter=blob:none fetch per URL, into TMP); anything that fails or cannot be told: not the same
    if (-not $tmp) { return $false }
    $g = Join-Path $tmp ([BitConverter]::ToString([Security.Cryptography.SHA1]::Create().ComputeHash([Text.Encoding]::UTF8.GetBytes($url))).Replace('-', '').Substring(0, 16))
    $old0 = $ErrorActionPreference; $ErrorActionPreference = 'Continue'
    try {
        if (-not (Test-Path -LiteralPath $g)) { & git init -q --bare $g 2>&1 | Out-Null; if ($LASTEXITCODE -ne 0) { return $false } }
        & git -C $g cat-file -e "$old^{commit}" 2>&1 | Out-Null; $have = $LASTEXITCODE -eq 0
        if ($have) { & git -C $g cat-file -e "$now^{commit}" 2>&1 | Out-Null; $have = $LASTEXITCODE -eq 0 }
        if (-not $have) { Git-Safe -C $g fetch -q --no-tags --depth=1 --filter=blob:none $url $old $now | Out-Null; if ($LASTEXITCODE -ne 0) { return $false } }
        $p = $path -replace '^\./', ''; if ($p -eq '.') { $p = '' }
        $a = "$(& git -C $g rev-parse -q --verify "${old}:$p" 2>$null)"; if ($LASTEXITCODE -ne 0 -or -not $a) { return $false }
        $b = "$(& git -C $g rev-parse -q --verify "${now}:$p" 2>$null)"; if ($LASTEXITCODE -ne 0 -or $a -ne $b) { return $false }
        $lic = { param($c) (@(& git -C $g ls-tree $c 2>$null) | Where-Object { "$_" -match '\t(licen[cs]e|copying)' }) -join "`n" }
        return ((& $lic $old) -eq (& $lic $now))
    } finally { $ErrorActionPreference = $old0 }
}
function Outdated-Json([string]$one) { # every collected skill (ONE's, else the folder you are in and every source) and what its author has now
    $dirs = if ($one) { @($one) } else {
        $seen = @{}; @(@($(if (Test-Path -LiteralPath 'kit.yaml' -PathType Leaf) { Canon-Dir (Get-Location).ProviderPath }) + $(if (Test-Path -LiteralPath $Machine) { Src-Dirs })) |
            Where-Object { $_ -and -not $seen.ContainsKey($_) } | ForEach-Object { $seen[$_] = 1; $_ }) }
    $rows = New-Object System.Collections.Generic.List[string]
    $tmp = New-TempDir 'kit-outd.'; $script:ShaSeen = @{}
    try {
    foreach ($d in $dirs) {
        if (-not (Test-Path -LiteralPath (Join-Path $d 'third_party.lock')) -or -not (Is-Maintainer $d)) { continue }
        foreach ($row in Lock-Rows $d) {
            $f = $row.Split("`t"); $url = $f[1]; $ref = if ($f[3] -ne '-') { $f[3] } else { '' }; $sha = $f[4]; $now = ''
            if (-not (Collect-Allowed $url $d)) { $st = 'skipped' }
            else { $now = "$(Remote-ShaOnce $url $ref)"; $st = if (-not $now) { 'unreachable' } elseif ($now -eq $sha -or (Same-Tree $tmp $url $sha $now $f[2])) { 'latest' } else { 'new' } }
            $rows.Add("    {`"source`": $(Json-S (Split-Path -Leaf $d)), `"name`": $(Json-S $f[0]), `"url`": $(Json-S $url), `"path`": $(Json-S $f[2]), `"ref`": $(Json-S $ref), `"commit`": $(Json-S $sha), `"now`": $(Json-S $now), `"state`": $(Json-S $st)}")
        }
    }
    } finally { Remove-Tree $tmp }
    $sk = if ($rows.Count) { "`n" + ($rows -join ",`n") + "`n  ]" } else { ']' }
    Out-Json "{`n  `"kit`": $(Json-S $KitVersion),`n  `"api`": $(Json-S $KitApi),`n  `"at`": $([DateTimeOffset]::UtcNow.ToUnixTimeSeconds()),`n  `"skills`": [$sk`n}"
}
$script:OutdatedDiffMax = 200000   # characters of one file's diff that --diff --file gives (the rest: "diff_cut": true)
function Outdated-Diff([string]$name, [string]$to, [string]$file, [bool]$json) { # what the author changed in collected NAME's
    # folder since it was collected: the commits that touched it and its files (+/- lines), or with FILE that file's diff
    # (as unix/kit: a partial clone kept $CollectKeep minutes under $KitConf/cache/outdated)
    $dirs = if ($to) { @(Target-Dir $to) } else {
        $seen = @{}; @(@($(if (Test-Path -LiteralPath 'kit.yaml' -PathType Leaf) { Canon-Dir (Get-Location).ProviderPath }) + $(if (Test-Path -LiteralPath $Machine) { Src-Dirs })) |
            Where-Object { $_ -and -not $seen.ContainsKey($_) } | ForEach-Object { $seen[$_] = 1; $_ }) }
    $d = ''; $f = $null
    foreach ($x in $dirs) {
        if (-not (Test-Path -LiteralPath (Join-Path $x 'third_party.lock'))) { continue }
        foreach ($row in Lock-Rows $x) { $c = $row.Split("`t"); if ($c[0] -eq $name) { $d = $x; $f = $c; break } }
        if ($d) { break }
    }
    if (-not $d) { Die-C 'not_found' "沒有收過 ${name}（來源的 third_party.lock 裡沒有它）" }
    $url = $f[1]; $path = $f[2]; $ref = if ($f[3] -ne '-') { $f[3] } else { '' }; $sha = $f[4]
    if (-not (Collect-Allowed $url $d)) { Die-C 'not_allowed' "$(Url-Id $url) 已經不在 $(Split-Path -Leaf $d) 的 collect_sources" }
    $now = "$(Remote-Sha $url $ref)"; if (-not $now) { Die-C 'unreachable' "連不到 $(Url-Id $url)" }
    $c = Join-Path $KitConf 'cache/outdated'
    $key = [BitConverter]::ToString([Security.Cryptography.SHA1]::Create().ComputeHash([Text.Encoding]::UTF8.GetBytes($url))).Replace('-', '').Substring(0, 16)
    $g = Join-Path $c $key
    if (Test-Path -LiteralPath $c) {
        $old = (Get-Date).AddMinutes(-$CollectKeep)
        foreach ($o in @(Get-ChildItem -LiteralPath $c -Directory -ErrorAction SilentlyContinue)) { if ($o.LastWriteTime -lt $old) { Remove-Tree $o.FullName } }
    }
    $e0 = $ErrorActionPreference; $ErrorActionPreference = 'Continue'
    try {
        if (-not (Test-Path -LiteralPath $g)) {
            Ensure-Dir $c
            & git init -q --bare $g 2>&1 | Out-Null; $ok = $LASTEXITCODE -eq 0
            foreach ($a in @(@('remote', 'add', 'origin', $url), @('config', 'core.repositoryformatversion', '1'), @('config', 'extensions.partialClone', 'origin'),
                             @('config', 'remote.origin.promisor', 'true'), @('config', 'remote.origin.partialclonefilter', 'blob:none'))) {
                if ($ok) { & git -C $g @a 2>&1 | Out-Null; $ok = $LASTEXITCODE -eq 0 } }
            if (-not $ok) { Remove-Tree $g; Die "沒辦法在 $c 開暫存的 repo" }
        }
        (Get-Item -LiteralPath $g).LastWriteTime = Get-Date
        & git -C $g cat-file -e "$sha^{commit}" 2>&1 | Out-Null; $have = $LASTEXITCODE -eq 0
        if ($have) { & git -C $g cat-file -e "$now^{commit}" 2>&1 | Out-Null; $have = $LASTEXITCODE -eq 0 }
        if (-not $have) {
            Git-Safe -C $g fetch -q --no-tags --depth=1 --filter=blob:none origin $sha $now | Out-Null
            if ($LASTEXITCODE -ne 0) { Die-C 'unreachable' "從 $(Url-Id $url) 抓不到這兩個版本" }
            $since = "$(& git -C $g log -1 --format=%ct $sha 2>$null)".Trim()
            if ($since -match '^\d+$') { Git-Safe -C $g fetch -q --no-tags --filter=blob:none "--shallow-since=$([long]$since - 86400)" origin $now | Out-Null }
        }
        $p = $path -replace '^\./', ''; if ($p -eq '.') { $p = '' }
        $rel = @(if ($p) { "--relative=$p" })
        $licOf = { param($cm) (@(& git -C $g ls-tree $cm 2>$null) | Where-Object { "$_" -match '\t(licen[cs]e|copying)' }) -join "`n" }
        $lic = if ((& $licOf $sha) -ne (& $licOf $now)) { 'true' } else { 'false' }
        $dateOf = { param($cm) "$(& git -C $g log -1 --format=%cs $cm 2>$null)".Trim() }
        if ($file) {
            if ("/$file/" -match '/\.\./') { Die '--file 不能有 ..' }
            $pf = if ($p) { "$p/$file" } else { $file }
            $lines = @(& git -C $g -c core.quotePath=false diff --no-renames --no-color @rel $sha $now -- $pf 2>$null)
            $out = if ($lines.Count) { ($lines -join "`n") + "`n" } else { '' }
            $cut = 'false'; if ($out.Length -gt $OutdatedDiffMax) { $out = $out.Substring(0, $OutdatedDiffMax); $cut = 'true' }
            if (-not $json) { [Console]::Out.Write($out); if ($cut -eq 'true') { Say "（太長，只印前 $OutdatedDiffMax 個字元）" }; return }
            Out-Json "{`"kit`": $(Json-S $KitVersion), `"api`": $(Json-S $KitApi), `"name`": $(Json-S $name), `"file`": $(Json-S $file), `"commit`": $(Json-S $sha), `"now`": $(Json-S $now), `"diff`": $(Json-S $out), `"diff_cut`": $cut}"
            return
        }
        $spec = @(if ($p) { '--', $p })
        $cs = @(& git -C $g log --no-merges -n 100 '--format=%H%x09%cs%x09%s' "$sha..$now" @spec 2>$null | ForEach-Object { ,("$_".Split("`t", 3)) } | Where-Object { $_.Count -ge 3 })
        $st = [ordered]@{}; $nm = @{}
        foreach ($l in @(& git -C $g -c core.quotePath=false diff --no-renames --name-status @rel $sha $now 2>$null)) { $q = "$l".Split("`t"); if ($q.Count -ge 2) { $st[$q[1]] = $q[0].Substring(0, 1) } }
        foreach ($l in @(& git -C $g -c core.quotePath=false diff --no-renames --numstat @rel $sha $now 2>$null)) { $q = "$l".Split("`t"); if ($q.Count -ge 3) { $nm[$q[2]] = $q } }
        if (-not $json) {
            Say "${name}：$(& $dateOf $sha) 的版本（$($sha.Substring(0, 12))）→ 原作者 $(& $dateOf $now)（$($now.Substring(0, 12))）"
            foreach ($x in $cs) { Say "  $($x[1])  $($x[0].Substring(0, 7))  $($x[2])" }
            foreach ($k in $st.Keys) { $a = if ($nm[$k]) { $nm[$k][0] } else { '-' }; $r = if ($nm[$k]) { $nm[$k][1] } else { '-' }; Say "  $($st[$k])  +$a -$r  $k" }
            if ($lic -eq 'true') { Say '  原作者的授權檔也改了' }
            if (-not $cs.Count -and -not $st.Count -and $lic -ne 'true') { Say '  這個資料夾沒有改' }
            Say "看一個檔：kit outdated --diff $name --file <檔案>；要收新版：kit collect $name --to $(Split-Path -Leaf $d)"
            return
        }
        $num = { param($v) if ("$v" -match '^\d+$') { "$v" } else { 'null' } }
        $cj = @($cs | ForEach-Object { "`n  {`"commit`": $(Json-S $_[0]), `"date`": $(Json-S $_[1]), `"subject`": $(Json-S $_[2])}" }) -join ','
        $fj = @($st.Keys | ForEach-Object { $q = $nm[$_]; "`n  {`"path`": $(Json-S $_), `"status`": $(Json-S $st[$_]), `"added`": $(& $num $(if ($q) { $q[0] })), `"removed`": $(& $num $(if ($q) { $q[1] }))}" }) -join ','
        Out-Json ("{`"kit`": $(Json-S $KitVersion), `"api`": $(Json-S $KitApi), `"source`": $(Json-S (Split-Path -Leaf $d)), `"name`": $(Json-S $name), `"url`": $(Json-S $url), `"path`": $(Json-S $path), `"ref`": $(Json-S $ref), `"commit`": $(Json-S $sha), `"commit_date`": $(Json-S (& $dateOf $sha)), `"now`": $(Json-S $now), `"now_date`": $(Json-S (& $dateOf $now)), `"license`": $lic,`n `"commits`": [" + $cj + "],`n `"files`": [" + $fj + ']}')
    } finally { $ErrorActionPreference = $e0 }
}
function Cmd-Outdated($rest) {
    $to = ''; $json = $false; $diff = ''; $file = ''; $r = @($rest | Where-Object { $_ })
    for ($i = 0; $i -lt $r.Count; $i++) {
        if ($r[$i] -eq '--to' -and $i + 1 -lt $r.Count) { $i++; $to = $r[$i] } elseif ($r[$i] -eq '--json') { $json = $true }
        elseif ($r[$i] -eq '--diff' -and $i + 1 -lt $r.Count) { $i++; $diff = $r[$i] } elseif ($r[$i] -eq '--file' -and $i + 1 -lt $r.Count) { $i++; $file = $r[$i] }
        else { Die '用法：kit outdated [--to 來源] [--json]，或 kit outdated --diff <名字> [--file <檔案>] [--json]' }
    }
    if ($diff) { if ($json) { $script:JsonOut = $true }; Outdated-Diff $diff $to $file $json; return }
    if ($file) { Die '--file 要跟 --diff 一起用' }
    if ($json) { $one = if ($to) { Target-Dir $to } else { '' }; Outdated-Json $one; return }
    $dir = Target-Dir $to
    Check-Maintainer $dir
    if (-not (Test-Path -LiteralPath (Join-Path $dir 'third_party.lock'))) { Say "$(Split-Path -Leaf $dir) 沒有 third_party.lock（還沒用 kit collect 收過東西）"; return }
    $new = 0; $tmp = New-TempDir 'kit-outd.'; $script:ShaSeen = @{}
    try {
    foreach ($row in Lock-Rows $dir) {
        $f = $row.Split("`t"); $n = $f[0]; $url = $f[1]; $ref = $f[3]; $sha = $f[4]
        if (-not (Collect-Allowed $url $dir)) { Warn "${n}：$(Url-Id $url) 已經不在 collect_sources，不檢查"; continue }
        $now = Remote-ShaOnce $url $(if ($ref -ne '-') { $ref } else { '' })
        if (-not $now) { Warn "${n}：連不到 $(Url-Id $url)" }
        elseif ($now -eq $sha) { Say "  ${n}：最新（$($sha.Substring(0, 12))）" }
        elseif (Same-Tree $tmp $url $sha $now $f[2]) { Say "  ${n}：最新（原作者改的是 repo 裡別的地方，$($now.Substring(0, 12))）" }
        else { Say "  ${n}：有新版本 $($sha.Substring(0, 12)) → $($now.Substring(0, 12))，打  kit collect $n  收新的"; $new++ }
    }
    } finally { Remove-Tree $tmp }
    if ($new -gt 0) { Say "kit：$new 個有新版本" }
}

# ---------- agents: the definitions (agents/<name>.md), for programs that show agents ----------
function Json-Arr($vals) { '[' + ((@($vals | Where-Object { $_ }) | ForEach-Object { Json-S $_ }) -join ', ') + ']' }
function Git-State([string]$dir, [string]$file) { # "new", "changed" or "" (or "no-git")
    [void](Git-Q -C $dir rev-parse --git-dir); if ($LASTEXITCODE -ne 0) { return 'no-git' }
    $st = "$(Git-Q -C $dir status --porcelain --untracked-files=all -- $file | Select-Object -First 1)"
    if (-not $st) { return '' }
    $c = $st.Substring(0, [Math]::Min(2, $st.Length))
    if ($c -eq ('?' + '?') -or $c.StartsWith('A')) { 'new' } else { 'changed' }
}
function Agent-Body([string]$f) { # the lines after the frontmatter
    $lines = (Read-Text $f) -split "`n"; $c = 0; $out = @()
    foreach ($l in $lines) { $l = $l.TrimEnd("`r"); if ($c -ge 2) { $out += $l }; if ($l -eq '---') { $c++ } }
    ($out -join "`n").TrimEnd("`n")
}
# ---------- kit agents --open --json: this machine's open agents, who waits for you and what still runs ----------
# The same as unix/kit's open_json (Herdr's Kit panel: agents.js waitingNow, said.js busyOf). Windows: no background
# shells of Claude Code or Codex (no ps there, as in the panel); Codex's rollout by its folder (nothing tells which files
# a process holds open).
$script:OpenLong = 600000       # LONG_WAIT (ms): waiting this long is hot (red)
function Open-Chars([string]$s) { [regex]::Matches($s, '(?s)[\uD800-\uDBFF][\uDC00-\uDFFF]|.') }   # its characters (code points)
function Open-Squash([string]$s) { ($s -replace '[ \t\r\n\f\v]+', ' ') -replace '^ | $', '' }
function Open-Cut([string]$s, [int]$n) { # said.js cut: one line of at most N characters (N-1 and … when longer)
    $s = Open-Squash $s; $c = Open-Chars $s
    if ($c.Count -le $n) { return $s }
    $s.Substring(0, $c[$n - 1].Index) + '…'
}
function Open-Line([string]$s) { $s = Open-Squash $s; $c = Open-Chars $s; if ($c.Count -le 200) { $s } else { $s.Substring(0, $c[200].Index) } }   # agents.js oneLine
function Open-Asks([string]$line) { # a line that asks you something (said.js asks)
    foreach ($x in ($line -split '[。！!；;\n]+')) {
        if ($x.Contains('？') -or $x.Contains('?')) { return $true }
        $t = $x -replace '^[ \t]+|[ \t]+$', ''
        if ($t -cmatch '跟我說|告訴我|回我|要不要|你決定|你選|請(你)?(確認|決定|選)|嗎$' -and $x -cnotmatch '之後|以後|隨時|有需要|有問題|再(跟我說|告訴我|回我)|(到了|到貨|來了|收到|好了|弄好|裝好|做完|完成)[^，,]{0,4}(跟我說|告訴我|回我)') { return $true }
    }
    $false
}
function Open-Dec([string]$b) { try { [string]('"' + $b + '"' | ConvertFrom-Json) } catch { $b } }   # a JSON string's inside -> its text
function Open-Tail([string]$f, [int]$n) { # the last N bytes of F, as text ('' if unreadable)
    try {
        $fs = New-Object IO.FileStream($f, [IO.FileMode]::Open, [IO.FileAccess]::Read, ([IO.FileShare]::ReadWrite -bor [IO.FileShare]::Delete))
        try { if ($fs.Length -gt $n) { [void]$fs.Seek(-$n, [IO.SeekOrigin]::End) }; (New-Object IO.StreamReader($fs, $Utf8)).ReadToEnd() } finally { $fs.Dispose() }
    } catch { '' }
}
function Open-Head1([string]$f) { try { $r = New-Object IO.StreamReader($f, $Utf8); try { [string]$r.ReadLine() } finally { $r.Dispose() } } catch { '' } }   # its first line
function Open-Mtime([string]$f) { try { [DateTimeOffset]::new([IO.File]::GetLastWriteTimeUtc($f)).ToUnixTimeSeconds() } catch { 0 } }
function Open-Said([string[]]$files) { # what that agent said last (said.js saidOf): the last line of its last words that asks something, else the last one
    $last = ''
    $texts = { param($l, $re) (@([regex]::Matches($l, $re) | ForEach-Object { Open-Dec $_.Groups[1].Value }) -join "`n") }
    foreach ($f in $files) {
        $o = Ctx-Open $f 65536; if (-not $o) { continue }
        try {
            while ($null -ne ($l = $o[0].ReadLine())) {
                if ($l.Contains('"type":"event_msg"') -and $l.Contains('"type":"task_complete"')) { $m = [regex]::Match($l, '"last_agent_message":"((?:[^"\\]|\\.)*)"'); if ($m.Success) { $last = Open-Dec $m.Groups[1].Value }; continue }
                if ($l.Contains('"type":"response_item"')) { if ($l.Contains('"type":"message"') -and $l.Contains('"role":"assistant"')) { $t = & $texts $l '"text":"((?:[^"\\]|\\.)*)"'; if ($t) { $last = $t } }; continue }
                if ($l.Contains('"type":"progress"')) { continue }
                if ($l.Contains('"type":"assistant"') -or ($l.Contains('"type":"message"') -and $l.Contains('"role":"assistant"'))) { $t = & $texts $l '"type":"text","text":"((?:[^"\\]|\\.)*)"'; if ($t) { $last = $t } }
            }
        } finally { $o[0].Dispose() }
    }
    $pick = ''; $ask = ''
    foreach ($l in $last.Split("`n")) {
        $l = (($l -replace '\*\*', '') -replace '`', '') -replace '^[ \t]*[#>*-]+[ \t]*', '' -replace '^[ \t]*[0-9]+[.)][ \t]+', '' -replace '^[ \t\r]+|[ \t\r]+$', ''
        if (-not $l -or $l.StartsWith('|')) { continue }
        $pick = $l; if ($l.Contains('？') -or $l.Contains('?')) { $ask = $l }
    }
    Open-Cut $(if ($ask) { $ask } else { $pick }) 200
}
function Open-Bg([string]$p, [string]$kind) { # the newest background shell that process runs (Claude Code: sh -c of its shell-snapshots; Codex: <shell> -lc)
    if ($OnWindows -or $p -notmatch '^[0-9]+\z') { return '' }
    foreach ($l in @(& ps -A -ww -o 'ppid=,command=' 2>$null)) {
        $c = "$l" -replace '^[ \t]+', ''; $m = [regex]::Match($c, '^([^ \t]*)[ \t]*(.*)$'); if ($m.Groups[1].Value -cne $p) { continue }
        $c = $m.Groups[2].Value
        if ($kind -ceq 'codex') {
            $x = [regex]::Match($c, '(^|[ \t/])(z|ba|da|k|fi)?sh[ \t]+-lc[ \t]+')
            if ($x.Success) { $j = $c.Substring($x.Index + $x.Length) } elseif ($c -cmatch '(^|[ \t/])(sandbox-exec|codex-linux-sandbox)([ \t]|$)') { $j = 'shell' } else { continue }
        } else {
            if ($c -cnotmatch 'shell-snapshots' -or $c -cnotmatch '(^|/)(z|ba)?sh[ \t]+-c[ \t]') { continue }
            $j = 'shell'; $i = $c.IndexOf("eval '", $Ord)
            if ($i -ge 0) { $r = $c.Substring($i + 6); $e = $r.IndexOf("' < /dev/null", $Ord); if ($e -ge 0) { $j = $r.Substring(0, $e).Replace("'`"'`"'", "'") } }
        }
        return (Open-Cut $j 60)
    }
    ''
}
function Open-Iso([string]$t) { # an ISO time (as omp writes it) -> ms, 0 if not one
    if ($t -notmatch '^[0-9]{4}-[0-9]{2}-[0-9]{2}T[0-9]{2}:[0-9]{2}:[0-9]{2}') { return [long]0 }
    try { $d = [DateTime]::ParseExact($t.Substring(0, 19), 'yyyy-MM-ddTHH:mm:ss', [Globalization.CultureInfo]::InvariantCulture, [Globalization.DateTimeStyles]'AssumeUniversal, AdjustToUniversal') } catch { return [long]0 }
    $ms = 0; if ($t.Length -gt 20 -and $t[19] -eq '.') { $f = [regex]::Match($t.Substring(20), '^[0-9]*').Value; $ms = [int](($f + '000').Substring(0, 3)) }
    [DateTimeOffset]::new($d).ToUnixTimeMilliseconds() + $ms
}
function Open-Omp([string]$s) { # @(running sub-agents, its newest background job) (said.js OMP_SH, ompJobs)
    $d = $s -replace '\.jsonl\z', ''; $run = 0; $now = (Unix-Now) * 1000
    if (Test-Path -LiteralPath $d -PathType Container) {
        $since = (Get-Date).AddMinutes(-30)
        foreach ($x in @(Get-ChildItem -LiteralPath $d -File -Filter '*.jsonl' -ErrorAction SilentlyContinue | Where-Object { $_.LastWriteTime -gt $since } | Select-Object -First 20)) {
            $n = $x.BaseName; $md = Join-Path $d "$n.md"
            if (Test-Path -LiteralPath (Join-Path $d "$n.tombstone")) { continue }
            if ((Open-Tail $x.FullName 4096).Contains('"customType":"session_exit"')) { continue }
            if ((Test-Path -LiteralPath $md) -and $x.LastWriteTimeUtc -le (Get-Item -LiteralPath $md).LastWriteTimeUtc) { continue }
            $run++
        }
    }
    $lines = @(try { [IO.File]::ReadAllLines($s, $Utf8) } catch { @() }) | Where-Object { $_ -cmatch '"toolName":"bash","startedAt"|"async":\{"state"|"customType":"async-result"|"op":"wait"|proc://' } | Select-Object -Last 400
    $cmd = @{}; $u = @{}; $lab = @{}; $seq = @{}; $k = 0
    foreach ($l in @($lines)) {
        $recs = New-List object
        if ($l.Contains('"customType":"tool_execution_start"')) {
            $m = [regex]::Match($l, '"toolCallId":"([^"]*)"'); if ($m.Success) { $c = [regex]::Match($l, '"command":"(?:[^"\\]|\\.)*'); if ($c.Success) { $cmd[$m.Groups[1].Value] = $c.Value.Substring(0, [Math]::Min(220, $c.Value.Length)) } }
            continue
        } elseif ($l -cmatch '"async":\{"state":"') {
            $id = [regex]::Match($l, '"toolCallId":"([^"]*)"').Groups[1].Value; $ts = [regex]::Match($l, '"timestamp":"([^"]*)"').Groups[1].Value; $to = [regex]::Match($l, '"timeoutSeconds":([0-9]+)').Groups[1].Value
            $m = [regex]::Match($l, '"async":\{"state":"([a-z]*)","jobId":"([^"]*)","type":"([a-z]*)"')
            if ($m.Success) { $recs.Add(@('start', $m.Groups[2].Value, $m.Groups[1].Value, $m.Groups[3].Value, $ts, $to, [string]$cmd[$id])) }
        } else {
            foreach ($m in [regex]::Matches($l, '"(?:id|jobId)":"([^"]*)","type":"[a-z]*","status":"([a-z]*)"')) { $recs.Add(@('end', $m.Groups[1].Value, $m.Groups[2].Value)) }
            foreach ($m in [regex]::Matches($l, 'proc://([^"/]*)/kill')) { $recs.Add(@('kill', $m.Groups[1].Value)) }
        }
        foreach ($f in $recs) {
            if ($f[0] -ceq 'start' -and $f[1]) {
                $u.Remove($f[1]); if ($f[2] -cne 'running' -or $f[3] -ceq 'task') { continue }
                $t = if ($f[5] -eq '') { 600 } elseif ([long]$f[5] -gt 0) { [long]$f[5] } else { 21600 }
                $at = Open-Iso $f[4]; if (-not $at) { $at = $now }
                $b = ''; $c = [regex]::Match($f[6], '^"[A-Za-z0-9_]+":"')
                if ($c.Success) {
                    $b = ($f[6].Substring($c.Length) -replace '"\z', '') -replace '\\u[0-9a-fA-F]{0,3}\z', ''
                    if (([regex]::Match($b, '\\*\z').Length % 2) -eq 1) { $b = $b.Substring(0, $b.Length - 1) }
                    $b = (Open-Dec $b) -replace '(?s)\n.*', ''
                }
                $b = Open-Cut $b 60; $u[$f[1]] = $at + $t * 1000 + 60000; $lab[$f[1]] = $(if ($b) { $b } else { $f[1] }); $seq[$f[1]] = ++$k
            } elseif (($f[0] -ceq 'end' -and $f[2] -and $f[2] -cne 'running') -or $f[0] -ceq 'kill') { $u.Remove($f[1]) }
        }
    }
    $o = ''; $best = 0
    foreach ($j in @($u.Keys)) { if ($u[$j] -gt $now -and $seq[$j] -gt $best) { $best = $seq[$j]; $o = $lab[$j] } }
    , @($run, $o)
}
function Open-Codex([string]$p, [string]$dir) { # @(its own threads' rollouts, running sub-agents) (said.js CODEX_SH: the rollouts of the last
    # 30 minutes whose parent_thread_id leads to its threads; done: task_complete or turn_aborted after the last task_started, or nothing for 10 minutes)
    $root = Join-Path $CodexDir 'sessions'
    if (-not (Test-Path -LiteralPath $root -PathType Container)) { return , @(@(), 0) }
    $own = New-List
    if (-not $OnWindows -and $p -match '^[0-9]+\z') {
        $ls = if (Test-Path -LiteralPath "/proc/$p/fd") { foreach ($l in @(Get-ChildItem -LiteralPath "/proc/$p/fd" -ErrorAction SilentlyContinue)) { "$(& readlink $l.FullName 2>$null)" } }
            elseif (Get-Command lsof -ErrorAction SilentlyContinue) { foreach ($l in @(& lsof -n -P -b -w -a -p $p -d '^txt,^mem' -Fn 2>$null)) { if ("$l".StartsWith('n')) { "$l".Substring(1) } } }
        $all = [string[]]@($ls | Where-Object { "$_" -match '/sessions/.*/rollout-[^/]*\.jsonl\z' } | Select-Object -Unique); [Array]::Sort($all, [StringComparer]::Ordinal)
        foreach ($x in $all) { if (-not (Open-Head1 $x).Contains('"parent_thread_id"')) { $own.Add($x) } }
    }
    if ($own.Count -eq 0 -and $dir) {
        $want = '"cwd":' + (Json-S $dir)
        foreach ($x in Newest-Files $root 'rollout-*.jsonl') { $h = Open-Head1 $x; if ($h.Contains($want) -and -not $h.Contains('"parent_thread_id"')) { $own.Add($x); break } }
    }
    if ($own.Count -eq 0) { return , @(@(), 0) }
    $ok = @{}; $roots = @{}
    foreach ($x in $own) { $m = [regex]::Match((Open-Head1 $x), '"id":"([^"]*)'); $ok[$m.Groups[1].Value] = 1; $roots[$m.Groups[1].Value] = 1 }
    $now = Unix-Now; $two = (Get-Date).AddDays(-2); $half = (Get-Date).AddMinutes(-30); $subs = New-List object
    $days = @(Get-ChildItem -LiteralPath $root -Directory -ErrorAction SilentlyContinue | ForEach-Object { Get-ChildItem -LiteralPath $_.FullName -Directory -ErrorAction SilentlyContinue } | ForEach-Object { Get-ChildItem -LiteralPath $_.FullName -Directory -ErrorAction SilentlyContinue } | Where-Object { $_.LastWriteTime -gt $two })
    foreach ($x in @($days | ForEach-Object { Get-ChildItem -LiteralPath $_.FullName -Recurse -File -Filter 'rollout-*.jsonl' -ErrorAction SilentlyContinue } | Where-Object { $_.LastWriteTime -gt $half } | Select-Object -First 40)) {
        $h = Open-Head1 $x.FullName; if (-not $h.Contains('"parent_thread_id":"')) { continue }
        $s = 0; $e = 0; $i = 0
        foreach ($l in (Open-Tail $x.FullName 16384).Split("`n")) { $i++; if ($l.Contains('"type":"task_started"')) { $s = $i }; if ($l -cmatch '"type":"task_complete"|"type":"turn_aborted"') { $e = $i } }
        $mt = Open-Mtime $x.FullName
        $subs.Add(@([regex]::Match($h, '"id":"([^"]*)').Groups[1].Value, [regex]::Match($h, '"parent_thread_id":"([^"]*)').Groups[1].Value, ($e -gt $s -or ($s -eq 0 -and $now - $mt -gt 600))))
    }
    for ($g = $true; $g; ) { $g = $false; foreach ($x in $subs) { if (-not $ok[$x[0]] -and $ok[$x[1]]) { $ok[$x[0]] = 1; $g = $true } } }
    , @($own.ToArray(), @($subs | Where-Object { $ok[$_[0]] -and -not $roots[$_[0]] -and -not $_[2] }).Count)
}
function Cmd-AgentsOpen { # kit agents --open --json
    $now = (Unix-Now) * 1000
    $terms = @(foreach ($t in @(Hc-Terms)) { $tool = Hc-Tool $t.agent; if ($tool) { $g = Hc-Get $t.address; $g.address = $t.address; $g.tool = $tool; $g.st = $(if ($t.status) { $t.status } else { $g.status }); $g } })
    # each kit pending's terminal: the one whose process (or its program's) is the agent's or above it (agents.js whoTick: one in the item's folder first)
    $pend = New-List object
    foreach ($id in @(Pend-Ids)) {
        $r = Pend-Read $id; if (-not $r) { continue }
        $up = " $($r[0]) $($r[4]) "; $who = ''
        foreach ($t in $terms) { if (($t.pid -and $up.Contains(" $($t.pid) ")) -or ($t.fpid -and $up.Contains(" $($t.fpid) "))) { if ($t.cwd -ceq $r[1]) { $who = $t.address; break }; if (-not $who) { $who = $t.address } } }
        if ($who) { $pend.Add(@($who, ([long]("0$($r[2])") * 1000), $r[3])) }
    }
    $out = New-List
    foreach ($t in $terms) {
        $st = $t.st; $ms = if ($t.ms -match '^[0-9]+\z') { [long]$t.ms } else { [long]0 }
        $said = ''; $sat = [long]0; $run = 0; $job = ''; $pp = $(if ($t.fpid) { $t.fpid } else { $t.pid })
        switch ($t.tool) {
            'claude' {
                $x = Join-Path $UserHome ".cache/nvim-jay/said/$($t.address)"
                if (Test-Path -LiteralPath $x -PathType Leaf) {
                    $b = Read-Text $x; $m = [regex]::Match($b, '"text":"((?:[^"\\]|\\.)*)"'); $a = [regex]::Match($b, '"at":([0-9.]+)')
                    if ($m.Success -and $a.Success -and [double]$a.Groups[1].Value -gt 0) { $said = Open-Cut (Open-Dec $m.Groups[1].Value) 200; if ($said) { $sat = [long][Math]::Round([double]$a.Groups[1].Value) } }
                }
                $x = Join-Path $UserHome ".cache/nvim-jay/subs/$($t.address)"
                if (Test-Path -LiteralPath $x -PathType Leaf) {
                    $j = $null; try { $j = (Read-Text $x) | ConvertFrom-Json } catch { }
                    $at = 0; try { $at = [double](Jp $j 'at') } catch { }
                    if ($at -gt 0 -and $now - $at -le 1800000) { $run = @(@(Jp $j 'list') | Where-Object { (Jp $_ 'id') -is [string] } | Select-Object -First 12 | Where-Object { (Jp $_ 'done') -ne $true }).Count }
                }
                if ($st -ceq 'done') { $job = Open-Bg $pp 'claude' }
            }
            'omp' {
                $x = Omp-Session $pp $t.cwd
                if ($x -and (Test-Path -LiteralPath $x -PathType Leaf)) {
                    $w = Open-Omp $x; $run = $w[0]; $job = $w[1]
                    if ($st -ceq 'done' -or $st -ceq 'idle') { $said = Open-Said @($x); $sat = (Open-Mtime $x) * 1000 }
                }
            }
            'codex' {
                $w = Open-Codex $t.fpid $t.cwd; $run = $w[1]
                if (@($w[0]).Count -and ($st -ceq 'done' -or $st -ceq 'idle')) { $said = Open-Said @($w[0]); $sat = [long](@($w[0] | ForEach-Object { Open-Mtime $_ }) | Measure-Object -Maximum).Maximum * 1000 }
                if ($st -ceq 'done') { $job = Open-Bg $pp 'codex' }
            }
        }
        # agents.js waitingNow
        $ws = $null; $wh = $false; $wy = ''
        if ($st -ceq 'blocked' -and $ms -gt 0 -and $now - $ms -ge $OpenLong) { $ws = $ms; $wh = $true; $wy = '在等你允許或回答它（畫面上的提問）' }
        if ($st -ceq 'done' -and -not $job) {
            $l = $t.msg; if ($said -and ($ms -eq 0 -or $sat -ge $ms - 120000)) { $l = $said }
            if (Open-Asks $l) { $ws = $ms; $wh = ($ms -gt 0 -and $now - $ms -ge $OpenLong); $wy = Open-Line $l }
        }
        if ($st -ceq 'idle' -and $said -and (Open-Asks $said)) { $ws = $(if ($sat -gt 0) { $sat } else { $ms }); $wh = ($ws -gt 0 -and $now - $ws -ge $OpenLong); $wy = Open-Line $said }
        foreach ($p in $pend) {
            if ($p[0] -cne $t.address) { continue }
            if ($p[1] -gt 0 -and $now - $p[1] -ge $OpenLong) { $wh = $true }
            $ws = $p[1]; $l = Open-Line $p[2]; if ($l) { $wy = $l }
        }
        $wj = if ($null -ne $ws) { '{"since": ' + $ws + ', "hot": ' + $(if ($wh) { 'true' } else { 'false' }) + ', "why": ' + (Json-S $wy) + '}' } else { 'null' }
        # said.js busyOf: a done agent whose own work still runs
        $bz = ''; if ($st -ceq 'done') { if ($job) { $bz = $job } elseif ($run -gt 0) { $bz = "子 agent $run 個" } }
        $out.Add('{"address": ' + (Json-S $t.address) + ', "tool": ' + (Json-S $t.tool) + ', "waiting": ' + $wj + ', "busy": ' + (Json-OrNull $bz) + '}')
    }
    Out-Json ('{"kit": ' + (Json-S $KitVersion) + ', "agents": [' + ($out -join ', ') + ']}')
}
function Cmd-Agents($rest) {
    $rest = @($rest | Where-Object { $null -ne $_ })
    if ($rest.Count -eq 2 -and $rest -ccontains '--open' -and $rest -ccontains '--json') { Cmd-AgentsOpen; return }
    if ($rest.Count -ne 1 -or $rest[0] -ne '--json') { Die-C usage '用法：kit agents --json | kit agents --open --json' }
    Need-Init
    $items = @(Available)
    $pick = { param($k) @($items | Where-Object { $_.StartsWith("${k}:") } | ForEach-Object { $_.Substring($k.Length + 1) }) }
    $tools = '"claude"'; if (Has-Codex) { $tools += ', "codex"' }; if (Has-Omp) { $tools += ', "omp"' }
    $sb = New-Object System.Text.StringBuilder
    [void]$sb.Append("{`n  `"kit`": $(Json-S $KitVersion),`n  `"tools`": [$tools],`n  `"available`": {`"rule`": $(Json-Arr (& $pick 'rule')), `"skill`": $(Json-Arr (& $pick 'skill')), `"mcp`": $(Json-Arr (& $pick 'mcp')), `"plugin`": $(Json-Arr (& $pick 'plugin'))},`n  `"agents`": [")
    $first = $true
    foreach ($n in (& $pick 'agent')) {
        $f = Find-Item 'agent' $n; if (-not $f) { continue }
        $d = Split-Path -Parent (Split-Path -Parent $f)
        $fm = $null; try { $fm = Yaml-Lines $f -Frontmatter } catch { $fm = @() }
        $desc = @(YGet-From $fm 'description'); $desc = if ($desc.Count) { [string]$desc[0] } else { '' }
        if (-not $first) { [void]$sb.Append(',') }; $first = $false
        [void]$sb.Append("`n    {`"name`": $(Json-S $n), `"description`": $(Json-S $desc), `"source`": $(Json-S (Split-Path -Leaf $d)), `"path`": $(Json-S $f), `"git`": $(Json-S (Git-State $d "agents/$n.md")),")
        [void]$sb.Append("`n     `"rules`": $(Json-Arr (YGet-From $fm 'rules')), `"skills`": $(Json-Arr (YGet-From $fm 'skills')), `"mcp`": $(Json-Arr (YGet-From $fm 'mcp')), `"plugins`": $(Json-Arr (YGet-From $fm 'plugins')), `"tools_only`": $(Json-Arr (YGet-From $fm 'tools.only')), `"tools_deny`": $(Json-Arr (YGet-From $fm 'tools.deny')),")
        [void]$sb.Append("`n     `"prompt`": $(Json-S (Agent-Body $f))}")
    }
    [void]$sb.Append("`n  ]`n}")
    Out-Json $sb.ToString()
}
function Fm-SetList([string]$f, [string]$key, [string]$val) { # KEY: [val] in the frontmatter (block lists replaced, added if missing)
    # a block list: the indented lines after KEY go, up to the next key or ---; blank and comment lines
    # in between stay only when the block goes on after them. Line ends (LF or CRLF) are kept.
    $text = Read-Text $f; $nl = $text.EndsWith("`n")
    $lines = $text -split "`n"; if ($nl) { $lines = $lines[0..($lines.Count - 2)] }
    $eol = if ($lines.Count -gt 0 -and $lines[0].EndsWith("`r")) { "`r" } else { '' }
    $out = New-Object System.Collections.Generic.List[string]
    $held = New-Object System.Collections.Generic.List[string]
    $infm = $false; $skip = $false; $done = $false; $i = 0
    foreach ($raw in $lines) {
        $i++; $l = $raw.TrimEnd("`r")
        if ($i -eq 1 -and $l -eq '---') { $infm = $true; $out.Add($raw); continue }
        if ($infm -and $skip) {
            if ($l -match '^[ \t]*(#.*)?$') { $held.Add($raw); continue }
            if ($l -match '^[ \t]') { $held.Clear(); continue }
            $skip = $false; $out.AddRange($held); $held.Clear()
        }
        if ($infm -and $l -eq '---') { if (-not $done) { $out.Add("${key}: [$val]$eol") }; $done = $true; $infm = $false; $out.Add($raw); continue }
        if ($infm -and $l.StartsWith("${key}:")) { $out.Add("${key}: [$val]$eol"); $done = $true; if ($l.Substring($key.Length + 1) -match '^[ \t]*(#.*)?$') { $skip = $true }; continue }
        $out.Add($raw)
    }
    Write-Text $f (($out -join "`n") + $(if ($nl) { "`n" } else { '' }))
}
function Cmd-Agent($rest) { # kit agent <name> add|rm rule|skill|mcp <item> | kit agent <name> delete
    $r = @($rest | Where-Object { $null -ne $_ })
    if ($r.Count -eq 2 -and [string]$r[1] -ceq 'delete') { Agent-Delete ([string]$r[0]); return }
    $use = '用法：kit agent <名字> add|rm rule|skill|mcp|plugin <東西> | kit agent <名字> delete'
    if ($r.Count -ne 4) { Die $use }
    Need-Init
    $n = $r[0]; $verb = $r[1]; $k = $r[2]; $item = $r[3]
    if (@('add', 'rm') -notcontains $verb) { Die $use }
    $key = switch -CaseSensitive ($k) { 'rule' { 'rules' } 'skill' { 'skills' } 'mcp' { 'mcp' } 'plugin' { 'plugins' } default { $null } }
    if (-not $key) { Die '種類只能是 rule、skill、mcp、plugin' }
    $f = Find-Item 'agent' $n; if (-not $f) { Die "找不到 agent ${n}（打 kit list 看有哪些）" }
    if (((Read-Text $f) -split "`n")[0].TrimEnd("`r") -ne '---') { Die "$f 沒有開頭的 --- 區塊" }
    $fm = $null; try { $fm = Yaml-Lines $f -Frontmatter } catch { Die "$f 開頭的 --- 區塊讀不懂，沒改（打 kit check 看哪裡錯）" }
    $cur = @(YGet-From $fm $key | Where-Object { $_ })
    if ($verb -eq 'add') {
        if (-not (Find-Item $k $item)) { Die "找不到 ${k}:${item}（kit 的來源裡沒有）" }
        if ($cur -contains $item) { Say "agent $n 已經有 ${k}:${item}"; return }
        $new = @($cur + $item)
    } else {
        if ($cur -notcontains $item) { Say "agent $n 本來就沒有 ${k}:${item}"; return }
        $new = @($cur | Where-Object { $_ -ne $item })
    }
    Fm-SetList $f $key ($new -join ', ')
    $d = Split-Path -Parent (Split-Path -Parent $f)
    Say "agent ${n}：$(if ($verb -eq 'add') { '加上' } else { '拿掉' }) ${k}:${item}（改了 ${f}，還沒送出：打  kit push --to $(Split-Path -Leaf $d)）"
    $sep = [IO.Path]::DirectorySeparatorChar
    if (($d + $sep).StartsWith($KitSrc.TrimEnd('/', '\') + $sep) -or ($d + $sep).StartsWith((Canon-Dir $KitSrc).TrimEnd('/', '\') + $sep)) { Warn "這個檔案在 kit 自己同步用的資料夾（${KitSrc}）裡：沒送出前，kit sync 可能沒辦法更新它；最好在你自己 clone 的來源改" }
    if (@(YGet $Machine 'approvals' | Where-Object { $_ }).Count -gt 0) { Warn '這台只用簽過的版本（approvals）：改的要送出、合併、再簽過，這台才會用到' }
}
function Agent-Delete([string]$n) { # kit agent NAME delete (as unix/kit's agent_delete)
    Need-Init
    if (-not (Valid-Name $n)) { Die-C usage "名字只能用小寫英文、數字和 -：$n" }
    $f = Find-Item 'agent' $n; if (-not $f) { Die-C not_found "找不到 agent ${n}（打 kit agents 看有哪些）" }
    $d = Split-Path -Parent (Split-Path -Parent $f)
    $null = Git-Q -C $d ls-files --error-unmatch "agents/$n.md"
    if ($LASTEXITCODE -eq 0) {
        $null = Git-Q -C $d rm -q -- "agents/$n.md"; if ($LASTEXITCODE -ne 0) { Die "沒刪掉 $f（git rm 失敗）" }
        Say "agent ${n}：刪掉了 ${f}（還沒送出：打  kit push --to $(Split-Path -Leaf $d)；送出前要拿回來：git -C $d checkout HEAD -- agents/$n.md）"
    } else {
        try { Remove-Item -LiteralPath $f -Force -ErrorAction Stop } catch { Die "沒刪掉 $f" }
        Say "agent ${n}：刪掉了 ${f}（還沒送出過，git 裡沒有）"
    }
    $sep = [IO.Path]::DirectorySeparatorChar
    if (($d + $sep).StartsWith($KitSrc.TrimEnd('/', '\') + $sep) -or ($d + $sep).StartsWith((Canon-Dir $KitSrc).TrimEnd('/', '\') + $sep)) { Warn "這個檔案在 kit 自己同步用的資料夾（${KitSrc}）裡：沒送出前，kit sync 可能沒辦法更新它；最好在你自己 clone 的來源改" }
    if (@(YGet $Machine 'approvals' | Where-Object { $_ }).Count -gt 0) { Warn '這台只用簽過的版本（approvals）：刪的要送出、合併、再簽過，這台才會用到' }
}

# ---------- status --json: the kit, api and commits this account uses, for a panel (unix/kit prints the same) ----------
# Read only: no network (no clone, pull or fetch), nothing written, no lock: the approvals are the ones here already
# (the clone kit sync keeps, or the folder).
function Head-Sha([string]$d) { # the commit of DIR when it is a git clone, else $null
    if (-not $d -or -not (Test-Path -LiteralPath (Join-Path $d '.git'))) { return $null }
    $h = "$(@(Git-Q -C $d rev-parse -q --verify HEAD) -join '')".Trim()
    if ($LASTEXITCODE -eq 0 -and $h) { $h } else { $null }
}
function Json-Uint([string]$s) { if ($s -match '^[0-9]+\z') { $s.TrimStart('0').PadLeft(1, '0') } else { 'null' } }   # a number, or null
function Sign-Pending([string]$n, [string]$d, [string]$a) { # {"kind": "sign", ...} when the source's remote (as kit's last fetch
    # saw it) is past the commit approved.txt names: commits waiting for the signer (signed on the Mac, never here). Nothing else.
    if (-not (Test-Path -LiteralPath (Join-Path $d '.git'))) { return }
    $head = ''
    foreach ($r in 'refs/remotes/origin/HEAD', 'refs/remotes/origin/main', 'refs/remotes/origin/master') {
        $h = "$(@(Git-Q -C $d rev-parse -q --verify $r) -join '')".Trim(); if ($LASTEXITCODE -eq 0 -and $h) { $head = $h; break }
    }
    if (-not $head -or $head -eq $a) { return }
    $known = $false; if ($a) { [void](Git-Q -C $d cat-file -e "$a^{commit}"); $known = $LASTEXITCODE -eq 0 }
    if ($known) {
        $c = "$(@(Git-Q -C $d rev-list --count "$a..$head") -join '')".Trim()
        if (-not ($c -match '^[0-9]+\z' -and [decimal]$c -gt 0)) { return }   # approved is ahead: nothing to sign
        $since = "$(@(Git-Q -C $d log --format=%ct "$a..$head") | Select-Object -Last 1)".Trim(); $what = "${n} 有 ${c} 個新 commit 等核准"
    } else {
        $c = "$(@(Git-Q -C $d rev-list --count $head) -join '')".Trim(); $since = "$(@(Git-Q -C $d log -1 --format=%ct $head) -join '')".Trim(); $what = "${n} 還沒核准過"
    }
    '{"kind": "sign", "name": ' + (Json-S $n) + ', "what": ' + (Json-S $what) + ', "commits": ' + (Json-Uint $c) + ', "head": ' + (Json-S $head) +
        ', "since": ' + $(if ($since) { "${since}000" } else { 'null' }) + ', "machine": ' + (Json-S ([Environment]::MachineName)) + '}'
}
function Cmd-Status($rest) {
    $rest = @($rest | Where-Object { $null -ne $_ }); $js = $false; $fl = ''   # --fields a,b: only those blocks (the others not worked out)
    $us = '用法：kit status --json [--fields self,approvals,pending,tasks,office,channels,sources,answered,relaunch,compact]'
    for ($i = 0; $i -lt $rest.Count; $i++) {
        if ($rest[$i] -ceq '--json') { $js = $true }
        elseif ($rest[$i] -ceq '--fields') { if ($i + 1 -ge $rest.Count) { Die-C usage '--fields 後面要接區塊' }; $fl = [string]$rest[++$i] }
        else { Die-C usage $us }
    }
    if (-not $js) { Die-C usage $us }
    $fs = @($fl.Split(',') | Where-Object { $_ })
    foreach ($x in $fs) { if ($x -cnotin 'self', 'approvals', 'pending', 'tasks', 'office', 'channels', 'sources', 'answered', 'relaunch', 'compact') { Die-C usage "--fields 沒有這一塊：$x（有 self、approvals、pending、tasks、office、channels、sources、answered、relaunch、compact）" } }
    $want = { param($b) (-not $fl) -or ($fs -ccontains $b) }
    $self = 'null'; $appr = @(); $valid = $false; $approvals = 'null'; $pl = New-List
    $ma = M-Approvals
    if ($ma -and ((& $want 'self') -or (& $want 'approvals') -or (& $want 'pending') -or (& $want 'sources'))) {
        $ad = if (Is-Url $ma) { Approvals-Dir } else { $ma }
        $f = Join-Path $ad 'approved.txt'; $serial = ''
        if (Test-Path -LiteralPath $f -PathType Leaf) {
            $ap = Approvals-Parse $f; $serial = $ap.serial
            if ((Test-Path -LiteralPath "$f.sig" -PathType Leaf) -and (Test-Path -LiteralPath $script:MSigners -PathType Leaf) -and (Approvals-SigOk $f)) { $valid = $true; $appr = @($ap.lines) }
        }
        $approvals = "{`"serial`": $(Json-Uint $serial), `"used`": $(Json-Uint (State-Get 'approvals' 'serial')), `"valid`": $(if ($valid) { 'true' } else { 'false' })}"
    }
    $rp = Join-Path $KitLib '.repo'                          # kit's own clone (the one kit self-update pulls); its commit: the one installed (.rev)
    $repo = if (((& $want 'self') -or (& $want 'pending')) -and (Test-Path -LiteralPath $rp -PathType Leaf)) { (Read-Text $rp).Trim() } else { '' }
    if ($repo) {
        $name = [IO.Path]::GetFileName($repo.TrimEnd('/', '\'))
        if (Test-Path -LiteralPath (Join-Path $repo '.git')) {
            $url = "$(@(Git-Q -C $repo remote get-url origin) -join '')".Trim()
            if ($LASTEXITCODE -eq 0 -and $url) { $name = Src-Name $url }
        }
        if (& $want 'self') { $self = "{`"name`": $(Json-S $name), `"commit`": $(Json-OrNull $(if (Test-Path -LiteralPath (Join-Path $KitLib '.rev') -PathType Leaf) { (Read-Text (Join-Path $KitLib '.rev')).Trim() } else { Head-Sha $repo })), `"approved`": $(Json-OrNull (Appr-Sha $appr $name))}" }
        if ($valid -and (& $want 'pending')) { $one = Sign-Pending $name $repo (Appr-Sha $appr $name); if ($one) { $pl.Add($one) } }
    }
    $sb = New-Object System.Text.StringBuilder
    [void]$sb.Append("{`n  `"kit`": $(Json-S $KitVersion),`n  `"api`": $(Json-S $KitApi),`n  `"user`": $(Json-S ([Environment]::UserName)),`n  `"at`": $([DateTimeOffset]::UtcNow.ToUnixTimeSeconds())")
    if (& $want 'self') { [void]$sb.Append(",`n  `"self`": $self") }
    if (& $want 'approvals') { [void]$sb.Append(",`n  `"approvals`": $approvals") }
    if (& $want 'pending') {
        if ($valid) {                                        # what waits for the signer (a valid list only: else nothing is known)
            foreach ($s in @(M-Sources)) {
                if (-not $s -or -not (Is-Url $s)) { continue }
                $one = Sign-Pending (Src-Name $s) (Src-Dir $s) (Appr-Sha $appr (Src-Name $s)); if ($one) { $pl.Add($one) }
            }
        }
        foreach ($one in @(Pend-Json)) { if ($one) { $pl.Add($one) } }   # what agents (or services) here wait on the owner for
        $pend = if ($pl.Count -gt 0) { "`n    " + ($pl.ToArray() -join ",`n    ") + "`n  " } else { '' }
        [void]$sb.Append(",`n  `"pending`": [$pend]")
    }
    if (& $want 'tasks') {
        $tl = @(Task-Cards 'status' @(Task-Ids) $false $TaskStatusMax)    # the tasks not done yet, newest first
        $tasks = if ($tl.Count -gt 0) { "`n    " + ($tl -join ",`n    ") + "`n  " } else { '' }
        [void]$sb.Append(",`n  `"tasks`": [$tasks]")
    }
    if (& $want 'office') { $ob = Office-Boss; $otab = if ($ob[1]) { Task-AgentTab $ob[0] } else { '' }; [void]$sb.Append(",`n  `"office`": {`"boss`": $(Json-S $ob[0]), `"tab`": $(Json-OrNull $otab)}") }   # the supervisor (kit office) and its tab
    if (& $want 'channels') { [void]$sb.Append(",`n  `"channels`": [$(@(Chan-List 'json' '') -join ', ')]") }
    if (& $want 'sources') {
        [void]$sb.Append(",`n  `"sources`": [")
        $first = $true
        foreach ($s in @(M-Sources)) {
            if (-not $s) { continue }
            if (-not $first) { [void]$sb.Append(',') }; $first = $false
            $d = Src-Dir $s
            [void]$sb.Append("`n    {`"name`": $(Json-S (Src-Name $s)), `"source`": $(Json-S (Url-Safe $s)), `"dir`": $(Json-S $d), `"commit`": $(Json-OrNull (Head-Sha $d)), `"approved`": $(Json-OrNull (Appr-Sha $appr (Src-Name $s)))}")
        }
        if ($first) { [void]$sb.Append(']') } else { [void]$sb.Append("`n  ]") }
    }
    if (& $want 'answered') { [void]$sb.Append(",`n  `"answered`": [$(Pend-Answered)]") }
    if (& $want 'relaunch') { [void]$sb.Append(",`n  `"hold`": $(if (Hold-Now -Quiet) { Json-S (Hold-Conf) } else { 'null' })") }   # inside office.conf's hold=: it, else null
    if (& $want 'relaunch') { [void]$sb.Append(",`n  `"relaunch`": [$(Relaunch-Json)]") }   # the agents to start again to read a change (relaunch=auto: the Kit panel does it)
    if (& $want 'compact') { [void]$sb.Append(",`n  `"compact`": [$(Compact-Json)]") }   # where the Kit panel's 自動壓縮 of each agent is (kit compact)
    [void]$sb.Append("`n}")
    Out-Json $sb.ToString()
}

function Usage {
    Say @'
kit - 管理 AI 寫程式工具的 rule、skill、MCP 和 agent

  kit init <網址|資料夾> [更多...]   第一次：設定來源，加上預設的東西
  kit list [--json]                 有哪些、你在用哪些、哪些是新的（--json 給程式讀）
     --json --dir 資料夾 [--pid 程式編號]
                                    再列出在那個資料夾開的 agent 另外會讀到的（不是 kit 管的）
  kit agents --json                 每個 agent 用了哪些 rule、skill、MCP（JSON，給畫面程式用）
  kit agents --open --json          這台開著的 agent：哪個在等你、做完了還有什麼在跑（Herdr；給手機這種沒有 Kit 面板的畫面）
  kit agent <名字> add|rm rule|skill|mcp|plugin <東西>   改 agent 用的東西（改來源裡的檔案，再用 kit push 送出）
  kit agent <名字> delete           刪掉這個 agent（從來源拿掉，再用 kit push 送出）
  kit add rule|skill|mcp <名字>     開始用（整個帳號：每個資料夾、每個 agent 都有）
  kit rm  rule|skill|mcp <名字>     不用了（之後 sync 也不會加回來）
  kit add|rm plugin <名字>          外掛（skill、hook、MCP 一起）：照 Claude、Codex、omp 自己裝外掛的方式裝，
                                    從這台的來源副本裝、不自動更新；Codex 的 hook 只有簽過的版本 kit 才自己信任
  kit add --dir <資料夾> rule|skill|mcp|plugin <名字>
                                    只加到這個資料夾：在這裡（含子資料夾）開的 agent 才有
                                    （外掛：Claude、omp 用它們自己的資料夾範圍裝；Codex 只能整個帳號裝）
  kit rm  --dir <資料夾> rule|skill|mcp|plugin <名字>
     add、rm、sync 之後告訴開著的 agent（Herdr）：/reload-plugins、說拿掉了什麼，要重開的記成 kit pending 等你同意
     （--no-tell：這次不說；--json：告訴了誰，給程式讀）
  kit tools                         skill 會用到的程式（node、python…）：這台有沒有、怎麼裝
  kit install-tool <程式名> [--min 版本]
                                    用 kit 的裝法裝，太舊就升級（畫面程式的「安裝」按鈕也是用這個）
  kit install-deps <skill> [npm|pip] 裝 skill 自己的套件（在 kit 的資料夾，不跑套件的安裝程式）
  kit install-deps mcp <名字>       裝 MCP 的套件（固定的版本），之後不用每次啟動時下載
  kit context --pid <pid> [--tool claude|codex|omp] [--dir 資料夾] [--detail [--fresh]]
  kit compact <位址> queued|sent|done|clear
                                  那個 agent 的 context 用了多少（JSON；--detail：用在哪些地方）
  kit usage                       這個帳號的方案用量（Claude、Codex：5 小時、每週用了幾 %、幾點重置；JSON）
  kit files --pid <pid> [--tool claude|codex|omp] [--dir 資料夾] [--git] [--json]
                                  那個 agent 讀過、改過的檔案，新的在前（--json 給程式讀；--git：再加上 git 有變動的）
  kit used --pid <pid> [--tool claude|codex|omp] [--dir 資料夾] [--json]
                                  那個 agent 這次對話用了哪些 skill、MCP，幾次、第幾輪（--json 給程式讀）
  kit note ["做了什麼；下一步"]      agent 寫自己做到哪（一兩行，畫面上看得到）；不帶文字：印出現在寫的
  kit note --history [--dir 資料夾]   這個資料夾最近的進度（包括已經關掉的 agent），交接時先看
  kit note --history --agent <名字>   用這個 agent 的格子最近寫的進度（換過格子也在）
  kit note --pid <pid> [--json]     某個 agent 的進度（--json 給程式讀）；--clear 清掉自己的
  kit note --page [--json]          照 kit 的紀錄重寫這一格說明頁的 status.json（之後每次 kit note 自動重寫）
  kit pending add "要你同意：…" [--id 名字] [--choice 選項]... [--task 編號] [--sign | --fyi]
                 [--say "你要打的那一句" [--in 格子]] [--blocking]
                                    agent 或服務在等你同意時記一筆（畫面程式會提醒你）；kit pending done <名字> 拿掉
                                    --sign：錢、金鑰、下單這種，要你按指紋簽（手機或 Mac）才算數；--fyi：看就好，不用你決定
                                    --say：你要打的那一句，一字不差（--in：到哪一格打）；--blocking：卡住上線，列在最前面
  kit pending answer <名字> <你的回答> [--from desktop|phone|terminal] [--sig 簽章 --at 時間 --host 主機]
                                    回答它：記在 decisions.log、告訴那一格的 agent、拿掉這一筆
  kit pending undo <名字> [--json]   回答後 10 秒內收回：題目回到等你，記一筆收回、告訴那個 agent（簽過的不能收回）
  kit pending sign-message <名字> <你的回答> [--at 時間] [--host 主機]
                                    印出這個回答要給 herdr-sign 簽的訊息（Herdr 的 Kit 面板用）
  kit pending [--json]              列出這個帳號在等你的事：卡住上線的在前，再來不急的，各自新的在前（--json：也列一天內答過的，誰從哪答的）
  kit decisions verify [--pub 公鑰] [--json]
                                    驗 decisions.log 裡要簽的決定（在伺服器上用 root 釘住的公鑰）；有不對或沒簽的就列出來
  kit task new "一句話" [--channel 頻道 [--from-msg 訊息編號]] [--to agent] [--private] [--json]
                                    開一張任務卡（頻道預設：repos= 有這個資料夾的 git repo 的頻道，不然是 repo 名；--to：交給那個 agent）
  kit task list [--all] [--find 字] [--json] | kit task show <編號> [--json]
                                    還沒做完的任務（--all：做完的也列）、看一張和它的討論
  kit task say <編號> "話" [--kind reply|fyi|notice] [--answers 行動,行動] [--to agent] [--on 機器] [--json]
                                    在任務上說一句：記在任務裡，再送給接了它的格子（notice：只記不送）
  kit task set <編號> state|channel|title|goal|verify|why|bounds <值>   改狀態（new、doing、review、verify、done）、頻道、標題、目標、怎麼驗證、為什麼、邊界（不做什麼）
  kit task set <編號> sent|reviewed|live [sha|--file 檔|--read repo或檔] [--from sha] [--machine 機器]
                                    送審、審查 OK、實際裝的 sha（沒給：這個資料夾 git 的 HEAD；live 每台一筆，沒給 --machine：這台；--read：kit 自己讀，--on 機器：在那台讀；--from：squash 前審過的 PR head）
  kit task take <編號> [--off]       這一格接下這個任務（--off：放下）
  kit task done <編號> "下次怎麼改" --proof "跑了什麼、看到什麼" [--all]
                                    做完了，記一句下次怎麼做更好；--proof 一定要給：怎麼驗證過的，附查得到的證據（commit、#號碼、網址、檔案）；commit 的 CI 紅或還在跑會擋下；卡上還有沒做完的行動也擋下（--all：一起關）
  kit task goal <編號> --owner agent --due HH:MM|"YYYY-MM-DD HH:MM" --when "完成條件"
                                    目標卡：誰負責到完成、期限、怎樣算達成（負責的那格沒達成前停不下來，過期巡邏找主管）
  kit task act <編號> "行動" [--agent agent] [--after 行動編號]... [--wait 種類:鍵 [--eta 分鐘]] [--json]
                                    記一個行動（--after：等那個行動做完；--wait：等一個事件，到了叫醒）；印出行動編號
  kit task act <編號> <行動編號> --wait 種類:鍵 [--eta 分鐘] [--json]
                                    這個行動在等什麼：ci:<sha>、pr:<號碼>、review:<sha>、ask:<名字>、on:<名字>、time:<Unix 秒或 HH:MM>
  kit task act <編號> <行動編號> done --proof "跑了什麼、看到什麼" [--json]
                                    行動做完了（--proof 一定要給，附證據）：等它的行動（沒有別的要等了）會被叫醒
  kit task act <編號> <行動編號> --agent agent [--json]
                                    改派：還沒做完的行動改給別人，叫醒他
  kit task meet <編號> --with agent,agent... "題目" [--json]
                                    開會：把題目送給那幾個 agent，請它們用 kit task say 回看法（1 到 6 個）
  kit task meet <編號> --close "結論" [--json]
                                    最近一個開著的會議做結論
  kit task meet <編號> [--step 1-4] [--option "做法"]... [--recommend 第幾個] [--json]
                                    最近一個開著的會議到第幾步、主管整理的做法、建議哪個
  kit task stopcheck [--json]       這一格還有什麼要做（輪到它的行動，別人接的卡上派給它的也算；等它回的會議；在等事件還沒到的不算）
  kit task mine                     這一格手上還沒做完的卡（編號、頻道、標題）
  kit event ci|scratch|pr|deploy|review|ask|on <鍵> <結果> [--note "說明"] [--task 編號] [--channel 頻道] [--covers sha,sha] [--action 行動,行動] [--json]
                                    事件進來（CI、PR、審查、回答、on:<名字> 別的事）：記下，等它的行動標成到了、叫醒那一格；沒人等：記在相關的任務或頻道
                                    ci 的 queued、running、merged 是進度：只記在等它的行動上，不叫醒
                                    --covers：這一輪一起測了哪些較舊的 commit（沒單獨測的），等它們的行動也照這輪的結果叫醒
                                    ci 綠：commit 寫的 Action: K（或 --action K）在 Task: 那張卡上標做完；--covers 的各照自己寫的
                                    沒人等、找不到卡的 fail 有 --channel：在那個頻道開一張卡給主管接、派一個行動給主管，同一個鍵之後的事件記在那張
  kit office say "一句話" [--channel 頻道] [--tab 格子] [--json]
                                    丟一句話給主管：開一張任務卡，送給主管的格子（office.conf 的 boss=，預設 boss）；--tab：從哪一格開的
  kit office report ["早報" | --file 檔案] [--json]
                                    主管寫早報（辦公室右欄讀）；不給：印最新的一份
  kit office patrol [--nudge] [--idle 分鐘] [--json]
                                    巡邏：列出看起來卡住的任務和頻道裡沒人回的問題（--nudge：問接的格子卡在哪、提醒頻道的負責人；問了 2 次都沒動，第 3 次交給主管；會議：再問一次還沒回的）
                                    同一張卡上同一件事做了 3 次：給接的人加一個行動「做成機制：…」（一件事加一次）
  kit channel list [--agent agent] [--json]
                                    頻道（專案）：各管哪些 repo、有哪些成員、各狀態幾張任務（只在任務上出現的也列；--agent：它在的頻道）
  kit channel set <頻道> [--repo repo]... [--agent agent]... [--lead agent] [--json]
                                    設定一個頻道（整個換掉）：它管的 repo、成員（agent、格子或 機器/格子）；--lead：誰負責回（只給它：其他不動；沒設：第一個成員，沒有成員：主管）
  kit channel join|leave <頻道> --agent agent... [--json]
                                    加入、離開頻道
  kit channel say <頻道> "一句話" [--for 格子] [--json]
                                    在頻道問一句：記下，送給負責的格子（沒回，巡邏會追）；--for：替別格轉的話，原說話的格
  kit channel reply <頻道> <訊息編號> "回答" [--json]
                                    回頻道裡的一句（問的是 agent：送回它的格子）
  kit channel show <頻道> [--limit 則數] [--json]
                                    頻道裡說的話（最新的在最後，預設 50 則），誰負責、哪些還沒回
                                    問題要變成工作：kit task new "標題" --channel <頻道> --from-msg <訊息編號>
  kit run <agent> [--tool codex|omp] [參數]   開一個做好的 agent（預設用 Claude）
  kit open claude|codex|omp [--agent <名字>] [--tab <分頁> | --tab-env <變數>] [-- 參數]
                                    開工具，這個分頁自己一份規則、技能、MCP、外掛、記憶（--agent：一開始放那個 agent 的）
  kit add|rm --tab <分頁> <種類> <名字>   只改這個分頁（下面的資料夾或帳號已經有的不加）
  kit tab list|show <分頁> [--json]   有哪些分頁、一個分頁三層各有什麼
  kit tab bind <agent> [--tab <分頁>]  這格從現在起是這個 agent：進度、要你同意的事、Claude 的記憶跟著 agent，換格子還在
  kit tab resume <分頁> [--json]       那一格的 agent 結束了、只剩 shell：在那格打字接回它上次的 Claude 對話
  kit tab rm <分頁>... | kit tab keep [<分頁>...]   分頁關掉了：清掉它那一份（keep：留這些和還在跑的，別的清掉）
  kit sync [--force]                全部換成來源最新的（自動的同步只裝新加的、拿掉不要的，已經在用的不換）
  kit sync --dry-run                先看 skill 會怎麼改，給一個雜湊；kit sync --expect 雜湊：清單一樣才改
  kit sync --only <種類>:<名字>     只把這一個換成來源最新的（rule、skill、mcp、plugin），別的不動
  kit hold <種類> <名字> [--off]    固定在這台現在用的這一版：kit sync 也不換它（--off 取消）

寫內容的人用（只吃本機資料夾，不連網）：
  kit new rule|skill|mcp|agent <名字> [--from 本機資料夾] [--to 來源]
  kit new mcp [名字] --config [檔案] [--to 來源] [--look]   （不接檔案：從標準輸入讀）
                                    從貼上的 MCP 設定建立（JSON、claude mcp add、codex mcp add、config.toml）；
                                    密碼和 token 換成 ${變數}，套件固定版本（只有這個會連網：查最新版本）；--look 只看不寫（JSON）
  kit diff   [種類] <名字> --from 本機資料夾   比較
  kit update [種類] <名字> --from 本機資料夾   更新；別人改過會停下來（--force 硬蓋）
  kit check [--ci] [資料夾...]      檢查格式、引用、名字重複、網址、不該公開的字
  kit describe --todo               還沒有中文說明的（一行一個：種類:名字 TAB 原本的說明）
  kit describe <種類> <名字> "<中文>"  寫中文說明，只給面板看（agent 還是讀原本的）；原本的說明改了要再翻

維護者用（只收 kit.yaml 的 collect_sources 列的原作者）：
  kit collect <原作者 repo 網址> [--path 資料夾] [--name 名字] [--ref 分支] [--allow]   收別人的 skill（保留 LICENSE）
                                    （沒給 --path：repo 裡只有一個 SKILL.md 就用它；--allow：自己的來源一起加進 collect_sources）
  kit collect <名字>                再收一次＝整份換成原作者的新版
  kit collect <原作者 repo 網址> --look [--path 資料夾] [--ref 分支] [--to 來源]
                                    只下載來看、什麼都不寫：找到的 skill、授權、會執行的檔案（JSON，給程式讀）
  kit collect --dates [--to 來源]   以前收的補上原作者那個 commit 的日期（只問那個 commit，不下載檔案）
  kit outdated [--json]             看收過的 skill 原作者有沒有新版
  kit outdated --diff <名字> [--file <檔案>]  看原作者在那個 skill 改了什麼
  kit export-self <資料夾> [--version <版本>]   匯出 kit 的原始碼（給公司的 git server）
  kit ci-template [檔案]            Gitea Actions 範本（PR 自動跑 kit check --ci），例：
                                      kit ci-template .gitea/workflows/kit-check.yaml
  kit push [--to 來源] [--dry-run] [--json]
                                    檢查後送出改的東西：開 PR（預設），或 kit.yaml 寫 push: direct 就直接推
                                    （--json：送了／會送什麼、錯誤，都印成 JSON 給程式讀）

  kit self-update                   更新 kit 本身
  kit uninstall [--self]            拿掉 kit 加的東西（--self 連 kit 也移除）
  kit status --json                 這個帳號用的 kit 版本、api，kit 本身和每個來源的 commit、核准的 commit
                                    （JSON 給程式讀；不連網、什麼都不寫：root 這類帳號可以自己存成檔案給畫面程式讀）
  kit --version
  kit api                           給程式讀的介面版本（major.minor，例如 1.2）：給畫面程式確認看得懂 kit 的輸出。
                                    不相容的改變 major 加一；新增欄位或指令 minor 加一（清單看 README 的「給程式讀的介面」）
'@
}

# ---------- main ----------
$cmd = if ($args.Count -gt 0) { [string]$args[0] } else { '' }
$rest = if ($args.Count -gt 1) { @($args[1..($args.Count - 1)]) } else { @() }
# programs read JSON: list/agents/push/files --json, status, and collect/new --look print only JSON on stdout (errors too)
# kit add / rm / sync tell the open agents what changed for them (Tell-After); --no-tell: not this time, --json: who was told
if (@('add', 'rm', 'remove', 'sync') -ccontains $cmd) {
    $script:TellJson = @($rest) -ccontains '--json'; $script:NoTell = @($rest) -ccontains '--no-tell'
    $rest = @($rest | Where-Object { $_ -cne '--json' -and $_ -cne '--no-tell' })
    if ($script:TellJson) { $script:JsonOut = $true }
}
if ((@('list', 'ls', 'agents', 'push', 'files', 'used') -ccontains $cmd -and @($rest) -ccontains '--json') -or (@('collect', 'new') -ccontains $cmd -and @($rest) -ccontains '--look') -or $cmd -ceq 'status') { $script:JsonOut = $true }
try {
    # the commands that change state.tsv, the tools' files or a source: one kit at a time (sync --hook / --bg take it themselves)
    if (@('init', 'sync', 'add', 'rm', 'remove', 'uninstall', 'push', 'agent', 'install-deps') -contains $cmd -and -not (@($rest) -contains '--hook' -or @($rest) -contains '--bg')) { [void](Take-Lock) }
    if (@('add', 'rm', 'remove', 'sync') -ccontains $cmd) { $script:TellBefore = Tell-Ver }   # (what the tools have before: Tell-After)
    switch ($cmd) {
        'init' { Cmd-Init $rest }
        'sync' {
            if ($rest -contains '--hook') { Sync-Hook }
            if ($rest -contains '--bg') { Sync-Bg; exit 0 }
            $dry = ''; $expect = ''; $use = 'kit sync [--force] [--dry-run | --expect 雜湊]'; $a = @($rest | Where-Object { $null -ne $_ })
            for ($i = 0; $i -lt $a.Count; $i++) {
                switch ($a[$i]) {
                    '--force' { $script:Force = $true }
                    '--only' {
                        if ($i -ne 0 -or $a.Count -ne 2 -or -not $a[1]) { Die-C 'usage' '用法：kit sync --only <種類>:<名字>' }
                        $ok = $a[1].Split(':', 2); if ($ok.Count -ne 2 -or $ok[0] -cnotin 'rule', 'skill', 'mcp', 'plugin') { Die-C 'usage' 'kit sync --only rule|skill|mcp|plugin:<名字>' }
                        Need-Init; if (-not (Find-Item $ok[0] $ok[1])) { Die-C 'not_found' "找不到 $($a[1])（打 kit list 看有哪些）" }
                        $script:Only = $a[1]; Cmd-Sync; Tell-After 'sync'; exit 0 }
                    '--dry-run' { $dry = 'dry' }
                    '--expect' { if ($i + 1 -ge $a.Count -or -not $a[$i + 1]) { Die-C 'usage' "用法：$use" }; $i++; $expect = $a[$i] }
                    default { Die-C 'usage' "用法：$use" }
                }
            }
            if ($dry -and $expect) { Die-C 'usage' '--dry-run 和 --expect 不能一起用' }
            $script:All = $true; Cmd-Sync $dry $expect                # typed: everything to the source's newest
            Tell-After 'sync'
        }
        { $_ -in 'list', 'ls' } { Cmd-List $rest }
        'hold' { Cmd-Hold $rest }
        'add' { Cmd-AddRm 'add' $rest; Tell-After 'add' }
        'tools' { Cmd-Tools $rest }
        'install-tool' { Cmd-InstallTool $rest }
        'install-deps' { Cmd-InstallDeps $rest }
        'context' { Cmd-Context $rest }
        'compact' { Cmd-Compact $rest }
        'usage' { Cmd-Usage $rest }
        'files' { Cmd-Files $rest }
        'used' { Cmd-Used $rest }
        'note' { Cmd-Note $rest }
        'describe' { Cmd-Describe $rest }
        'pending' { if (-not (Pend-Far $rest)) { Cmd-Pending $rest } }
        'decisions' { Cmd-Decisions $rest }
        'task' { Cmd-Task $rest }
        'office' { Cmd-Office $rest }
        'channel' { Cmd-Channel $rest }
        'event' { Cmd-Event $rest }
        'statusline' { Cmd-Statusline }
        'handoff-hook' { Cmd-HandoffHook }
        'subagent-hook' { Cmd-SubagentHook }
        'codex-guard' { Cmd-CodexGuard }
        { $_ -in 'rm', 'remove' } { Cmd-AddRm 'rm' $rest; Tell-After 'rm' }
        'run' { Cmd-Run $rest }
        'open' { Cmd-Open $rest }
        'tab' { Cmd-Tab $rest }
        'place' { Die "kit place 拿掉了（0.18.0）：開 agent 用  kit open <工具> --agent <名字>；放過的資料夾 kit sync 時變成普通資料夾，東西都留著" }
        'agents' { Cmd-Agents $rest }
        'agent' { Cmd-Agent $rest }
        'new' { Cmd-New $rest }
        'diff' { Cmd-DiffUpdate 'diff' $rest }
        'update' { Cmd-DiffUpdate 'update' $rest }
        'check' { Cmd-Check $rest }
        'collect' { Cmd-Collect $rest }
        'outdated' { Cmd-Outdated $rest }
        'status' { Cmd-Status $rest }
        'export-self' { Cmd-ExportSelf $rest }
        'ci-template' { Cmd-CiTemplate $rest }
        'push' { Cmd-Push $rest }
        'uninstall' { Cmd-Uninstall $rest }
        'self-update' { Cmd-SelfUpdate }
        'api' { Say $KitApi }     # the version of what programs read (README: 給程式讀的介面)
        { $_ -in '--version', 'version' } { $rf = Join-Path $KitLib '.rev'; $r = if (Test-Path -LiteralPath $rf -PathType Leaf) { (Read-Text $rf).Trim() } else { '' }
            if ($r.Length -ge 7) { $r = " ($($r.Substring(0, 7)))" } else { $r = '' }; Say "kit $KitVersion$r" }   # the commit too (as unix/kit; #71)
        { $_ -in '', '-h', '--help', 'help' } { Usage }
        '__json-get' { $v = Json-Get $rest[0] $rest[1]; if ($null -eq $v) { exit 1 }; Say $v }   # for tests
        '__dir-hash' { Say (Dir-Hash @($rest)[0]) }                                                  # for tests
        default { Die "沒有這個指令：${cmd}（打 kit help）" }
    }
} catch {
    if ($env:KIT_DEBUG) { Warn $_.ScriptStackTrace }
    Die $_.Exception.Message
} finally { if (-not ($cmd -eq 'sync' -and @($rest) -contains '--bg')) { Release-Lock } }
exit 0

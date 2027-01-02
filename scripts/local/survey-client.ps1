# Surveys one Allods client folder with the `adv` tool, for docs/formats and docs/SUPPORTED-VERSIONS.md.
#
# Usage (PowerShell 5.1 or 7), one client at a time:
#   .\survey-client.ps1 -Client "D:\Games\Allods 7.0"
#   .\survey-client.ps1 -Client "D:\Games\Allods 7.0" -Name 7.0 -Adv C:\ADV\adv.exe
#
# The script may lie next to adv.exe or in scripts\local of the repository.
# Writes %USERPROFILE%\Downloads\BUILDS\survey-<Name>\ with report.md, raw\ (command outputs)
# and meta\ (small version files); an existing non-empty folder is kept and a new one with the
# time in its name is made. The client is only read. Databases are copied to a temporary folder
# and removed at the end. Nothing is uploaded; never commit the results.
param(
    [Parameter(Mandatory = $true)][string]$Client,
    [string]$Name,
    [string]$Adv,
    [string]$Out,
    [switch]$SkipAudio,
    [switch]$SkipCoverage
)

$ErrorActionPreference = "Stop"
try { [Console]::OutputEncoding = [Text.Encoding]::UTF8 } catch { Write-Verbose "console encoding kept" }
$utf8 = New-Object Text.UTF8Encoding($false)

function Find-Adv {
    if ($Adv) { return (Resolve-Path -LiteralPath $Adv).Path }
    foreach ($dir in $PSScriptRoot, (Join-Path $PSScriptRoot "..\..\target\release"), (Join-Path $PSScriptRoot "target\release"), (Get-Location).Path) {
        foreach ($exe in "adv.exe", "adv") {
            $p = Join-Path $dir $exe
            if (Test-Path -LiteralPath $p -PathType Leaf) { return (Resolve-Path -LiteralPath $p).Path }
        }
    }
    $cmd = Get-Command adv -CommandType Application -ErrorAction SilentlyContinue | Select-Object -First 1
    if ($cmd) { return $cmd.Source }
    throw "adv not found. Build it (cargo build --release -p adv-cli) and pass -Adv <path to adv.exe>."
}

# Runs adv, keeps stdout in raw\<file> and errors in raw\<file>.err. Returns the text or $null.
function Invoke-Adv([string]$File, [string[]]$Arguments) {
    Write-Host ("  adv {0}" -f ($Arguments -join " "))
    $path = Join-Path $raw $File
    $old = $ErrorActionPreference
    $ErrorActionPreference = "Continue"
    $all = @(& $advExe @Arguments 2>&1)
    $code = $LASTEXITCODE
    $ErrorActionPreference = $old
    $isError = { $_ -is [Management.Automation.ErrorRecord] }
    $errors = @($all | Where-Object $isError | ForEach-Object { "$_" })
    # Messages of a step that worked are notes (.log), only a failed step leaves an .err file.
    $ext = if ($code -eq 0 -or $code -eq 2) { "log" } else { "err" }
    if ($errors.Count) { [IO.File]::WriteAllLines("$path.$ext", [string[]]$errors, $utf8) }
    $text = (@($all | Where-Object { -not (& $isError) }) | Out-String)
    [IO.File]::WriteAllText($path, $text, $utf8)
    # Exit code 2 means a partial result, which is still worth reading.
    if ($code -ne 0 -and $code -ne 2) {
        $script:problems += "adv $($Arguments -join ' ') -> exit $code (see raw\$File.err)"
        return $null
    }
    return $text
}

function ConvertFrom-AdvJson($text) {
    if (-not $text) { return $null }
    try { return ($text | ConvertFrom-Json) } catch { $script:problems += "unreadable JSON: $_"; return $null }
}

function Format-Count($types, [string]$type) {
    $t = $types | Where-Object { $_.type -eq $type }
    if ($t) { return [long]$t.files }
    return 0
}

$root = (Resolve-Path -LiteralPath $Client).Path.TrimEnd('\', '/')
$advExe = Find-Adv
$skip = '(^|[\\/])(Cache|Mods|Logs)[\\/]'

Write-Host "Listing files of $root"
$files = @(Get-ChildItem -LiteralPath $root -Recurse -File -ErrorAction SilentlyContinue |
        Where-Object { $_.FullName.Substring($root.Length + 1) -notmatch $skip })
$paks = @($files | Where-Object { $_.Extension -eq ".pak" })
if ($paks.Count -eq 0) { throw "No .pak files in $root - this does not look like a client folder." }

$problems = @()
if (-not $Name) { $Name = Split-Path $root -Leaf }
$Name = $Name -replace '[^\p{L}\p{Nd}._ -]', '_'
if (-not $Out) {
    $Out = Join-Path ([Environment]::GetFolderPath("UserProfile")) "Downloads\BUILDS\survey-$Name"
}
$Out = $ExecutionContext.SessionState.Path.GetUnresolvedProviderPathFromPSPath($Out)
$sep = [IO.Path]::DirectorySeparatorChar
if (($Out + $sep).StartsWith($root + $sep, [StringComparison]::OrdinalIgnoreCase)) {
    throw "The output folder must not be inside the client folder."
}
if ((Test-Path -LiteralPath $Out) -and @(Get-ChildItem -LiteralPath $Out -Force).Count -gt 0) {
    $Out = "$Out-$(Get-Date -Format yyyyMMdd-HHmmss)"
}
$raw = Join-Path $Out "raw"
$meta = Join-Path $Out "meta"
New-Item -ItemType Directory -Force -Path $raw, $meta | Out-Null

# 1. Files on disk
$list = $files | Sort-Object FullName | ForEach-Object { "{0}`t{1}" -f $_.FullName.Substring($root.Length), $_.Length }
[IO.File]::WriteAllLines((Join-Path $Out "files.txt"), [string[]]$list, $utf8)
$gb = [Math]::Round((($files | Measure-Object Length -Sum).Sum / 1GB), 2)
$mini = @($paks | Where-Object { $_.Name -match 'Mini' }).Count
$hires = @($paks | Where-Object { $_.Name -match 'HiRes' }).Count

foreach ($f in $files) {
    if ($f.Length -lt 65536 -and ($f.Extension -in ".rev", ".version", ".ver" -or $f.Name -eq "Version.txt")) {
        $flat = $f.FullName.Substring($root.Length + 1) -replace '[\\/]', '__'
        Copy-Item -LiteralPath $f.FullName -Destination (Join-Path $meta $flat)
    }
}

# A folder of our own with a random name; only this one is removed at the end.
$temp = Join-Path ([IO.Path]::GetTempPath()) ("adv-survey-" + [Guid]::NewGuid().ToString("N"))
New-Item -ItemType Directory -Path $temp | Out-Null
try {
    # 2. Survey, versions, checks
    $advVersion = "$(Invoke-Adv 'adv-version.txt' @('-V'))".Trim()
    $census = ConvertFrom-AdvJson (Invoke-Adv "census.json" @("census", $root, "--json"))
    if (-not $census) { throw "adv census failed; is this adv new enough? See $raw" }
    Invoke-Adv "doctor.json" @("doctor", $root, "--json") | Out-Null
    $versionPak = $paks | Where-Object { $_.Name -eq "Version.pak" } | Select-Object -First 1
    if ($versionPak) { Invoke-Adv "version-pak.txt" @("list", $versionPak.FullName, "--long") | Out-Null }

    # 3. Sound banks
    $audio = $null
    if (-not $SkipAudio) {
        $audio = ConvertFrom-AdvJson (Invoke-Adv "audio-scan.json" @("audio", "scan", $root, "--json"))
    }

    # 4. Databases: found by signature in every folder that holds paks, and pack.bin taken from
    # the paks that usually hold it (a new client may have a signature adv does not know yet)
    $dirs = @($paks | ForEach-Object { $_.DirectoryName } | Sort-Object -Unique)
    $i = 0
    foreach ($d in $dirs) {
        $i++
        Invoke-Adv "db-find-$i.txt" @("db", "find", $d, "-o", (Join-Path $temp "$i")) | Out-Null
    }
    foreach ($p in @($paks | Where-Object { $_.Name -match '^(Bin|BaseLoc|System)' } | Sort-Object FullName)) {
        $i++
        Invoke-Adv "db-extract-$i.txt" @("extract", $p.FullName, "--output", (Join-Path $temp "$i\$($p.BaseName)"), "--filter", "*pack.bin") | Out-Null
    }
    # The same database can come from both steps, so it is told apart by pak and entry name.
    # Only pack.bin is read; a 32-bit client also has one small database per map, those are
    # counted but not opened.
    $found = @{}
    foreach ($db in @(Get-ChildItem -LiteralPath $temp -Recurse -File | Sort-Object FullName)) {
        $from = $db.FullName.Substring($temp.Length + 1) -replace '^\d+[\\/]', ''
        $key = $from -replace '[\\/]', '_'
        if (-not $found.ContainsKey($key)) { $found[$key] = [pscustomobject]@{ From = $from; Path = $db.FullName; Bytes = $db.Length } }
    }
    $main = @($found.Keys | Where-Object { $_ -match '_pack\.bin$' } | Sort-Object | ForEach-Object { $found[$_] })
    if (-not $main.Count) { $main = @($found.Values | Sort-Object Bytes -Descending | Select-Object -First 1) }
    $otherCount = $found.Count - $main.Count
    $databases = @()
    $i = 0
    foreach ($db in $main) {
        $i++
        $info = Invoke-Adv "db-$i-info.txt" @("db", "info", $db.Path)
        $entry = [ordered]@{ From = $db.From; Size = ""; Resources = ""; Id = ""; Bits = ""; Layout = ""; Client = ""; Structs = $null; Textures = $null }
        if ($info) {
            if ($info -match 'Inflated size:\s*(\d+)') { $entry.Size = $Matches[1] }
            if ($info -match 'Named resources:\s*(\d+)') { $entry.Resources = $Matches[1] }
            if ($info -match 'Layout: 32-bit; version id (\S+); client: ([^\r\n]+)') {
                $entry.Id = $Matches[1]; $entry.Client = $Matches[2].Trim(); $entry.Bits = "32"; $entry.Layout = "Bits32"
            }
            elseif ($info -match 'Layout: V2 (x86|x64)') {
                $entry.Layout = "V2"
                $entry.Bits = if ($Matches[1] -eq "x86") { "32" } else { "64" }
                if ($info -match 'Version buffer:\s*(\S+)') { $entry.Id = $Matches[1] }
            }
        }
        if ($entry.Layout -eq "V2") {
            $entry.Structs = ConvertFrom-AdvJson (Invoke-Adv "db-$i-summary.json" @("db", "summary", $db.Path, "--json"))
            if ($entry.Bits -eq "64") {
                $entry.Textures = ConvertFrom-AdvJson (Invoke-Adv "db-$i-textures.json" @("db", "textures", $db.Path, "--json"))
            }
        }
        elseif ($entry.Layout -eq "Bits32") {
            Invoke-Adv "db-$i-sound.txt" @("db", "sound", $db.Path) | Out-Null
        }
        $databases += [pscustomobject]$entry
    }

    # 5. Model-texture binding coverage (32-bit databases only)
    $coverage = $null
    if (-not $SkipCoverage -and ($databases | Where-Object { $_.Layout -eq "Bits32" })) {
        $coverage = Invoke-Adv "bind-coverage.txt" @("bind-coverage", $root)
    }
}
finally {
    Remove-Item -LiteralPath $temp -Recurse -Force
}

# 6. Report
$r = New-Object Collections.Generic.List[string]
$gv = $census.game_version
$cv = $census.client_version
$vp = $census.version_pak
$gvText = if ($gv -and $gv.version) { "$($gv.version) ($($gv.tag))" } else { "n/a" }

$r.Add("# Client survey: $Name")
$r.Add("")
$r.Add("- Date: $(Get-Date -Format yyyy-MM-dd); tool: $advVersion")
$r.Add("- Folders ``Mods``, ``Cache`` and ``Logs`` are not counted.")
$r.Add("")
$r.Add("## Rows for the documentation")
$r.Add("")
$r.Add("``docs/SUPPORTED-VERSIONS.md``, Client passports:")
$r.Add("")
$r.Add("| Client | Game version | Files | GB | Paks | Mini | HiRes |")
$r.Add("|---|---|---|---|---|---|---|")
$r.Add("| $Name | $gvText | $($files.Count) | $gb | $($paks.Count) | $mini | $hires |")
$r.Add("")
$dbCell = ($databases | ForEach-Object { "$($_.Size) / $($_.Resources)" }) -join "; "
$pakCell = ($databases | ForEach-Object { $_.From }) -join "; "
$idCell = ($databases | ForEach-Object { $_.Id }) -join "; "
$audioCell = if ($audio) { "$($audio.archives) ark / $($audio.banks) bank / $($audio.streams) stream" } else { "n/a" }
$covCell = "n/a"
if ($coverage -and $coverage -match 'geometries:\s*0\b') {
    $covCell = "not resolved"
}
elseif ($coverage -and $coverage -match 'geometries:\s*(\d+)') {
    $geo = $Matches[1]
    if ($coverage -match 'textures resolved:\s*(\S+)\s*\(([\d.]+%)\)') { $covCell = "$geo geometries / $($Matches[2]) ($($Matches[1]))" }
}
$r.Add("``docs/formats/client-versions.md``, Master inventory:")
$r.Add("")
$r.Add("| Build | game.version | pack.bin in | DB (size / resources) | DB version id | Sound | Hi-res paks | Coverage |")
$r.Add("|---|---|---|---|---|---|---|---|")
$r.Add("| $Name | $gvText | $pakCell | $dbCell | $idCell | $audioCell | $hires | $covCell |")
$r.Add("")

$r.Add("## Version files")
$r.Add("")
foreach ($pair in @(@("Profiles/game.version", $gv), @("Profiles/client.version", $cv), @("Version.pak", $vp))) {
    $value = if ($pair[1]) { ($pair[1] | ConvertTo-Json -Compress) } else { "not found" }
    $r.Add("- $($pair[0]): ``$value``")
}
$r.Add("")

$r.Add("## Content (disk files and archive entries)")
$r.Add("")
$r.Add("Total: $($census.files) files, $([Math]::Round($census.bytes / 1GB, 2)) GB unpacked.")
$r.Add("")
$r.Add("| What | Count |")
$r.Add("|---|---|")
$r.Add("| Textures .(Texture).bin | $(Format-Count $census.types '.(texture).bin') |")
$r.Add("| Hi-res textures .(Texture).hi.bin | $(Format-Count $census.types '.(texture).hi.bin') |")
$r.Add("| Models .(Geometry).bin | $(Format-Count $census.types '.(geometry).bin') |")
$r.Add("| Skeletal animations .(SkeletalAnimation).bin | $(Format-Count $census.types '.(skeletalanimation).bin') |")
$r.Add("| Sound banks .bsb / .fsb | $(Format-Count $census.types '.bsb') / $(Format-Count $census.types '.fsb') |")
$r.Add("| Sound events .bev | $(Format-Count $census.types '.bev') |")
$r.Add("| Video .ogv | $(Format-Count $census.types '.ogv') |")
$r.Add("")
$r.Add("### Every type")
$r.Add("")
$r.Add("| Type | Files | MB |")
$r.Add("|---|---|---|")
foreach ($t in @($census.types | Sort-Object files -Descending)) {
    $r.Add("| $($t.type) | $($t.files) | $([Math]::Round($t.bytes / 1MB, 1)) |")
}
$r.Add("")

if ($audio) {
    $r.Add("## Sound codecs")
    $r.Add("")
    $r.Add("$audioCell; unreadable banks: $($audio.error_count)")
    $r.Add("")
    $r.Add("| Codec mode | Banks | Streams |")
    $r.Add("|---|---|---|")
    foreach ($m in @($audio.modes)) { if ($m) { $r.Add("| $($m.mode) | $($m.banks) | $($m.streams) |") } }
    $r.Add("")
}

$r.Add("## Databases")
$r.Add("")
if ($databases.Count -eq 0) { $r.Add("No database found (see raw\db-find-*.txt).") }
if ($otherCount -gt 0) {
    $r.Add("$otherCount more database(s) (per map and the like) are listed in raw\db-find-*.txt and not opened.")
    $r.Add("")
}
if ($covCell -eq "not resolved") {
    $known = @($databases | Where-Object { $_.Client -eq "unknown client" }).Count
    $why = if ($known) { " The database version id is not one adv knows." } else { "" }
    $r.Add("Model-texture binding coverage is not resolved: adv found no bindings.$why")
    $r.Add("")
}
foreach ($d in $databases) {
    $r.Add("### $($d.From)")
    $r.Add("")
    if (-not $d.Bits) {
        $r.Add("``adv db info`` could not read it (see raw\db-*-info.txt.err).")
        $r.Add("")
        continue
    }
    $r.Add("$($d.Layout) / $($d.Bits)-bit; inflated $($d.Size) bytes; named resources $($d.Resources); version id ``$($d.Id)``")
    $r.Add("")
    if ($d.Structs -and $d.Structs.structs) {
        $r.Add("| Struct type | Resources |")
        $r.Add("|---|---|")
        foreach ($p in ($d.Structs.structs.PSObject.Properties | Sort-Object Value -Descending | Select-Object -First 40)) {
            $r.Add("| $($p.Name) | $($p.Value) |")
        }
        $r.Add("")
    }
    if ($d.Textures -and $d.Textures.textures) {
        foreach ($group in @(@("type", { "$($_.type)" }), @("size", { "$($_.width)x$($_.height)" }))) {
            $r.Add("| Texture $($group[0]) | Count |")
            $r.Add("|---|---|")
            foreach ($g in ($d.Textures.textures | Group-Object $group[1] | Sort-Object Count -Descending | Select-Object -First 20)) {
                $r.Add("| $($g.Name) | $($g.Count) |")
            }
            $r.Add("")
        }
    }
    elseif ($d.Bits -eq "64") {
        $r.Add("``adv`` did not find texture records in this database.")
        $r.Add("")
    }
    elseif ($d.Bits -eq "32") {
        $r.Add("Texture type and size tables are not available: ``adv db textures`` reads 64-bit databases only.")
        $r.Add("")
    }
}

$r.Add("## Problems")
$r.Add("")
if ($problems.Count -eq 0) { $r.Add("None.") } else { foreach ($p in $problems) { $r.Add("- $p") } }

[IO.File]::WriteAllLines((Join-Path $Out "report.md"), $r, $utf8)
Write-Host "Done: $(Join-Path $Out 'report.md')"
if ($problems.Count) { Write-Warning "$($problems.Count) step(s) failed, see the Problems section." }

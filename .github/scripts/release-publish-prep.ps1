# Provenance: CamCraft release workflow contract (#125, #5844).
# Checks the release tag against Cargo.toml and post.exe, builds dist/release-body.md
# from RELEASE_NOTES.md, .github/RELEASE_TEMPLATE.md, commit contributors, and the
# results of the six platform build jobs.
$ErrorActionPreference = 'Stop'

New-Item -ItemType Directory -Force dist | Out-Null

# The Windows job reads the version from the post.exe it built; when
# that job failed, the workspace manifest stands in (pwsh 7 parses
# cargo metadata JSON fine; it was PowerShell 5.1 that did not).
$meta = cargo metadata --no-deps --format-version 1 | ConvertFrom-Json
if ($LASTEXITCODE -ne 0) { throw "cargo metadata exited with $LASTEXITCODE" }
$ver = @($meta.packages | Where-Object { $_.name -eq 'camcraft-post' })[0].version
if (-not $ver) { throw "cannot read camcraft-post's version from cargo metadata" }
if ($env:WIN_VERSION -and $env:WIN_VERSION -ne $ver) {
  throw "post.exe says $env:WIN_VERSION but the manifest says $ver"
}
if ($env:TAG -ne "v$ver") { throw "tag $env:TAG does not name version v$ver" }
$env:CAMCRAFT_VERSION = $ver
if ($env:GITHUB_ENV) {
  "CAMCRAFT_VERSION=$ver" | Out-File -Append -Encoding utf8 $env:GITHUB_ENV
}
Get-ChildItem dist

# The release page shows only this version's notes: RELEASE_NOTES.md
# keeps every release, newest first, separated by a line "---"; the
# body is its first section (user, 2026-11-07: "just what is in that
# specific release").
$lines = @(Get-Content RELEASE_NOTES.md | ForEach-Object { $_.TrimEnd() })
$end = [Array]::IndexOf($lines, '---')
if ($end -lt 0) { throw "RELEASE_NOTES.md has no '---' line: cannot tell this version's notes from the history" }
if ($end -le 1) { throw "RELEASE_NOTES.md has no notes for this version before its first '---'" }
$head = $lines[0].TrimStart([char]0xFEFF)
if ($head -notmatch [regex]::Escape($env:CAMCRAFT_VERSION)) {
  throw "RELEASE_NOTES.md's first section is '$head', not $env:CAMCRAFT_VERSION - update the notes before tagging"
}
# The section without its own '# CamCraft X.Y.Z' title line (the
# template names the version) and without trailing blank lines.
$notes = @($lines[1..($end - 1)])
$notes = ($notes -join "`n").Trim()
if (-not $notes) { throw "RELEASE_NOTES.md's $env:CAMCRAFT_VERSION section is empty" }

# Contributors: the GitHub login of every commit author since the
# previous FEATURE release (the highest vX.Y.0 below this one) - the
# old patch tags were markers that shipped nothing on GitHub, so
# their contributors belong on this page.
$cur = [version]($env:TAG.TrimStart('v'))
$tags = @(gh api "repos/$env:REPO/tags" --paginate --jq '.[].name')
if ($LASTEXITCODE -ne 0) { throw "could not list the repo's tags (gh api exit $LASTEXITCODE)" }
$prev = $tags |
  Where-Object { $_ -match '^v\d+\.\d+\.0$' } |
  Where-Object { [version]($_.TrimStart('v')) -lt $cur } |
  Sort-Object { [version]($_.TrimStart('v')) } | Select-Object -Last 1
$logins = @()
if ($prev) {
  $logins = @(gh api "repos/$env:REPO/compare/$prev...$env:TAG" --paginate `
    --jq '.commits[] | .author.login // empty')
  if ($LASTEXITCODE -ne 0) { throw "could not compare $prev...$env:TAG (gh api exit $LASTEXITCODE)" }
}
$logins = @($logins | Where-Object { $_ -and $_ -notmatch '\[bot\]$' } | Sort-Object -Unique)
$thanks = if ($logins.Count -gt 0) {
  ($logins | ForEach-Object { "- @$_" }) -join "`n"
} else {
  "- everyone who reported, tested and discussed on the issues and on Discord"
}

$body = Get-Content -Raw .github/RELEASE_TEMPLATE.md
foreach ($k in '{{VERSION}}', '{{TAG}}', '{{REPO_URL}}', '{{NOTES}}', '{{CONTRIBUTORS}}') {
  if (-not $body.Contains($k)) { throw ".github/RELEASE_TEMPLATE.md lost its $k placeholder" }
}
$body = $body.Replace('{{VERSION}}', $env:CAMCRAFT_VERSION)
$body = $body.Replace('{{TAG}}', $env:TAG)
$body = $body.Replace('{{REPO_URL}}', "https://github.com/$env:REPO")
$body = $body.Replace('{{NOTES}}', $notes)
$body = $body.Replace('{{CONTRIBUTORS}}', $thanks)

# Every build job that did not succeed (failed, or skipped because
# linux failed) is named on the page; the run itself stays red.
$platforms = [ordered]@{
  'Windows (zip, installer)' = $env:RESULT_WINDOWS
  'Linux (tar.gz, deb, rpm, AppImage)' = $env:RESULT_LINUX
  'macOS Apple Silicon (zip, dmg)' = $env:RESULT_MACOS
  'Arch (pkg.tar.zst)' = $env:RESULT_AUR
  'Snap' = $env:RESULT_SNAP
  'Flatpak' = $env:RESULT_FLATPAK
}
$missing = @($platforms.Keys | Where-Object { $platforms[$_] -ne 'success' })
if ($missing.Count -gt 0) {
  $body = $body.TrimEnd() + "`n`n"
  foreach ($m in $missing) {
    $body += "> Not in this release: $m build did not succeed (job result: $($platforms[$m])) - see [the workflow run]($env:RUN_URL).`n"
  }
}
Set-Content -Encoding utf8 -NoNewline dist/release-body.md -Value $body
Get-Content dist/release-body.md

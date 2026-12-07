# Builds assets/koszalin.json from the Geofabrik extract of Zachodniopomorskie instead of the
# Overpass API (use this when the Overpass servers are overloaded).
# The area and the feature selection come from scripts/query.overpassql.
param([switch]$NoDownload)
$ErrorActionPreference = "Stop"
Set-Location (Split-Path $PSScriptRoot -Parent)
$dir = "target/geofabrik"
$pbf = "$dir/zachodniopomorskie-latest.osm.pbf"
$url = "https://download.geofabrik.de/europe/poland/zachodniopomorskie-latest.osm.pbf"
New-Item -ItemType Directory -Force $dir | Out-Null

if (-not $NoDownload) {
    Write-Host "Downloading $url"
    $headers = @{ "User-Agent" = "gta-pomerania-map-fetch/0.1" }
    Invoke-WebRequest -Uri "$url.md5" -OutFile "$pbf.md5" -Headers $headers -UseBasicParsing
    Invoke-WebRequest -Uri $url -OutFile $pbf -Headers $headers -UseBasicParsing
    $expected = ((Get-Content "$pbf.md5" -Raw) -split '\s+')[0]
    $actual = (Get-FileHash $pbf -Algorithm MD5).Hash.ToLower()
    if ($expected -ne $actual) { throw "Checksum mismatch ($actual, expected $expected)" }
}

# The converter's dependencies need dlltool on the GNU Windows toolchain; fall back to MSVC.
$manifest = "tools/pbf2json/Cargo.toml"
$ErrorActionPreference = "Continue"   # cargo writes to stderr; don't treat that as fatal
cargo build -q --release --manifest-path $manifest 2>&1 | Out-Null
$built = $LASTEXITCODE -eq 0
$ErrorActionPreference = "Stop"
if (-not $built) {
    cargo +stable-x86_64-pc-windows-msvc build -q --release --manifest-path $manifest
    if ($LASTEXITCODE -ne 0) { throw "Building pbf2json failed" }
}
& tools/pbf2json/target/release/pbf2json.exe $pbf assets/koszalin.json --query scripts/query.overpassql
if ($LASTEXITCODE -ne 0) { throw "Conversion failed" }

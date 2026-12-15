# Downloads OpenStreetMap data for Koszalin into assets/koszalin.json.
# Tries several Overpass mirrors and retries with exponential backoff when they are busy.
# The result is one file: the parts a split map from tools/pbf2json has (koszalin-2.json, ...)
# are removed.
Set-Location (Join-Path $PSScriptRoot "..")
$urls = @("https://overpass-api.de/api/interpreter", "https://maps.mail.ru/osm/tools/overpass/api/interpreter", "https://overpass.private.coffee/api/interpreter")
$wait = 30
for ($attempt = 1; $attempt -le 6; $attempt++) {
  foreach ($u in $urls) {
    Write-Host "Attempt ${attempt}: $u"
    curl.exe -sS -m 900 -A "gta-pomerania-map-fetch/0.1" --data-urlencode "data@scripts/query.overpassql" -o assets/koszalin.json.tmp $u
    $head = Get-Content assets/koszalin.json.tmp -TotalCount 3 -ErrorAction SilentlyContinue
    if ($head -match '"version"') { Move-Item -Force assets/koszalin.json.tmp assets/koszalin.json; Remove-Item -ErrorAction SilentlyContinue assets/koszalin-[0-9]*.json; Write-Host "OK"; exit 0 }
  }
  Write-Host "All mirrors busy, retrying in ${wait}s"
  Start-Sleep -Seconds $wait
  $wait *= 2
}
Remove-Item -ErrorAction SilentlyContinue assets/koszalin.json.tmp; Write-Host "All mirrors failed"; exit 1

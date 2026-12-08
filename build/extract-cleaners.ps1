$ErrorActionPreference = "Stop"
$root = "D:\AI\vibecoding\SpaceReclaimer"
$src  = Join-Path $root "docs\upstream-Data.xml"
$out  = Join-Path $root "docs\upstream-cleaners-full.xml"

$bytes = [System.IO.File]::ReadAllBytes($src)
$text  = [System.Text.Encoding]::UTF8.GetString($bytes)
$x = [xml]$text

# The clean/cleanup section is the first Group; find all top-level Item nodes that
# are direct children of the root container(s). We simply take every Item that has
# a Name and whose Level is one of 0/1/2/3 OR that has a General child (real cleaner).
$sb = New-Object System.Text.StringBuilder
$count = 0
foreach ($it in $x.SelectNodes("//Item")) {
    $lv  = $it.Level
    $nm  = $it.Name
    $hasGeneral = ($null -ne $it.General)
    # cleaner item heuristic: has Level attribute 0-3 AND (name starts with # or has General)
    if ($lv -match '^\d$' -and ($nm -like '#*' -or $hasGeneral)) {
        $count++
        [void]$sb.AppendLine("<!-- ===== ITEM #$count  LEVEL=$lv NAME=$nm ===== -->")
        [void]$sb.AppendLine($it.OuterXml)
        [void]$sb.AppendLine("")
    }
}
[void]$sb.AppendLine("TOTAL CLEANER ITEMS: $count")
[System.IO.File]::WriteAllText($out, $sb.ToString(), (New-Object System.Text.UTF8Encoding $false))
Write-Host "Total cleaner items: $count"

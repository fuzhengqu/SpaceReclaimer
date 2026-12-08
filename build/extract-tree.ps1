$ErrorActionPreference = "Stop"
$root = "D:\AI\vibecoding\SpaceReclaimer"
$src  = Join-Path $root "docs\upstream-Data.xml"
$out  = Join-Path $root "docs\upstream-tree.txt"

$bytes = [System.IO.File]::ReadAllBytes($src)
$text  = [System.Text.Encoding]::UTF8.GetString($bytes)
$x = [xml]$text

$sb = New-Object System.Text.StringBuilder
$all = $x.SelectNodes("//Item")
[void]$sb.AppendLine("Total Item nodes: $($all.Count)")

foreach ($it in $all) {
    $lv = if ($it.Level) { $it.Level } else { "?" }
    $ty = if ($it.Type) { $it.Type } else { "" }
    $nm = $it.Name
    $gen = $it.General
    $rp = if ($gen -and $gen.RootPath) { $gen.RootPath } else { "" }
    $pn = if ($gen -and $gen.ProcName) { $gen.ProcName } else { "" }
    $qs = ""
    if ($gen -and $gen.Query) {
        $qnames = @()
        foreach ($q in $gen.Query) { if ($q.Name) { $qnames += $q.Name } }
        $qs = ($qnames -join "|")
    }
    [void]$sb.AppendLine("LV=$lv TYPE=$ty NAME=$nm ROOT=$rp PROC=$pn QUERY=$qs")
}
[System.IO.File]::WriteAllText($out, $sb.ToString(), (New-Object System.Text.UTF8Encoding $false))
Write-Host "done"

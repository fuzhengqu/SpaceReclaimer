# 从 rules\*.rules.xml 提取全部规则的 Id/Name/Description/Warning/Group，输出为 UTF-8 的 TSV。
# 用法: pwsh -NoProfile -File build\extract-rules.ps1
$ErrorActionPreference = 'Stop'
$root = Split-Path -Parent $PSScriptRoot
$rulesDir = Join-Path $root 'rules'
$out = Join-Path $root 'docs\rules-extract.tsv'

Add-Type -AssemblyName System.Xml.Linq
$sb = New-Object System.Text.StringBuilder
foreach ($f in Get-ChildItem $rulesDir -Filter *.rules.xml | Sort-Object Name) {
    $doc = [System.Xml.Linq.XDocument]::Load($f.FullName)
    foreach ($item in $doc.Root.Elements('Item')) {
        $id = $item.Attribute('Id').Value
        $name = [string]$item.Attribute('Name').Value
        $group = $item.Attribute('Group')?.Value
        $level = $item.Attribute('Level').Value
        $cat = $item.Attribute('Category').Value
        $desc = ($item.Element('Description')?.Value ?? '') -replace '\s+', ' '
        $warn = ($item.Element('Warning')?.Value ?? '') -replace '\s+', ' '
        [void]$sb.AppendLine(($id, $level, $cat, $group, $name, $desc, $warn) -join "`t")
    }
}
[System.IO.File]::WriteAllText($out, $sb.ToString(), (New-Object System.Text.UTF8Encoding($false)))
Write-Host "已写出: $out"
Write-Host ("规则总数: " + (($sb.ToString() -split "`n").Count - 1))

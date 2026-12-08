# 由 Languages\_src_<code>.tsv 生成 Languages\<code>.xml 覆盖表。
# TSV 每行: Id \t Name \t Description \t Warning
# 用法: pwsh -NoProfile -File build\gen-languages.ps1
$ErrorActionPreference = 'Stop'
$base = Split-Path -Parent $PSScriptRoot
$langDir = Join-Path $base 'Languages'

# 各语言元数据: 代码 -> 显示名(Ui 文案单独在下方哈希里)
$meta = [ordered]@{
    'zh-Hans' = '简体中文'
    'zh-Hant' = '繁體中文'
    'en'      = 'English'
    'ja'      = '日本語'
    'ru'      = 'Русский'
    'fr'      = 'Français'
}

# 界面固定文案: 键 -> 各语言文本(缺失则回退简体中文)
$ui = [ordered]@{
    'App.Title'        = @{ 'zh-Hans'='空间回收大师'; 'zh-Hant'='空間回收大師'; 'en'='Space Reclaimer'; 'ja'='スペース回収マスター'; 'ru'='Мастер очистки места'; 'fr'='Maître de récupération d''espace' }
    'App.Subtitle'     = @{ 'zh-Hans'='SpaceReclaimer — Windows 空间回收大师'; 'zh-Hant'='SpaceReclaimer — Windows 空間回收大師'; 'en'='SpaceReclaimer — Windows Space Reclamation Master'; 'ja'='SpaceReclaimer — Windows スペース回収マスター'; 'ru'='SpaceReclaimer — мастер очистки места в Windows'; 'fr'='SpaceReclaimer — Maître de récupération d''espace Windows' }
    'Btn.Scan'         = @{ 'zh-Hans'='扫描'; 'zh-Hant'='掃描'; 'en'='Scan'; 'ja'='スキャン'; 'ru'='Сканировать'; 'fr'='Analyser' }
    'Btn.Clean'        = @{ 'zh-Hans'='清理'; 'zh-Hant'='清理'; 'en'='Clean'; 'ja'='クリーン'; 'ru'='Очистить'; 'fr'='Nettoyer' }
    'Btn.Cancel'       = @{ 'zh-Hans'='取消'; 'zh-Hant'='取消'; 'en'='Cancel'; 'ja'='キャンセル'; 'ru'='Отмена'; 'fr'='Annuler' }
    'Col.Level'        = @{ 'zh-Hans'='级别'; 'zh-Hant'='級別'; 'en'='Level'; 'ja'='レベル'; 'ru'='Уровень'; 'fr'='Niveau' }
    'Col.Name'         = @{ 'zh-Hans'='名称'; 'zh-Hant'='名稱'; 'en'='Name'; 'ja'='名前'; 'ru'='Название'; 'fr'='Nom' }
    'Col.Size'         = @{ 'zh-Hans'='大小'; 'zh-Hant'='大小'; 'en'='Size'; 'ja'='サイズ'; 'ru'='Размер'; 'fr'='Taille' }
    'Col.Status'       = @{ 'zh-Hans'='状态'; 'zh-Hant'='狀態'; 'en'='Status'; 'ja'='状態'; 'ru'='Состояние'; 'fr'='État' }
    'Detail.Paths'     = @{ 'zh-Hans'='清理路径 / 项目'; 'zh-Hant'='清理路徑 / 項目'; 'en'='Paths / Items to clean'; 'ja'='クリーン対象のパス / 項目'; 'ru'='Пути / элементы для очистки'; 'fr'='Chemins / éléments à nettoyer' }
    'Detail.Warning'   = @{ 'zh-Hans'='警告'; 'zh-Hant'='警告'; 'en'='Warning'; 'ja'='警告'; 'ru'='Предупреждение'; 'fr'='Avertissement' }
    'Scope.All'        = @{ 'zh-Hans'='整机(所有用户, 需要管理员)'; 'zh-Hant'='整機(所有使用者, 需要管理員)'; 'en'='Whole machine (all users, admin required)'; 'ja'='マシン全体(全ユーザー、管理者が必要)'; 'ru'='Весь компьютер (все пользователи, нужен администратор)'; 'fr'='Machine entière (tous les utilisateurs, admin requis)' }
    'Scope.CurrentUser'= @{ 'zh-Hans'='仅当前用户'; 'zh-Hant'='僅目前使用者'; 'en'='Current user only'; 'ja'='現在のユーザーのみ'; 'ru'='Только текущий пользователь'; 'fr'='Utilisateur actuel uniquement' }
    'Status.Idle'      = @{ 'zh-Hans'='就绪'; 'zh-Hant'='就緒'; 'en'='Ready'; 'ja'='準備完了'; 'ru'='Готово'; 'fr'='Prêt' }
    'Status.Scanning'  = @{ 'zh-Hans'='扫描中…'; 'zh-Hant'='掃描中…'; 'en'='Scanning…'; 'ja'='スキャン中…'; 'ru'='Сканирование…'; 'fr'='Analyse…' }
    'Status.Cleaning'  = @{ 'zh-Hans'='清理中…'; 'zh-Hant'='清理中…'; 'en'='Cleaning…'; 'ja'='クリーン中…'; 'ru'='Очистка…'; 'fr'='Nettoyage…' }
    'Confirm.Title'    = @{ 'zh-Hans'='确认清理'; 'zh-Hant'='確認清理'; 'en'='Confirm cleanup'; 'ja'='クリーンを確認'; 'ru'='Подтвердите очистку'; 'fr'='Confirmer le nettoyage' }
    'Confirm.Body'     = @{ 'zh-Hans'='将清理勾选的项目, 默认送入回收站(可恢复)。是否继续?'; 'zh-Hant'='將清理勾選的項目, 預設送入資源回收筒(可復原)。是否繼續?'; 'en'='Selected items will be cleaned and sent to the Recycle Bin by default (recoverable). Continue?'; 'ja'='選択した項目をクリーンします。既定ではごみ箱へ移動します(復元可能)。続行しますか?'; 'ru'='Выбранные элементы будут очищены и по умолчанию перемещены в Корзину (можно восстановить). Продолжить?'; 'fr'='Les éléments sélectionnés seront nettoyés et placés dans la Corbeille par défaut (récupérables). Continuer ?' }
}

function ConvertTo-XmlText([string]$s) {
    if ($null -eq $s) { return '' }
    $s = $s -replace '&', '&amp;' -replace '<', '&lt;' -replace '>', '&gt;'
    return $s
}

$utf8 = New-Object System.Text.UTF8Encoding($false)

foreach ($code in $meta.Keys) {
    $tsv = Join-Path $langDir "_src_$code.tsv"
    $sb = New-Object System.Text.StringBuilder
    [void]$sb.AppendLine('<?xml version="1.0" encoding="utf-8"?>')
    [void]$sb.AppendLine(('<Language Code="{0}" DisplayName="{1}">' -f $code, (ConvertTo-XmlText $meta[$code])))
    [void]$sb.AppendLine('  <Ui>')
    foreach ($k in $ui.Keys) {
        $val = $ui[$k]
        $text = if ($val.ContainsKey($code)) { $val[$code] } else { $val['zh-Hans'] }
        [void]$sb.AppendLine(('    <String Key="{0}" Value="{1}" />' -f $k, (ConvertTo-XmlText $text)))
    }
    [void]$sb.AppendLine('  </Ui>')
    [void]$sb.AppendLine('  <Items>')
    if (Test-Path $tsv) {
        foreach ($line in [System.IO.File]::ReadAllLines($tsv, [System.Text.Encoding]::UTF8)) {
            if ($line.Trim() -eq '') { continue }
            $p = $line -split "`t"
            $id = $p[0]; $name = if ($p.Count -gt 1) { $p[1] } else { '' }
            $desc = if ($p.Count -gt 2) { $p[2] } else { '' }
            $warn = if ($p.Count -gt 3) { $p[3] } else { '' }
            [void]$sb.Append(('    <Item Id="{0}" Name="{1}">' -f $id, (ConvertTo-XmlText $name)))
            if ($desc -ne '') { [void]$sb.Append(('<Description>{0}</Description>' -f (ConvertTo-XmlText $desc))) }
            if ($warn -ne '') { [void]$sb.Append(('<Warning>{0}</Warning>' -f (ConvertTo-XmlText $warn))) }
            [void]$sb.AppendLine('</Item>')
        }
    }
    [void]$sb.AppendLine('  </Items>')
    [void]$sb.AppendLine('</Language>')

    $out = Join-Path $langDir "$code.xml"
    [System.IO.File]::WriteAllText($out, $sb.ToString(), $utf8)
    Write-Host "已写出: $out"
}

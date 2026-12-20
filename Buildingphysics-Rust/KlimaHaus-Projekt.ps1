#requires -Version 5.1
# Only a registered workbook already opened by the operator in Excel.
# Never opens, saves or closes a workbook or changes Excel security settings.
[CmdletBinding()]
param(
    [Parameter(Mandatory)][string]$Projekt,
    [Parameter(Mandatory)][string]$ProjektSHA256,
    [Parameter(Mandatory)][string]$Plan,
    [Parameter(Mandatory)][string]$PlanSHA256,
    [Parameter(Mandatory)][ValidateSet('Pruefen','Eintragen','LeerPruefen','Export','Import','ImportMitText')][string]$Aktion,
    [string]$Abgleich,
    [string]$AbgleichSHA256,
    [string]$Projektstand,
    [string]$ProjektstandSHA256,
    [switch]$Fortschritt
)
$ErrorActionPreference='Stop'
Set-StrictMode -Version Latest
# Windows PowerShell 5.1 can round a JSON decimal a second time on the way
# to Excel. New plans carry the original binary64 bits inside the verified
# SHA-256 payload. Always check the numeric token before using those bits.
function Get-KlimaHausPlanNumber {
    param($Document,[string]$Address,[double]$Value)
    if ([double]::IsNaN($Value) -or [math]::Abs($Value) -ge 1e15) {throw "Zahl / Numero $Address"}
    $column=$Document.PSObject.Properties['Zahlen64']
    if ($null -eq $column) {return $Value} # prior plans
    if ($null -eq $column.Value) {throw 'Zahlen64'}
    $item=$column.Value.PSObject.Properties[$Address]
    if ($null -eq $item -or $item.Name -cne $Address -or $item.Value -isnot [string] -or
        $item.Value -cnotmatch '^[0-9A-F]{16}$') {throw "Zahlen64 $Address"}
    $bytes=[BitConverter]::GetBytes([Convert]::ToUInt64($item.Value,16))
    $exact=[BitConverter]::ToDouble($bytes,0)
    if ([double]::IsNaN($exact) -or [math]::Abs($exact) -ge 1e15 -or
        [math]::Abs($exact-$Value) -gt [math]::Max(1e-28, 1e-15*[math]::Abs($exact))) {
        throw "Zahlen64 $Address"
    }
    return $exact
}
# Test the running Excel engine, not its product name. Two sessions
# with the same build can expose different worksheet functions.
function Assert-KlimaHausLookup($Application) {
    $ok = $false
    try {
        $v = $Application.WorksheetFunction.XLookup(17, [double[]]@(17), [double[]]@(137))
        $ok = $v -is [double] -and $v -eq 137
    } catch { $ok = $false }
    if (!$ok) {
        throw 'XLOOKUP - XVERWEIS ist in dieser Excel-Sitzung nicht verfuegbar. Excel-Version und Aktivierung pruefen. / CERCA.X non disponibile in questa sessione di Excel. Verificare versione e attivazione.'
    }
}
function Write-TransferProgress([string]$step,[int]$done,[int]$count) {
    if (!$Fortschritt) {return}
    if ($done -ne 0 -and $done -ne $count -and ($done % 5) -ne 0) {return}
    try {
        [Console]::Out.WriteLine("KH-STATUS $step $done $count")
        [Console]::Out.Flush()
    } catch { }
}
function Read-VerifiedJson([string]$file,[string]$fingerprint) {
    $source=Get-Item -LiteralPath $file
    if ($source.Length -gt 32MB -or $source.FullName.StartsWith('\\')) { throw 'JSON' }
    $bytes=[IO.File]::ReadAllBytes($source.FullName)
    $sha=[Security.Cryptography.SHA256]::Create()
    try { $h=[BitConverter]::ToString($sha.ComputeHash($bytes)).Replace('-','') } finally { $sha.Dispose() }
    if ($h -ne $fingerprint) { throw 'JSON SHA-256' }
    return [Text.Encoding]::UTF8.GetString($bytes) | ConvertFrom-Json
}
function Get-ProjectHash([string]$Path=$target.FullName) {
    $stream=[IO.File]::Open($Path,'Open','Read','ReadWrite')
    try {
        $sha=[Security.Cryptography.SHA256]::Create()
        try {return [BitConverter]::ToString($sha.ComputeHash($stream)).Replace('-','')}
        finally {$sha.Dispose()}
    } finally {$stream.Dispose()}
}
$target=Get-Item -LiteralPath $Projekt
$base=Join-Path ([Environment]::GetFolderPath('MyDocuments')) 'CasaClima\ProCasaClima\project'
if ($target.Extension -ne '.xlsm' -or $target.FullName.StartsWith('\\') -or
    $target.Directory.Parent.FullName -ne $base -or
    $target.Directory.Name -notmatch ('^'+[regex]::Escape($target.BaseName)+'_[0-9a-f]{8}-(?:[0-9a-f]{4}-){3}[0-9a-f]{12}$') -or
    $target.LinkType -or $target.Directory.Parent.Attributes -band [IO.FileAttributes]::ReparsePoint -or
    $target.Attributes -band [IO.FileAttributes]::ReparsePoint -or
    $target.Directory.Attributes -band [IO.FileAttributes]::ReparsePoint -or
    $target.Name -match "['!\[\]]" -or (Get-ProjectHash) -ne $ProjektSHA256) {
    throw 'Registriertes Projekt pruefen / Verificare progetto nel launcher'
}
$inputDoc=Read-VerifiedJson $Plan $PlanSHA256
$textImport=$Aktion -eq 'ImportMitText'
$importing=$Aktion -eq 'Import' -or $textImport
$snapshot=$null
if ($Projektstand -or $ProjektstandSHA256) {
    if ($Aktion -cnotin 'Pruefen','Export' -or !$Projektstand -or $ProjektstandSHA256 -notmatch '^[a-f0-9]{64}$') {
        throw 'XLSM - Projektstand / Versione'
    }
    $snapshot=Read-VerifiedJson $Projektstand $ProjektstandSHA256
    if (!$snapshot) {throw 'XLSM - Projektstand / Versione'}
}
if ($importing) {
    if ($inputDoc.schema -cne 'kionov.klimahaus.excel-import/1' -or $inputDoc.Layout -cne 'excel' -or
        $inputDoc.Ziel -cne $target.BaseName -or $inputDoc.Vorlage -ne $ProjektSHA256 -or
        $inputDoc.Modell -notmatch '^[a-f0-9]{64}$' -or $inputDoc.Version -ne '1.3.7' -or
        !$inputDoc.Variante -or $inputDoc.Eingaben.'Allg. Daten - dati generali!E13' -cne $inputDoc.Variante) {
        throw 'IMPORTA - XLSX und Projekt pruefen / Verificare XLSX e progetto'
    }
} elseif ($inputDoc.Version -ne '1.3.7' -or (!$snapshot -and $inputDoc.Eingaben.'Allg. Daten - dati generali!E13' -cne $target.BaseName)) {
    throw 'Projektname und Variante pruefen / Verificare nome e variante'
}
$fill=$Aktion -in 'Eintragen','LeerPruefen' -or $importing
$check=Read-VerifiedJson $Abgleich $AbgleichSHA256
if ($fill) {
    if ($check.schema -ne 'kionov.klimahaus.empty/1' -or $check.model_sha256 -ne $inputDoc.Modell -or
        $check.source_sha256 -ne $ProjektSHA256 -or $check.template_sha256 -ne $inputDoc.Vorlage -or
        $check.variant -cne $inputDoc.Variante) {throw 'Leeres Projekt / Progetto vuoto'}
} else {
    if ($check.schema -ne 'kionov.klimahaus.compare/1' -or $check.model_sha256 -ne $inputDoc.Modell -or
        $check.source_sha256 -ne $ProjektSHA256 -or $check.template_sha256 -ne $inputDoc.Vorlage -or
        $check.variant -cne $inputDoc.Variante -or $check.project -cne $inputDoc.Projekt -or
        $check.annual_complete -ne $true -or $check.deviations -ne 0 -or $check.extra.Count -ne 0 -or $check.results.Count -lt 1) {throw 'Abgleich / Confronto'}
}
Add-Type @'
using System;
using System.Runtime.InteropServices;
using System.Text;
public class KhProject{
 public delegate bool Iter(IntPtr h, IntPtr x);
 [DllImport("user32.dll")] public static extern bool EnumWindows(Iter fn, IntPtr p);
 [DllImport("user32.dll")] public static extern bool EnumChildWindows(IntPtr h,Iter fn, IntPtr p);
 [DllImport("user32.dll",CharSet=CharSet.Unicode)] public static extern int GetWindowText(IntPtr h,StringBuilder t,int n);
 [DllImport("user32.dll",CharSet=CharSet.Unicode)] public static extern int GetClassName(IntPtr h,StringBuilder t,int n);
 [DllImport("user32.dll")] public static extern int GetWindowThreadProcessId(IntPtr h,out int process);
 [DllImport("user32.dll")] public static extern bool IsWindowVisible(IntPtr h);
 [DllImport("oleacc.dll")] public static extern int AccessibleObjectFromWindow(IntPtr hwnd,uint id,ref Guid iid,[MarshalAs(UnmanagedType.IDispatch)] out object obj);
 public static string title(IntPtr h){StringBuilder a=new StringBuilder(512);GetWindowText(h,a,512);return a.ToString();}
 public static string cls(IntPtr h){StringBuilder a=new StringBuilder(256);GetClassName(h,a,256);return a.ToString();}
 public static int pid(IntPtr h){int p;GetWindowThreadProcessId(h,out p);return p;}
 public static object excel(IntPtr h){
   IntPtr win=IntPtr.Zero;
   EnumChildWindows(h,(p,x)=>{if(cls(p)=="EXCEL7"){win=p;return false;}return true;},IntPtr.Zero);
   if(win==IntPtr.Zero)return null;
   Guid iid=new Guid("00020400-0000-0000-C000-000000000046");
   object item; int rc=AccessibleObjectFromWindow(win,0xFFFFFFF0,ref iid,out item);
   if(rc!=0)Marshal.ThrowExceptionForHR(rc);return item;
 }
}
'@

Write-TransferProgress open 0 0
$candidates=[Collections.Generic.List[object]]::new()
[void][KhProject]::EnumWindows({
    param($h,$data)
    if ([KhProject]::cls($h) -eq 'XLMAIN' -and [KhProject]::IsWindowVisible($h) -and
        [KhProject]::title($h).IndexOf($target.BaseName,[StringComparison]::OrdinalIgnoreCase) -ge 0) {
        $p=Get-Process -Id ([KhProject]::pid($h)) -ErrorAction SilentlyContinue
        if ($p -and $p.ProcessName -eq 'EXCEL') {
            $window=[KhProject]::excel($h)
            if ($window) {
                foreach($wb in $window.Application.Workbooks) {
                    if ($wb.FullName -eq $target.FullName -and !$wb.ReadOnly -and $window.Hwnd -eq $wb.Windows.Item(1).Hwnd) { $candidates.Add($wb) }
                }
            }
        }
    }
    return $true
},0)
if ($candidates.Count -ne 1) { throw 'Mappe im Launcher oeffnen / Aprire il progetto nel launcher' }
$book=$candidates[0]
$excel=$book.Application
$sheet=$book.Worksheets.Item('Allg. Daten - dati generali')
if ($book.AutoSaveOn -or !$book.VBASigned -or $sheet.Range('K4').Value2 -ne '1.3.7' -or
    !$excel.Ready -or !$excel.EnableEvents -or $excel.CalculationState -ne 0) {
    throw 'Excel 1.3.7, Signatur und AutoSpeichern pruefen / Verificare Excel, firma e salvataggio automatico'
}
Assert-KlimaHausLookup $excel
function Get-ProjectCell([string]$key) {
    if ($key -cnotmatch '^[^!\[\]?:*\\/]{1,31}![A-Z]{1,3}[1-9][0-9]{0,6}$') { throw 'Adresse / Indirizzo' }
    $name,$cell=$key.Split('!')
    return $book.Worksheets.Item([string]$name).Range($cell)
}
function Test-SameValue($actual,$wanted,[double]$tol) {
    if ($null -eq $wanted) {return ($null -eq $actual -or ($actual -is [string] -and $actual.Length -eq 0))}
    if ($null -eq $actual) {return $false}
    if ($wanted -is [string]) {return ($actual -is [string] -and $actual -ceq $wanted)}
    if ($wanted -is [bool]) {return ($actual -is [bool] -and $actual -eq $wanted)}
    return ($actual -is [double] -and [math]::Abs($actual-[double]$wanted) -le ($tol + 1e-10*[math]::Abs([double]$wanted)))
}
# IMPORTA keeps the source title in E13 while the new launcher project has a
# different path. Allow only the two read/compare operations, with a second
# independent input snapshot bound to the exact on-disk file and comparison.
function Assert-RegisteredComparison($State) {
    $title=$inputDoc.Eingaben.'Allg. Daten - dati generali!E13'
    if ($Aktion -cnotin 'Pruefen','Export' -or $fill -or $title -isnot [string] -or
        [string]::IsNullOrWhiteSpace($title) -or $title -ceq $target.BaseName -or
        $State.schema -cne 'kionov.klimahaus.registered/1' -or
        $State.launcher -cne $target.BaseName -or $State.title -cne $title -or
        $State.source_sha256 -cne $check.source_sha256 -or $State.source_sha256 -ne $ProjektSHA256 -or
        $State.source_sha256 -eq $inputDoc.Vorlage -or $State.template_sha256 -cne $check.template_sha256 -or
        $State.model_sha256 -cne $check.model_sha256 -or $State.input_sha256 -cne $check.input_sha256 -or
        $State.project -cne $check.project -or $State.variant -cne $check.variant -or
        $State.areas -isnot [array] -or $State.areas.Count -lt 1 -or $State.areas.Count -gt 93 -or
        $State.values -isnot [array] -or $State.values.Count -ne 29752 -or
        $check.PSObject.Properties['input_changes'] -or !$check.annual_complete -or
        $check.deviations -ne 0 -or $check.extra.Count -ne 0 -or $check.results.Count -lt 1 -or
        !$check.structure.sheets_equal -or !$check.structure.date_system_equal) {
        throw 'XLSM - Projekt und Stand / Progetto e versione'
    }
    $totals=$check.cells.total
    if ($totals.evaluated -ne 811598 -or $totals.changed -ne 0 -or $totals.additional_formula -ne 0 -or
        $totals.missing_formula -ne 0 -or $totals.missing_cache -ne 0 -or $totals.engine_errors -ne 0) {
        throw 'XLSM - Formeln / Formule'
    }
}
function Assert-RegisteredSession($State) {
    if ($book.FullName -ine $target.FullName -or !$book.VBASigned -or $book.ReadOnly -or $book.AutoSaveOn -or
        $book.Worksheets.Count -ne 93 -or $book.Sheets.Count -ne 98 -or $book.Windows.Count -ne 1 -or
        !$book.Windows.Item(1).Visible -or !$excel.Ready -or !$excel.EnableEvents -or !$excel.DisplayAlerts -or
        !$excel.Interactive -or $excel.CalculationState -ne 0 -or $excel.Calculation -ne -4105 -or
        $sheet.Range('K4').Value2 -cne '1.3.7' -or $sheet.Range('E13').Value2 -cne $State.title -or
        $sheet.Range('E13').HasFormula -or (Get-ProjectHash) -ne $State.source_sha256) {
        throw 'XLSM - Geoeffnete Mappe pruefen / Verificare la cartella aperta'
    }
}
function Confirm-RegisteredInputs($State) {
    Assert-RegisteredSession $State
    $seen=[Collections.Generic.HashSet[string]]::new([StringComparer]::OrdinalIgnoreCase)
    $n=0
    $general=$false
    foreach($group in $State.areas) {
        $page=$book.Worksheets.Item([string]$group.name)
        if ($page.Name -cne $group.name -or !$seen.Add($page.Name) -or
            $group.last -cnotmatch '^[A-Z]{1,3}[1-9][0-9]{0,6}$') {throw 'Blatt / Foglio'}
        $area=$page.Range(('A1:'+$group.last))
        if ($area.CountLarge -lt 2 -or $area.CountLarge -gt 2000000) {throw 'Bereich / Intervallo'}
        $data=$area.Value2
        $r=0
        $c=0
        foreach ($index in $group.cells) {
            $row=[int]$index[0]
            $col=[int]$index[1]
            if ($row -lt 1 -or $col -lt 1 -or $n -ge 29752 -or $row -lt $r -or
                ($row -eq $r -and $col -le $c)) {throw 'Reihenfolge / Ordine'}
            $r=$row
            $c=$col
            $wanted=$State.values[$n]
            $have=$data.GetValue($r,$c)
            if (($null -eq $wanted) -ne ($null -eq $have) -or !(Test-SameValue $have $wanted 1e-8)) {
                $addr=$page.Cells.Item($r,$c).Address().Replace('$','')
                throw "Eingabe / Dato $($page.Name)!$addr"
            }
            if ($page.Name -ceq 'Allg. Daten - dati generali' -and $r -eq 13 -and $c -eq 5) {
                if ($wanted -cne $State.title) {throw 'E13'}
                $general=$true
            }
            $n++
        }
    }
    if ($n -ne 29752 -or !$general) {throw 'Eingaben / Dati'}
    Assert-RegisteredSession $State
}
function Set-ProjectValue($cell,$value) {
    if ($null -eq $value) {$cell.Value2=$null}
    elseif ($value -is [string]) {$cell.Value2=[string]$value}
    elseif ($value -is [bool]) {$cell.Value2=[bool]$value}
    else {$cell.Value2=[double]$value}
}
# Avoid hundreds of full Excel recalculations on dense tables.
# A rectangular write is allowed only for a contiguous run of entire,
# changing rows. Sparse plans, merged cells and defaults use the single
# cell path. Record each cell for the same verification and rollback.
function Set-ProjectRows([string]$name,[string]$columns,[int]$first,[int]$limit) {
    $width=$columns.Length
    $row=$first
    :rows while ($row -le $limit) {
        foreach ($col in $columns.ToCharArray()) {
            $k="$name!$col$row"
            if (!$changes.Contains($k) -or $null -eq $changes[$k] -or
                (Test-SameValue $old[$k] $changes[$k] 1e-8)) {break rows}
        }
        $row++
    }
    $height=$row-$first
    if ($height -lt 2) {return}
    $range="$($columns[0])$first`:$($columns[$width-1])$($row-1)"
    $block=$book.Worksheets.Item($name).Range($range)
    if ($block.CountLarge -ne $width*$height -or $block.MergeCells -ne $false -or
        $block.HasFormula -ne $false -or $block.Locked -ne $false) {return}
    $values=$block.Value2
    $matrix=[Array]::CreateInstance([object],[int[]]@($height,$width))
    $keys=[Collections.Generic.List[string]]::new()
    for ($i=0;$i -lt $height;$i++) {
        for ($j=0;$j -lt $width;$j++) {
            $k="$name!$($columns[$j])$($first+$i)"
            $value=$changes[$k]
            if (!(Test-SameValue ($values.GetValue(($i+1),($j+1))) $old[$k] 1e-8)) {throw "Stand / Revisione $k"}
            if ($value -isnot [string] -and $value -isnot [bool]) {$value=[double]$value}
            $matrix.SetValue($value,$i,$j)
            $keys.Add($k)
        }
    }
    if ($excel.ActiveWorkbook.FullName -ne $target.FullName) {throw 'Projekt / Progetto'}
    $written.AddRange($keys)
    $block.Value2=$matrix
    foreach ($k in $keys) {$packed[$k]=$true}
}
# Column H of the investment sheet contains formulas. Build the two
# editable strips separately and never include a gap or a subtotal.
function Set-ProjectRuns([string]$name,[string]$columns,[int]$first,[int]$limit) {
    for ($i=$first;$i -lt $limit;$i++) {
        $key="$name!$($columns[0])$i"
        if ($changes.Contains($key) -and !$packed.ContainsKey($key)) {
            Set-ProjectRows $name $columns $i $limit
        }
    }
}
function Assert-ImportSource {
    if ($textImport) {
        $original=Get-Item -LiteralPath $inputDoc.Original
        if ($original.Extension -ine '.xlsm' -or $original.FullName.StartsWith('\\') -or
            $original.Length -gt 64MB -or $original.Attributes -band [IO.FileAttributes]::ReparsePoint -or
            $original.Directory.Attributes -band [IO.FileAttributes]::ReparsePoint -or
            (Get-ProjectHash $original.FullName) -ne $inputDoc.Texte.original_sha256) {
            throw 'Original geaendert / Originale modificato'
        }
    }
    # The operator still selects the file in ProCasaClima's native dialog.
    # This guard binds the request to the source reviewed in the app.
    $source=Get-Item -LiteralPath $inputDoc.XLSX
    $installed=Get-Item -LiteralPath (Join-Path (Split-Path -Parent $base) 'template\ProCasaClima 2022 V.1.3.7.xlsm')
    if ($source.Extension -ine '.xlsx' -or $source.FullName.StartsWith('\\') -or
        $source.Length -gt 64MB -or $source.Attributes -band [IO.FileAttributes]::ReparsePoint -or
        $source.Directory.Attributes -band [IO.FileAttributes]::ReparsePoint -or
        $installed.Attributes -band [IO.FileAttributes]::ReparsePoint -or
        (Get-FileHash -LiteralPath $installed.FullName -Algorithm SHA256).Hash -ne $ProjektSHA256 -or
        (Get-FileHash -LiteralPath $source.FullName -Algorithm SHA256).Hash -ne $inputDoc.Modell -or
        (Get-ProjectHash) -ne $ProjektSHA256) {
        throw 'Quelle oder Projekt geaendert / Origine o progetto modificato'
    }
}
function Invoke-ProjectImport {
    Assert-ImportSource
    $buttons=@(foreach($b in $sheet.Shapes) {
        $label=try{$b.TextFrame.Characters().Text}catch{""}
        if ($label -match '^\s*IMPORTA\s*$' -and $b.OnAction -ceq "'$($book.Name)'!Import_Click") {$b.OnAction}
    })
    if ($buttons.Count -ne 1 -or $book.ReadOnly -or !$book.VBASigned -or $book.AutoSaveOn -or
        $book.FullName -ine $target.FullName -or $excel.ActiveWorkbook.FullName -ine $target.FullName -or
        !$excel.Ready -or !$excel.DisplayAlerts -or !$excel.Interactive -or !$excel.EnableEvents -or
        $excel.CalculationState -ne 0 -or $null -ne $sheet.Range('E13').Value2) {
        throw 'IMPORTA - Leeres Projekt in Excel aktivieren / Attivare il progetto vuoto in Excel'
    }
    Write-TransferProgress import 0 0
    try {[void]$excel.Run($buttons[0])}
    catch {throw 'IMPORTA in Excel pruefen. Signierte Makros des Projekts erforderlich. / Controllare IMPORTA e le macro firmate del progetto in Excel.'}
    if ($book.FullName -ine $target.FullName -or $excel.ActiveWorkbook.FullName -ine $target.FullName -or
        $sheet.Range('E13').Value2 -cne $inputDoc.Variante -or $excel.CalculationState -ne 0) {
        throw 'Abbruch oder anderes Projekt. Import in Excel pruefen. / Operazione annullata o progetto diverso. Controllare in Excel.'
    }
    Assert-ImportSource
    $verifiedCount=Confirm-ImportInputs $false
    if ($textImport) {Complete-ImportTexts}
    Write-Output "IMPORTA - $verifiedCount Eingaben geprueft / dati verificati"
}
function Confirm-ImportInputs([bool]$after) {
    $textCount=0
    $read=0
    $wrong=0
    $first=''
    $verified=@{}
    Write-TransferProgress verify 0 $changes.Count
    foreach($group in $check.sheets.PSObject.Properties) {
        $page=$book.Worksheets.Item([string]$group.Name)
        $values=$page.Range([string]$group.Value.area).Value2
        foreach($item in $group.Value.cells) {
            $key="$($group.Name)!$($item[0])"
            $have=$values.GetValue([int]$item[1],[int]$item[2])
            if (!$changes.Contains($key)) {
                if ($textImport) {
                    if ($texts.Contains($key)) {
                        $matchesText=Test-ImportText $key $texts[$key]
                        if ($after -and !$matchesText) {throw "Text / Testo $key"}
                        $textCount++
                    } elseif (!(Test-SameValue $have $item[3] 1e-8)) {
                        throw "IMPORTA - Eingabe / Dato $key"
                    }
                }
                continue
            }
            $verified.Add($key,$true)
            if (!(Test-SameValue $have $changes[$key] 1e-8)) {
                if ($wrong -eq 0) {$first=$key}
                $wrong++
            }
            $read++
        }
        Write-TransferProgress verify $read $changes.Count
    }
    if ($read -ne $changes.Count -or $wrong) {
        throw "IMPORTA - $wrong Abweichungen / differenze - $first. In Excel pruefen / Verificare in Excel"
    }
    if ($textImport -and $textCount -ne $texts.Count) {throw 'P6 / C12 / F12'}
    return $read
}
# ImportMitText is a separate, explicit action for an untouched launcher
# copy. All editable cells and the 154 original results must agree before
# filling any text. The macro, the original and the disk file stay untouched.
function Assert-TextSession {
    if (!$textImport -or $book.ReadOnly -or !$book.VBASigned -or $book.AutoSaveOn -or
        $book.FullName -ine $target.FullName -or $excel.ActiveWorkbook.FullName -ine $target.FullName -or
        !$excel.Ready -or !$excel.DisplayAlerts -or !$excel.Interactive -or !$excel.EnableEvents -or
        $excel.CalculationState -ne 0 -or $excel.Calculation -ne -4105 -or $book.Saved -or
        $sheet.Range('E13').Value2 -cne $inputDoc.Variante -or $sheet.Range('K4').Value2 -cne '1.3.7') {
        throw 'IMPORTA - In Excel pruefen, noch nicht speichern / Verificare in Excel prima di salvare'
    }
}
function Read-ImportTexts {
    $data=$inputDoc.Texte
    if ($data.export_sha256 -cne $inputDoc.Modell -or $data.project -cne $inputDoc.Variante -or
        $data.original_sha256 -notmatch '^[a-f0-9]{64}$' -or $data.original_sha256 -eq $ProjektSHA256 -or
        $data.empty -isnot [array] -or $data.empty.Count -gt 2 -or
        @($data.results.PSObject.Properties).Count -ne 154) {throw 'Original / Originale'}
    $plan=[ordered]@{}
    foreach ($pair in $data.labels.PSObject.Properties) {
        $key=$pair.Name
        $label=$pair.Value
        if ($key -cnotmatch '^([1-9]|[12][0-9]|30)!P6$' -or
            $label -isnot [string] -or [string]::IsNullOrWhiteSpace($label) -or
            $label.Length -gt 2048 -or $label -match '^\s*[=+@''-]|[\x00-\x1f]' -or
            !$changes.Contains($key.Replace('!P6','!AG6')) -or $changes.Contains($key)) {throw "P6 $key"}
        $plan.Add($key,$label)
    }
    foreach ($key in $data.empty) {
        if ($key -cnotin 'Allg. Daten - dati generali!C12','Allg. Daten - dati generali!F12' -or
            $changes.Contains($key)) {throw 'C12 / F12'}
        $plan.Add($key,'')
    }
    if ($plan.Count -lt 1 -or $plan.Count -gt 32) {throw 'P6 / C12 / F12'}
    return $plan
}
function Test-ImportText([string]$key,[string]$wanted) {
    $cell=Get-ProjectCell $key
    $shape=$cell.MergeArea.Address().Replace('$','')
    $expected=if ($key.EndsWith('!P6')) {'P6:V7'} elseif ($key.EndsWith('!C12')) {'C12:D12'} else {'F12:G12'}
    if ($cell.HasFormula -ne $false -or $cell.Locked -ne $false -or $cell.MergeCells -ne $true -or
        $shape -cne $expected) {throw "Zelle / Cella $key"}
    if ($expected -ceq 'P6:V7') {
        $codeKey=$key.Replace('!P6','!AG6')
        $code=(Get-ProjectCell $codeKey).Value2
        if ($code -isnot [double] -or $code -lt 1 -or $code -gt 50 -or $code -ne [Math]::Truncate($code) -or
            $code -ne $changes[$codeKey] -or
            $book.Worksheets.Item('Faktoren, Tabellen').Range('B'+(29+[int]$code)).Value2 -cne $wanted) {
            throw "Typcode / Codice $codeKey"
        }
    }
    $value=$cell.Value2
    $used=$excel.WorksheetFunction.CountA($cell.MergeArea)
    if ($null -eq $value -and $used -eq 0) {return $false}
    if ($value -isnot [string] -or $value -cne $wanted -or $used -ne 1) {throw "Belegt / Occupato $key"}
    return $true
}
function Assert-ImportResults {
    $count=0
    Write-TransferProgress results 0 154
    foreach ($result in $inputDoc.Texte.results.PSObject.Properties) {
        $key=$result.Name
        $cell=Get-ProjectCell $key
        if ($null -eq $result.Value -or $cell.HasFormula -ne $true -or
            !(Test-SameValue $cell.Value2 $result.Value 1e-8)) {throw "Ergebnis / Risultato $key"}
        $count++
        Write-TransferProgress results $count 154
    }
    if ($count -ne 154) {throw 'Kennwerte / Risultati'}
}
function Complete-ImportTexts {
    Assert-TextSession
    Assert-ImportResults
    foreach ($key in $texts.Keys) { [void](Test-ImportText $key $texts[$key]) }
    Assert-ImportSource
    $edited=[Collections.Generic.List[string]]::new()
    try {
        $i=0
        Write-TransferProgress fill 0 $texts.Count
        foreach ($key in $texts.Keys) {
            Assert-TextSession
            $value=$texts[$key]
            if (!(Test-ImportText $key $value)) {
                $cell=Get-ProjectCell $key
                $edited.Add($key)
                # A literal empty string and a cleared cell calculate differently.
                if ($value.Length) {$cell.Value2=$value} else {$cell.Value2="'"}
            }
            if (!(Test-ImportText $key $value)) {throw "Text / Testo $key"}
            $i++
            Write-TransferProgress fill $i $texts.Count
        }
        Write-TransferProgress calculate 0 0
        for ($i=0; $i -lt 100 -and $excel.CalculationState -ne 0; $i++) {Start-Sleep -Milliseconds 250}
        Assert-TextSession
        [void](Confirm-ImportInputs $true)
        Assert-ImportResults
        Assert-TextSession
        Assert-ImportSource
        Write-Output "IMPORTA-TEXT $($texts.Count) $($edited.Count) 154"
    } catch {
        $failure=$_
        $unreverted=$false
        for ($i=$edited.Count-1;$i -ge 0;$i--) {
            Write-TransferProgress rollback ($edited.Count-1-$i) $edited.Count
            try {
                Assert-TextSession
                $key=$edited[$i]
                if (Test-ImportText $key $texts[$key]) {
                    $cell=Get-ProjectCell $key
                    [void]$cell.MergeArea.ClearContents()
                    if (Test-ImportText $key $texts[$key]) {throw 'Text'}
                }
            } catch {$unreverted=$true}
        }
        if ($unreverted) {throw "Excel ohne Speichern schliessen / Chiudere senza salvare - $failure"}
        throw $failure
    }
}
$changes=[ordered]@{}
foreach($pair in $inputDoc.Eingaben.PSObject.Properties) {
    $k=$pair.Name
    $value=$pair.Value
    if ($value -is [string]) {
        if ($value -match '^\s*[=+@-]' -or $value.Length -gt 2048 -or $value -match '[\x00-\x09\x0b-\x1f]') {throw "Text / Testo $k"}
    } elseif ($null -ne $value -and $value -isnot [bool]) {
        if ($value -isnot [double] -and $value -isnot [int] -and $value -isnot [long] -and $value -isnot [decimal]) {throw "Zahl / Numero $k"}
        $value=Get-KlimaHausPlanNumber $inputDoc $k $value
    }
    $changes.Add($k,$value)
}
if ($changes.Count -gt 50000 -or $changes.Count -lt 1) { throw 'Felder / Campi' }
$texts=$null
if ($textImport) {
    $texts=Read-ImportTexts
    if ($excel.Calculation -ne -4105) {throw 'Automatische Berechnung / Calcolo automatico'}
}
if ($snapshot) {
    Assert-RegisteredComparison $snapshot
    Confirm-RegisteredInputs $snapshot
}
$written=[Collections.Generic.List[string]]::new()
$old=@{}
try {
    if ($fill) {
        # Opening a new 1.3.7 copy recalculates it and can clear Saved.
        # Only an untouched launcher copy can take this path. Check every
        # input against the file, including those absent from our plan.
        $fresh=$ProjektSHA256 -eq $inputDoc.Vorlage
        if ((!$book.Saved -and !$fresh) -or $excel.ActiveWorkbook.FullName -ne $target.FullName) {
            throw 'Leeres gespeichertes Projekt aktivieren / Attivare il progetto vuoto salvato'
        }
        $initial=@{}
        $total=0
        $n=0
        $list=@($check.sheets.PSObject.Properties)
        Write-TransferProgress sheets 0 $list.Count
        foreach ($group in $list) {
            $name=$group.Name
            $area=$group.Value.area
            if ($area -cnotmatch '^A1:[A-Z]{1,3}[1-9][0-9]{0,6}$') {throw 'Bereich / Area'}
            $block=$book.Worksheets.Item([string]$name).Range([string]$area)
            if ($block.CountLarge -gt 2000000 -or $block.CountLarge -lt 2){throw 'Bereich / Area'}
            $values=$block.Value2
            foreach($item in $group.Value.cells){
                $key="$name!$($item[0])"
                $have=$values.GetValue([int]$item[1],[int]$item[2])
                $total++
                if (!(Test-SameValue $have $item[3] 1e-8)) {
                    throw "In Excel geaendert / Modificato in Excel $key"
                }
                if ($changes.Contains($key)) { $initial.Add($key,$have) }
            }
            $n++
            Write-TransferProgress sheets $n $list.Count
        }
        if ($initial.Count -ne $changes.Count) {throw 'Eingabefelder / Campi di input'}
        foreach ($area in 'aussen-ext!C8:L107','T-diff!C8:F38','Fenster-finestre!A47:I197',"T$([char]252)ren-porte!B15:G45","T$([char]252)ren-porte!B62:G92") {
            $name,$range=$area.Split('!')
            foreach($item in $book.Worksheets.Item($name).Range($range).Value2) {
                if ($null -ne $item -and $item -isnot [string] -or $item -is [string] -and $item.Length -gt 0) {throw "Belegt / Occupato $area"}
            }
        }
        $n=0
        Write-TransferProgress check 0 $changes.Count
        foreach ($key in $changes.Keys) {
            $cell=Get-ProjectCell $key
            if ($cell.HasFormula -or $cell.Locked -or $cell.Cells.Count -ne 1) {throw "Gesperrt / Bloccato $key"}
            $old[$key]=$cell.Value2
            if (!(Test-SameValue $old[$key] $initial[$key] 1e-8)) {throw "In Excel geaendert / Modificato in Excel $key"}
            $n++
            Write-TransferProgress check $n $changes.Count
        }
        if ((!$book.Saved -and !$fresh) -or $excel.ActiveWorkbook.FullName -ne $target.FullName -or
            (Get-ProjectHash) -ne $ProjektSHA256) {throw 'Projektstand / Revisione'}
        if ($importing) {
            Invoke-ProjectImport
            return
        }
        if ($Aktion -eq 'LeerPruefen') {
            Write-Output "Excel 1.3.7 - $total - $($changes.Count) Felder / campi"
            return
        }
        $n=0
        $packed=@{}
        $tried=@{}
        Write-TransferProgress fill 0 $changes.Count
        foreach ($key in $changes.Keys) {
            $name=$key.Split('!')[0]
            if (!$tried.ContainsKey($name)) {
                $tried[$name]=$true
                switch -CaseSensitive ($name) {
                    'aussen-ext' {Set-ProjectRows $name 'CDEFGHIJKL' 8 107}
                    'Fenster-finestre' {Set-ProjectRows $name 'BCDEFGHI' 47 197}
                    'Betrieb-Esercizio' {Set-ProjectRuns $name 'EFGHIJKLMN' 7 158}
                    'Investition-Investimento' {
                        Set-ProjectRuns $name 'EFG' 7 158
                        Set-ProjectRuns $name 'I' 7 158
                    }
                    'Gesamtkosten-Costi globali' {
                        Set-ProjectRuns $name 'E' 45 54
                        Set-ProjectRuns $name 'GHIJKL' 45 54
                    }
                }
            }
            if (!$packed.ContainsKey($key)) {
                $cell=Get-ProjectCell $key
                if (!(Test-SameValue $cell.Value2 $old[$key] 1e-8)) {throw "Stand / Revisione $key"}
                if (!(Test-SameValue $cell.Value2 $changes[$key] 1e-8)) {
                    $written.Add($key)
                    Set-ProjectValue $cell $changes[$key]
                }
            }
            $n++
            Write-TransferProgress fill $n $changes.Count
        }
        Write-TransferProgress calculate 0 0
        $book.Worksheets.Item('Zusamm-riepilogo').Calculate()
    }
    $n=0
    Write-TransferProgress verify 0 $changes.Count
    foreach($key in $changes.Keys) {
        $cell=Get-ProjectCell $key
        if ($cell.HasFormula -or !(Test-SameValue $cell.Value2 $changes[$key] 1e-8)) {throw "Eingabe / Input $key"}
        $n++
        Write-TransferProgress verify $n $changes.Count
    }
    if ($Aktion -eq 'Eintragen') {
        Write-Output "Excel 1.3.7 - $($changes.Count) Felder / campi"
        return
    }
    if ($check.fields -ne $changes.Count) { throw 'Abgleich / Confronto' }
    $n=0
    Write-TransferProgress results 0 $check.results.Count
    foreach ($r in $check.results) {
        $cell=Get-ProjectCell $r.cell
        if (!$r.equal -or !$cell.HasFormula -or !(Test-SameValue $cell.Value2 $r.reference 1e-7)) {throw "Ergebnis / Risultato $($r.cell)"}
        $n++
        Write-TransferProgress results $n $check.results.Count
    }
    if ($snapshot) {Confirm-RegisteredInputs $snapshot}
    $buttons=@(foreach($b in $sheet.Shapes) {
        $label=try{$b.TextFrame.Characters().Text}catch{""}
        if ($label -match '^\s*(ESPORTA|EXPORT|EXPORTIEREN)\s*$' -and $b.OnAction -eq "'$($book.Name)'!Run_Project_Sofware") {$b.OnAction}
    })
    if ($buttons.Count -ne 1 -or (Get-ProjectHash) -ne $ProjektSHA256) {throw 'ProCasaClima 1.3.7 - Export'}
    Write-Output "$($inputDoc.Variante) $($changes.Count) $($check.results.Count)"
    if ($Aktion -eq 'Export') {
        $book.Activate()
        if ($excel.ActiveWorkbook.FullName -ne $target.FullName -or $excel.CalculationState -ne 0) {throw 'Excel'}
        if ($snapshot) {Assert-RegisteredSession $snapshot}
        Write-TransferProgress dialog 0 0
        try {[void]$excel.Run($buttons[0])}
        catch {throw 'Export in Excel pruefen. Signierte Makros der Mappe muessen freigegeben sein. / Verificare in Excel le macro firmate del progetto.'}
    }
} catch {
    $errorRecord=$_
    $failed=$false
    for ($i=$written.Count-1;$i -ge 0;$i--) {
        Write-TransferProgress rollback ($written.Count-1-$i) $written.Count
        $key=$written[$i]
        try {
            $cell=Get-ProjectCell $key
            if (Test-SameValue $cell.Value2 $changes[$key] 1e-8) {Set-ProjectValue $cell $old[$key]}
            if (!(Test-SameValue $cell.Value2 $old[$key] 1e-8)) {$failed=$true}
        } catch {$failed=$true}
    }
    if ($failed) {throw "Excel ohne Speichern schliessen / Chiudere senza salvare - $errorRecord"}
    throw $errorRecord
}

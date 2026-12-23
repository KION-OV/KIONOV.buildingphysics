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
# Both adapters resolve the same local resource. Only the macro-disabled
# read-only draft needs a write to E:F. In the Launcher, VBA loads the hours.
function Get-KlimaHausStationHours($Document,[string]$Directory) {
    $record=$Document.PSObject.Properties['Stundenklima']
    if ($null -eq $record) {return}
    $name=$record.Value.source.station
    $digest=$record.Value.source.sha256
    $height=[double]$record.Value.correction_m
    if ($name -isnot [string] -or $name.Length -gt 100 -or $name -cne $name.Trim() -or
        $name -cnotmatch "^[\p{L} '-]+$" -or $name -eq 'User' -or
        $digest -cnotmatch '^[a-f0-9]{64}$' -or [double]::IsNaN($height) -or
        [math]::Abs($height) -gt 19000 -or $Directory.StartsWith('\\')) {throw 'Klima / Clima'}
    $file=Get-Item -LiteralPath (Join-Path $Directory "clima_$name.csv")
    if ($file.Length -gt 2MB -or $file.Attributes -band [IO.FileAttributes]::ReparsePoint -or
        $file.Directory.Attributes -band [IO.FileAttributes]::ReparsePoint) {throw 'Klima / Clima'}
    $raw=[IO.File]::ReadAllBytes($file.FullName)
    $sha=[Security.Cryptography.SHA256]::Create()
    try { $actual=[BitConverter]::ToString($sha.ComputeHash($raw)).Replace('-','') } finally { $sha.Dispose() }
    if ($actual -ne $digest) {throw 'Klima / Clima - SHA256'}
    $rows=[Array]::CreateInstance([object],[int[]]@(8760,2))
    $reader=[IO.StringReader]::new([Text.Encoding]::UTF8.GetString($raw).TrimStart([char]0xfeff))
    $culture=[Globalization.CultureInfo]::InvariantCulture
    $month=1
    try {
        for ($i=0;$i -lt 8760;$i++) {
            $line=$reader.ReadLine()
            $n=$i+1
            if ($n -in 744,1440,2184,2904,3648,4368,5112,5856,6576,7320,8040) {$month++}
            if ($null -eq $line) {throw 'Klima / Clima - 8760'}
            $v=$line.Split(';')
            if ($v.Length -ne 26 -or $v[0] -cne [string]$month -or $v[1] -cne [string]$n) {throw "Klima / Clima - $n"}
            $a=[double]::Parse($v[2].Replace(',','.'),[Globalization.NumberStyles]::Float,$culture)
            $b=[double]::Parse($v[3].Replace(',','.'),[Globalization.NumberStyles]::Float,$culture)
            if ([double]::IsNaN($a) -or [double]::IsNaN($b) -or [math]::Abs($a) -gt 100 -or
                $b -lt -0.01 -or $b -gt 0.1) {throw "Klima / Clima - $n"}
            $rows[$i,0]=$a-0.0065*$height
            $rows[$i,1]=$b
        }
        if ($null -ne $reader.ReadLine()) {throw 'Klima / Clima - 8760'}
    } finally { $reader.Dispose() }
    return ,$rows
}
function Assert-KlimaHausStationHours($Expected,$Cells) {
    if ($Cells.CountLarge -ne 17520 -or $Cells.Locked -ne $false -or
        $Cells.HasFormula -ne $false -or $Cells.MergeCells -ne $false) {throw 'Klima / Clima - E34:F8793'}
    $values=$Cells.Value2
    for ($i=0;$i -lt 8760;$i++) {
        for ($j=0;$j -lt 2;$j++) {
            $v=$values.GetValue(($i+1),($j+1))
            if ($v -isnot [double] -or [double]::IsNaN($v) -or [math]::Abs(($v - $Expected.GetValue($i,$j))) -gt 1e-11) {
                throw "Klima / Clima - $($i+1) / 8760 - Standort und Makros pruefen / Verificare localita e macro"
            }
        }
    }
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
 [DllImport("user32.dll")] public static extern bool IsWindowEnabled(IntPtr h);
 [DllImport("user32.dll")] public static extern bool IsIconic(IntPtr h);
 [DllImport("user32.dll")] static extern bool IsChild(IntPtr parent,IntPtr h);
 [DllImport("user32.dll",CharSet=CharSet.Unicode)] static extern bool PostMessage(IntPtr h,uint msg,IntPtr key,IntPtr arg);
 public static IntPtr grid(IntPtr main){
   IntPtr win=IntPtr.Zero;int count=0;
   EnumChildWindows(main,(p,x)=>{
     if(cls(p)=="EXCEL7" && IsWindowVisible(p)){win=p;count++;}
     return true;
   },IntPtr.Zero);
   if(count!=1)throw new InvalidOperationException("Excel - B6");
   return win;
 }
 // No global keystrokes or clipboard. Only the worksheet in this Excel
 // window receives plain characters, Return or Delete.
 public static void edit(IntPtr main,IntPtr win,int process,string name,bool commit){
   if(cls(main)!="XLMAIN" || cls(win)!="EXCEL7" || !IsChild(main,win) || pid(main)!=process || pid(win)!=process ||
      IsIconic(main) || !IsWindowVisible(main) || !IsWindowVisible(win) || !IsWindowEnabled(main) || !IsWindowEnabled(win))
       throw new InvalidOperationException("Excel - B6");
   if(!commit){
     foreach(char ch in name)if(char.IsControl(ch) || !PostMessage(win,258,(IntPtr)ch,(IntPtr)1))
       throw new InvalidOperationException("Excel - B6");
     return;
   }
   int scan=name.Length==0?0x01530001:0x001C0001;
   IntPtr key=(IntPtr)(name.Length==0?46:13);
   if(!PostMessage(win,256,key,(IntPtr)scan) || !PostMessage(win,257,key,(IntPtr)(scan|unchecked((int)0xc0000000))))
       throw new InvalidOperationException("Excel - B6");
 }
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
function Assert-ProjectCalculationSession {
    # CalculateFullRebuild acts on the entire Excel instance.
    if ($excel.Workbooks.Count -ne 1 -or $excel.ProtectedViewWindows.Count -ne 0 -or
        $excel.ActiveWorkbook.FullName -ine $target.FullName -or $book.FullName -ine $target.FullName -or
        !$book.VBASigned -or $book.ReadOnly -or $book.AutoSaveOn -or !$excel.Interactive -or
        !$excel.EnableEvents -or !$excel.DisplayAlerts -or $excel.Calculation -ne -4105) {
        throw 'Nur das Projekt in dieser Excel-Instanz oeffnen und automatisch berechnen. / Aprire solo il progetto in questa istanza di Excel con calcolo automatico.'
    }
}
function Invoke-ProjectCalculation([int]$TimeoutSeconds=180) {
    Assert-ProjectCalculationSession
    [void]$excel.CalculateFullRebuild()
    $stop=[DateTime]::UtcNow.AddSeconds($TimeoutSeconds)
    while (!$excel.Ready -or $excel.CalculationState -ne 0) {
        if ([DateTime]::UtcNow -ge $stop) {
            throw 'Excel hat die Berechnung nicht abgeschlossen. / Excel non ha completato il calcolo.'
        }
        Start-Sleep -Milliseconds 250
    }
    Assert-ProjectCalculationSession
}
function Select-ExportButton([object[]]$Controls,[int]$ExcelId) {
    $matched=@($Controls | Where-Object {
        $_.Current.ProcessId -eq $ExcelId -and !$_.Current.IsOffscreen -and
        $_.Current.ClassName -ceq 'NetUIRibbonButton' -and
        $_.Current.Name -in 'Esporta','Export','Exportieren'
    })
    if (!$matched.Count) {return $null}
    if ($matched.Count -ne 1 -or !$matched[0].Current.IsEnabled) {throw 'Excel - Esporta'}
    return $matched[0]
}
function Get-ProjectExportCommand {
    # The 1.3.7 ribbon and worksheet have distinct callbacks. Look only in
    # the active workbook's own ProCasaClima tab, never in the spreadsheet.
    $main=[IntPtr]$book.Windows.Item(1).Hwnd
    if ([KhProject]::cls($main) -cne 'XLMAIN' -or ![KhProject]::IsWindowVisible($main) -or
        $main -ne [IntPtr]$excel.ActiveWindow.Hwnd) {throw 'Excel - Esporta'}
    $excelId=[KhProject]::pid($main)
    Add-Type -AssemblyName UIAutomationClient
    Add-Type -AssemblyName UIAutomationTypes
    $root=[System.Windows.Automation.AutomationElement]::FromHandle($main)
    if (!$root -or $root.Current.ProcessId -ne $excelId -or $root.Current.ClassName -cne 'XLMAIN') {
        throw 'Excel - Esporta'
    }
    $groupName=[System.Windows.Automation.PropertyCondition]::new(
        [System.Windows.Automation.AutomationElement]::NameProperty,'ProCasaClima 2022')
    $direct=[System.Windows.Automation.TreeScope]::Children
    $nested=[System.Windows.Automation.TreeScope]::Descendants
    $groups=@(foreach($pane in $root.FindAll($direct,[System.Windows.Automation.Condition]::TrueCondition)) {
        if ($pane.Current.ProcessId -ne $excelId -or $pane.Current.ClassName -cnotin 'EXCEL2','EXCEL;','NetUIHWND') {continue}
        foreach($group in $pane.FindAll($nested,$groupName)) {
            if ($group.Current.ProcessId -eq $excelId -and !$group.Current.IsOffscreen -and
                $group.Current.ClassName -ceq 'NetUIOrderedGroup') {$group}
        }
    })
    if (!$groups.Count) {return $null}
    if ($groups.Count -ne 1 -or !$groups[0].Current.IsEnabled) {throw 'Excel - Esporta'}
    $buttonClass=[System.Windows.Automation.PropertyCondition]::new(
        [System.Windows.Automation.AutomationElement]::ClassNameProperty,'NetUIRibbonButton')
    $button=Select-ExportButton @($groups[0].FindAll($nested,$buttonClass)) $excelId
    if (!$button) {return $null}
    if ($button.Current.ControlType -ne [System.Windows.Automation.ControlType]::Button) {throw 'Excel - Esporta'}
    return $button.GetCurrentPattern([System.Windows.Automation.InvokePattern]::Pattern)
}
function Invoke-ProjectExport($Command,[string]$Macro) {
    if ($Macro -cne "'$($book.Name)'!Run_Project_Sofware") {throw 'Excel - Esporta'}
    # Do not retry after an invocation. Excel can open its dialog before
    # returning an error, and the user may already be choosing a folder.
    try {
        if ($null -ne $Command) {
            [void]$Command.Invoke()
        } else {
            [void]$excel.Run($Macro)
        }
    } catch {
        $code='0x{0:X8}' -f $_.Exception.GetBaseException().HResult
        throw "Excel $code - Exportdialog pruefen. ProCasaClima 2022 > Esporta verwenden. / Verificare la finestra di Excel e usare ProCasaClima 2022 > Esporta."
    }
}
function Get-ProjectCell([string]$key) {
    if ($key -cnotmatch '^[^!\[\]?:*\\/]{1,31}![A-Z]{1,3}[1-9][0-9]{0,6}$') { throw 'Adresse / Indirizzo' }
    $name,$cell=$key.Split('!')
    # Excel may briefly return no Worksheet or Range during a large
    # preflight. Retry the lookup only, never a write or an Office command.
    for ($attempt=0;$attempt -lt 3;$attempt++) {
        if ($attempt) {
            Start-Sleep -Milliseconds 120
            if (!$excel.Ready -or $book.FullName -ine $target.FullName -or
                $excel.ActiveWorkbook.FullName -ine $target.FullName) {break}
        }
        try {
            $tab=$book.Worksheets.Item([string]$name)
            if ($null -ne $tab) {
                $range=$tab.Range($cell)
                if ($null -ne $range) {return $range}
            }
        } catch {
            throw "Excel - Zelle / Cella $key - $($_.Exception.Message)"
        }
    }
    throw "Excel - Zelle nicht erreichbar / Cella non disponibile - $key"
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
# A sorted JSON object can start with T-diff!C10 while rows 8 and 9 are
# still empty. Enter the floor table from its first row and finish a row
# before its successor. Set the climate station before its elevation
# correction. Preserve every other key and the original plan.
function Get-ProjectWriteKeys {
    $keys=@($changes.Keys)
    $positions=@(for ($i=0; $i -lt $keys.Count; $i++) {
        if ($keys[$i] -cmatch '^T-diff![C-F]([89]|[12][0-9]|3[0-8])$') {$i}
    })
    if ($positions.Count) {
        $i=0
        foreach ($row in 8..38) {
            foreach ($col in 'C','D','E','F') {
                $key="T-diff!$col$row"
                if ($changes.Contains($key)) {
                    $keys[$positions[$i]]=$key
                    $i++
                }
            }
        }
        if ($i -ne $positions.Count) {throw 'T-diff'}
    }
    # Resolve each reference against complete walls. A label with missing
    # geometry or an earlier window can trigger the VBA circular reference
    # warning before Excel accepts the next edit.
    $wallKeys=@(foreach ($row in 8..107) {
        foreach ($col in 'D','E','F','G','H','I','J','K','L') {
            $key="aussen-ext!$col$row"
            if ($changes.Contains($key)) {$key}
        }
    })
    $labels=@(foreach ($row in 8..107) {
        $key="aussen-ext!C$row"
        if ($changes.Contains($key)) {$key}
    })
    $walls=$wallKeys+$labels
    if ($walls.Count) {
        $inserted=$false
        $keys=@(foreach ($key in $keys) {
            $wall=$key -cmatch '^aussen-ext![C-L]([89]|[1-9][0-9]|10[0-7])$'
            if (!$inserted -and ($wall -or $key -cmatch '^Fenster-finestre!')) {
                $walls
                $inserted=$true
            }
            if (!$wall) {$key}
        })
        if (!$inserted -or $keys.Count -ne $changes.Count) {throw 'aussen-ext'}
    }
    $site="Objektdaten - dati dell'oggetto!"
    $positions=@(for ($i=0; $i -lt $keys.Count; $i++) {
        if ($keys[$i] -cmatch "^Objektdaten - dati dell'oggetto!(G18|I1[5-7])$") {$i}
    })
    $i=0
    foreach ($address in 'I15','I16','I17','G18') {
        if ($changes.Contains($site+$address)) {
            $keys[$positions[$i]]=$site+$address
            $i++
        }
    }
    return $keys
}
# 1.3.7 name handlers call Application.Undo. Direct
# Value2 assignment does not create an Excel undo entry (VBA error 1004).
function Get-StructureAddress([string]$key) {
    if ($key -cmatch '^([1-9]|[12][0-9]|30)!B6$') {return '$B$6'}
    if ($key -cmatch '^T-diff!C([89]|[12][0-9]|3[0-8])$') {return '$C$'+$Matches[1]}
    if ($key -cmatch '^aussen-ext!C([89]|[1-9][0-9]|10[0-7])$') {return '$C$'+$Matches[1]}
}
function Assert-StructureName($cell,[string]$key,$value) {
    $name=$changes[$key]
    $address=Get-StructureAddress $key
    $merged=$address -ceq '$B$6'
    $shape=if ($merged) {'$B$6:$O$7'} else {$address}
    if ($name -isnot [string] -or [string]::IsNullOrWhiteSpace($name) -or
        $name.Length -gt 2048 -or $name -match '^\s*[=+@''-]|[\x00-\x1f\x7f-\x9f]' -or
        !$old.Contains($key) -or $null -ne $old[$key] -or
        !$address -or $cell.HasFormula -ne $false -or $cell.Locked -ne $false -or $cell.MergeCells -ne $merged -or
        $cell.MergeArea.Address() -cne $shape) {throw "Excel - $key"}
    if ($null -eq $value) {
        if ($cell.Value2 -cne $name) {throw "Excel - B6 - $key"}
    } elseif ($value -cne $name -or $null -ne $cell.Value2) {throw "Excel - B6 - $key"}
}
function Assert-StructureSelection([string]$key) {
    $address=Get-StructureAddress $key
    $shape=if ($address -ceq '$B$6') {'$B$6:$O$7'} else {$address}
    if (!$address -or $excel.ActiveSheet.Name -cne $key.Split('!')[0] -or $excel.ActiveCell.Address() -cne $address -or
        $excel.Selection.Address() -cne $shape -or $excel.CutCopyMode -ne 0) {throw "Excel - $key"}
}
function Assert-StructureDisplay([int]$windowId) {
    if (!$excel.Ready -or !$excel.DisplayFormulaBar -or $excel.CutCopyMode -ne 0 -or
        $excel.ActiveWindow.WindowState -eq -4140 -or $excel.ActiveWindow.Hwnd -ne $windowId) {
        throw 'Excel - B6 - Fenster und Bearbeitungsleiste einblenden / Mostrare la finestra e la barra della formula'
    }
}
function Send-StructureName($cell,[string]$key,$value) {
    Assert-ProjectCalculationSession
    Assert-StructureDisplay $book.Windows.Item(1).Hwnd
    $main=[IntPtr]$excel.ActiveWindow.Hwnd
    $grid=[KhProject]::grid($main)
    $excelId=[KhProject]::pid($main)
    [void]$cell.Worksheet.Activate()
    [void]$cell.Select()
    Add-Type -AssemblyName UIAutomationClient
    Add-Type -AssemblyName UIAutomationTypes
    $root=[System.Windows.Automation.AutomationElement]::FromHandle($main)
    $filter=[System.Windows.Automation.PropertyCondition]::new(
        [System.Windows.Automation.AutomationElement]::AutomationIdProperty,'FormulaBar')
    $bar=$root.FindFirst([System.Windows.Automation.TreeScope]::Descendants,$filter)
    if (!$bar -or $bar.Current.ProcessId -ne $excelId -or $bar.Current.IsOffscreen -or
        $bar.Current.ClassName -cne 'XLFormulaBarEditor') {throw 'Excel - B6 - Bearbeitungsleiste / Barra della formula'}
    $pattern=$bar.GetCurrentPattern([System.Windows.Automation.TextPattern]::Pattern)
    Assert-ProjectCalculationSession
    Assert-StructureSelection $key
    Assert-StructureName $cell $key $value
    if ($main -ne [IntPtr]$excel.ActiveWindow.Hwnd -or !$excel.Ready -or
        $pattern.DocumentRange.GetText(2049) -cne [string]$cell.Value2) {throw "Excel - B6 - $key"}
    if ($null -ne $value) {
        [KhProject]::edit($main,$grid,$excelId,$value,$false)
        $stop=[DateTime]::UtcNow.AddSeconds(12)
        do {
            Start-Sleep -Milliseconds 80
            $pattern=$bar.GetCurrentPattern([System.Windows.Automation.TextPattern]::Pattern)
            if ([DateTime]::UtcNow -gt $stop) {throw "Excel - B6 - $key"}
        } until ($pattern.DocumentRange.GetText(2049) -ceq $value)
    }
    [KhProject]::edit($main,$grid,$excelId,[string]$value,$true)
    $stop=[DateTime]::UtcNow.AddSeconds(30)
    $noticeStop=[DateTime]::UtcNow.AddSeconds(180)
    do {
        Start-Sleep -Milliseconds 120
        if (![KhProject]::IsWindowEnabled($main)) {
            # Do not dismiss an unknown dialog or start a rollback against
            # an unavailable window. Let the operator inspect it first.
            Write-TransferProgress notice 0 0
            while (![KhProject]::IsWindowEnabled($main)) {
                if ([KhProject]::pid($main) -ne $excelId -or [DateTime]::UtcNow -gt $noticeStop) {
                    throw "Excel - Meldung / Avviso - $key"
                }
                Start-Sleep -Milliseconds 250
            }
            Assert-ProjectCalculationSession
            if ($excel.ActiveWindow.Hwnd -ne $main.ToInt32()) {throw "Excel - $key"}
            $stop=[DateTime]::UtcNow.AddSeconds(30)
        }
        if ([DateTime]::UtcNow -gt $stop) {throw "Excel - $key"}
    } until ($excel.Ready -and $excel.CalculationState -ne 1 -and (Test-SameValue $cell.Value2 $value 0))
    Assert-ProjectCalculationSession
}
# The elevation callback reads the active sheet. A different sheet can
# leave Excel with manual calculation after VBA error 52 or 53.
function Select-ProjectHeight($cell) {
    Assert-ProjectCalculationSession
    [void]$cell.Worksheet.Activate()
    [void]$cell.Select()
    Assert-ProjectCalculationSession
    if ($excel.ActiveSheet.Name -cne "Objektdaten - dati dell'oggetto" -or
        $excel.ActiveCell.Address() -cne '$G$18' -or $excel.Selection.Address() -cne '$G$18' -or
        $cell.MergeCells -ne $false -or $cell.HasFormula -ne $false -or $cell.Locked -ne $false) {
        throw 'Excel - G18'
    }
}
function Set-ProjectValue($cell,$value,[string]$key) {
    if (Get-StructureAddress $key) {
        Assert-StructureName $cell $key $value
        Send-StructureName $cell $key $value
        if ($cell.HasFormula -or !(Test-SameValue $cell.Value2 $value 0)) {throw "Excel - B6 - $key"}
        return
    }
    if ($key -ceq "Objektdaten - dati dell'oggetto!G18") {
        Select-ProjectHeight $cell
        $prior=if ($null -eq $value) {$changes[$key]} else {$old[$key]}
        if (!(Test-SameValue $cell.Value2 $prior 1e-8)) {throw 'Excel - G18'}
    }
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
# IMPORTA can keep the blank project's weather even when the location
# fields agree. A partial or manually changed series must stop the action.
function Test-ImportStationReload($Expected,$Before,$Cells) {
    if ($Cells.CountLarge -ne 17520 -or $Cells.Locked -ne $false -or
        $Cells.HasFormula -ne $false -or $Cells.MergeCells -ne $false -or
        $Before.GetLength(0) -ne 8760 -or $Before.GetLength(1) -ne 2) {throw 'Klima / Clima - E34:F8793'}
    $after=$Cells.Value2
    $same=$true
    $original=$true
    for ($i=0;$i -lt 8760;$i++) {
        for ($j=0;$j -lt 2;$j++) {
            $v=$after.GetValue(($i+1),($j+1))
            $previous=$Before.GetValue(($i+1),($j+1))
            if ($v -isnot [double] -or $previous -isnot [double] -or
                [double]::IsNaN($v) -or [double]::IsNaN($previous) -or
                [double]::IsInfinity($v) -or [double]::IsInfinity($previous)) {throw 'Klima / Clima'}
            if ($v -ne $previous) {$same=$false}
            if ([math]::Abs($v-$Expected.GetValue($i,$j)) -gt 1e-11) {$original=$false}
            if (!$original -and !$same) {throw 'Klima / Clima - IMPORTA - Excel'}
        }
    }
    return !$original
}
function Confirm-ImportStation($Before,$Slab=$null) {
    Assert-TextSession
    Assert-ImportSource
    Assert-ProjectCalculationSession
    $data=$inputDoc.Texte.weather
    $current=Get-ProjectCell $heightKey
    $station=Get-ProjectCell "Objektdaten - dati dell'oggetto!AA37"
    if ($station.HasFormula -ne $true -or $station.Value2 -cne $data.source.station -or
        $current.Value2 -isnot [double] -or $current.Value2 -ne $changes[$heightKey]) {
        throw 'Klima / Clima - IMPORTA - G18'
    }
    $range=$book.Worksheets.Item('Clima Provinz (h)').Range('E34:F8793')
    $reload=Test-ImportStationReload $hours $Before $range
    if ($reload) {
        # Trigger ProCasaClima's own site selection. No weather or formula
        # cell is written by KIONOV. The entered offset must remain identical.
        Write-TransferProgress calculate 0 0
        Select-ProjectHeight $current
        Assert-TextSession
        if ($current.Value2 -isnot [double] -or $current.Value2 -ne $changes[$heightKey]) {
            throw 'Klima / Clima - G18'
        }
        $current.Value2=[double]$changes[$heightKey]
        Invoke-ProjectCalculation
        Assert-TextSession
        [void](Confirm-ImportInputs $false $Slab)
    }
    Assert-KlimaHausStationHours $hours $range
    Assert-ImportSource
    Assert-TextSession
    if ($reload) {return 'RELOADED'}
    return 'MATCHED'
}
function Invoke-ProjectImport {
    Assert-ImportSource
    $slab=if ($textImport) {Read-ImportSlab}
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
    $beforeStation=$null
    if ($textImport -and $null -ne $hours) {
        Assert-ProjectCalculationSession
        $beforeStation=$book.Worksheets.Item('Clima Provinz (h)').Range('E34:F8793').Value2
    }
    Write-TransferProgress import 0 0
    try {[void]$excel.Run($buttons[0])}
    catch {throw 'IMPORTA in Excel pruefen. Signierte Makros des Projekts erforderlich. / Controllare IMPORTA e le macro firmate del progetto in Excel.'}
    if ($book.FullName -ine $target.FullName -or $excel.ActiveWorkbook.FullName -ine $target.FullName -or
        $sheet.Range('E13').Value2 -cne $inputDoc.Variante -or $excel.CalculationState -ne 0) {
        throw 'Abbruch oder anderes Projekt. Import in Excel pruefen. / Operazione annullata o progetto diverso. Controllare in Excel.'
    }
    Assert-ImportSource
    $verifiedCount=Confirm-ImportInputs $false $slab
    if ($textImport) {
        if ($null -ne $hours) {$mode=Confirm-ImportStation $beforeStation $slab}
        Complete-ImportTexts $hours $slab
        if ($null -ne $hours) {Write-Output "IMPORTA-CLIMA 8760 $mode"}
    }
    Write-Output "IMPORTA - $verifiedCount Eingaben geprueft / dati verificati"
}
function Confirm-ImportInputs([bool]$after,$Slab=$null) {
    $textCount=0
    $slabCount=0
    if ($null -ne $Slab) {
        $done=Test-ImportSlabComplete $Slab
        if (!$textImport -or ($after -and !$done)) {throw 'F2'}
    }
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
            if ($null -ne $Slab -and $Slab.Fields.Contains($key)) {
                $slabCount++
                $wanted=if ($done) {$Slab.Fields[$key]} elseif ($key -cmatch '!(G6|G7)$') {[double]2}
                if ($null -eq $wanted -and $null -ne $have -or !(Test-SameValue $have $wanted 0)) {throw "F2 - $key"}
                if ($changes.Contains($key)) {
                    $verified.Add($key,$true)
                    $read++
                }
                continue
            }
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
    if ($null -ne $Slab -and $slabCount -ne $Slab.Fields.Count) {throw 'F2'}
    return $read
}
# ImportMitText is a separate, explicit action for an untouched launcher
# copy. Verify every editable cell and all 154 readings at each stage.
# The macro, the original and the disk file stay untouched.
function Assert-TextSession {
    if (!$textImport -or $book.ReadOnly -or !$book.VBASigned -or $book.AutoSaveOn -or
        $book.FullName -ine $target.FullName -or $excel.ActiveWorkbook.FullName -ine $target.FullName -or
        !$excel.Ready -or !$excel.DisplayAlerts -or !$excel.Interactive -or !$excel.EnableEvents -or
        $excel.CalculationState -ne 0 -or $excel.Calculation -ne -4105 -or $book.Saved -or
        $sheet.Range('E13').Value2 -cne $inputDoc.Variante -or $sheet.Range('K4').Value2 -cne '1.3.7') {
        throw 'IMPORTA - In Excel pruefen, noch nicht speichern / Verificare in Excel prima di salvare'
    }
}
# Compare the two observed unavailable results as Excel errors, never
# as numeric readings. Any other error or address stops completion.
function Get-ImportErrorCode([string]$key,[string]$value) {
    if ($key -ceq 'Nature!B22' -and $value -ceq '#DIV/0!') {return -2146826281}
    if ($key -cin 'Wkw-idrico!I71','Wkw-idrico!I79','Wkw-idrico!J79','Wkw-idrico!B83','Wkw-idrico!G83' -and
        $value -ceq '#N/A') {return -2146826246}
    throw "Ergebnis / Risultato $key"
}
function Get-ImportErrors($data) {
    $item=$data.PSObject.Properties['errors']
    if ($null -eq $item) {return}
    if ($item.Value -isnot [pscustomobject]) {throw 'Original / Originale'}
    foreach ($pair in $item.Value.PSObject.Properties) {
        if ($pair.Value -isnot [string] -or $null -ne $data.results.PSObject.Properties[$pair.Name]) {
            throw 'Ergebnis / Risultato'
        }
        [pscustomobject]@{Name=$pair.Name;Code=(Get-ImportErrorCode $pair.Name $pair.Value)}
    }
}
function Read-ImportTexts {
    $data=$inputDoc.Texte
    $errors=@(Get-ImportErrors $data)
    if ($data.export_sha256 -cne $inputDoc.Modell -or $data.project -cne $inputDoc.Variante -or
        $data.original_sha256 -notmatch '^[a-f0-9]{64}$' -or $data.original_sha256 -eq $ProjektSHA256 -or
        $data.empty -isnot [array] -or $data.empty.Count -gt 2 -or
        (@($data.results.PSObject.Properties).Count + $errors.Count) -ne 154) {throw 'Original / Originale'}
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
# Restore only the first slab row observed in both 17-sheet round trips.
# G6/G7 and M14 are absent from ESPORTA. K14/L14 must be present in the
# XLSX and exactly match the separately checked original. IMPORTA can
# leave them blank. Neither operation may guess a value or overwrite edits.
function Read-ImportSlab {
    $section=$inputDoc.Texte.PSObject.Properties['slab']
    if ($null -eq $section) {return}
    $s=$section.Value
    $p='calc boden-terr(det)!'
    if ($s -isnot [pscustomobject] -or $s.values -isnot [pscustomobject] -or
        $s.Zahlen64 -isnot [pscustomobject] -or $s.before -isnot [pscustomobject] -or
        $changes[$p+'B14'] -isnot [string] -or [string]::IsNullOrWhiteSpace($changes[$p+'B14'])) {throw 'F2 - B14'}
    foreach ($a in 'C14','D14') {
        if ($changes[$p+$a] -isnot [double] -or !($changes[$p+$a] -gt 0)) {throw "F2 - $a"}
    }
    $values=[ordered]@{}
    $numeric=0
    foreach ($pair in $s.values.PSObject.Properties) {
        $key=$pair.Name
        if (!$key.StartsWith($p,[StringComparison]::Ordinal)) {throw "F2 - $key"}
        $addr=$key.Substring($p.Length)
        $v=$pair.Value
        if ($addr -ceq 'M14') {
            if ($v -isnot [string] -or [string]::IsNullOrWhiteSpace($v) -or $v.Length -gt 2048 -or
                $v -match '^\s*[=+@''-]|[\x00-\x1f]' -or $changes.Contains($key)) {throw 'F2 - M14'}
        } else {
            if ($addr -cnotin 'G6','G7','K14','L14' -or
                ($v -isnot [double] -and $v -isnot [decimal] -and $v -isnot [int] -and $v -isnot [long])) {throw "F2 - $key"}
            $v=Get-KlimaHausPlanNumber $s $key $v
            $numeric++
            if ($addr -cin 'K14','L14') {
                if ($changes[$key] -isnot [double] -or $changes[$key] -ne $v -or
                    ($addr -ceq 'L14' -and $v -le 0)) {throw "F2 - XLSX - $addr"}
            } elseif ($changes.Contains($key) -or $v -le 0 -or $v -eq 2) {throw "F2 - $key"}
        }
        $values.Add($key,$v)
    }
    if (!$values.Contains($p+'K14') -or !$values.Contains($p+'L14') -or
        @($s.Zahlen64.PSObject.Properties).Count -ne $numeric) {throw 'F2 - K14 / L14'}
    $final=$inputDoc.Texte.results
    if (@($s.before.PSObject.Properties).Count -ne @($final.PSObject.Properties).Count) {throw 'F2 - 154'}
    foreach ($pair in $s.before.PSObject.Properties) {
        $r=$final.PSObject.Properties[$pair.Name]
        if ($null -eq $r -or $r.Name -cne $pair.Name -or $null -eq $pair.Value) {throw 'F2 - 154'}
    }
    return [pscustomobject]@{Fields=$values;Before=$s.before}
}
function Test-ImportSlabCell([string]$key,$wanted) {
    $cell=Get-ProjectCell $key
    $addr=$key.Split('!')[1]
    $label=$addr -ceq 'M14'
    $shape=if ($label) {'M14:N14'} else {$addr}
    if ($cell.HasFormula -ne $false -or $cell.Locked -ne $false -or $cell.MergeCells -ne $label -or
        $cell.MergeArea.Address().Replace('$','') -cne $shape) {throw "F2 - Zelle / Cella $key"}
    $v=$cell.Value2
    $used=$excel.WorksheetFunction.CountA($cell.MergeArea)
    if ($used -eq 1 -and (($label -and $v -is [string] -and $v -ceq $wanted) -or
        (!$label -and $v -is [double] -and $v -eq $wanted))) {return $true}
    if ($addr -cin 'G6','G7') {
        if ($v -is [double] -and $v -eq 2 -and $used -eq 1) {return $false}
    } elseif ($null -eq $v -and $used -eq 0) {return $false}
    throw "F2 - Belegt / Occupato $key"
}
function Test-ImportSlabComplete($Slab) {
    $done=0
    foreach ($key in $Slab.Fields.Keys) {
        if (Test-ImportSlabCell $key $Slab.Fields[$key]) {$done++}
    }
    if ($done -ne 0 -and $done -ne $Slab.Fields.Count) {throw 'F2 - Teilweise belegt / Dati parziali'}
    return $done -gt 0
}
function Assert-ImportResults($Results=$inputDoc.Texte.results) {
    $count=0
    Write-TransferProgress results 0 154
    foreach ($result in $Results.PSObject.Properties) {
        $key=$result.Name
        $cell=Get-ProjectCell $key
        if ($null -eq $result.Value -or $cell.HasFormula -ne $true -or
            !(Test-SameValue $cell.Value2 $result.Value 1e-8)) {throw "Ergebnis / Risultato $key"}
        $count++
        Write-TransferProgress results $count 154
    }
    foreach ($errorCell in (Get-ImportErrors $inputDoc.Texte)) {
        $cell=Get-ProjectCell $errorCell.Name
        $have=$cell.Value2
        if ($cell.HasFormula -ne $true -or $have -isnot [int] -or $have -ne $errorCell.Code -or
            $excel.WorksheetFunction.IsError($cell) -ne $true) {
            throw "Excel - $($errorCell.Name)"
        }
        $count++
        Write-TransferProgress results $count 154
    }
    if ($count -ne 154) {throw 'Kennwerte / Risultati'}
}
function Complete-ImportTexts($ExpectedHours=$null,$Slab=$null) {
    Assert-TextSession
    $fillSlab=$null -ne $Slab -and !(Test-ImportSlabComplete $Slab)
    if ($fillSlab) {Assert-ImportResults $Slab.Before} else {Assert-ImportResults}
    foreach ($key in $texts.Keys) { [void](Test-ImportText $key $texts[$key]) }
    Assert-ImportSource
    $edited=[Collections.Generic.List[string]]::new()
    $repaired=[Collections.Generic.List[string]]::new()
    try {
        if ($fillSlab) {
            foreach ($key in $Slab.Fields.Keys) {
                Assert-TextSession
                $v=$Slab.Fields[$key]
                if (Test-ImportSlabCell $key $v) {throw "F2 - $key"}
                $cell=Get-ProjectCell $key
                $repaired.Add($key)
                # Windows PowerShell may wrap pipeline results in a PSObject.
                # Marshal an explicit string or double before Excel receives it.
                Set-ProjectValue $cell $v $key
                if (!(Test-ImportSlabCell $key $v)) {throw "F2 - $key"}
            }
        }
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
        if ($fillSlab) {Invoke-ProjectCalculation}
        for ($i=0; $i -lt 100 -and $excel.CalculationState -ne 0; $i++) {Start-Sleep -Milliseconds 250}
        Assert-TextSession
        [void](Confirm-ImportInputs $true $Slab)
        Assert-ImportResults
        # A late change in the hourly series invalidates the text operation
        # too. Keep this final check inside the same rollback boundary.
        if ($null -ne $ExpectedHours) {
            Assert-KlimaHausStationHours $ExpectedHours $book.Worksheets.Item('Clima Provinz (h)').Range('E34:F8793')
        }
        Assert-TextSession
        Assert-ImportSource
        if ($null -ne $Slab) {Write-Output "IMPORTA-SLAB $($Slab.Fields.Count) $($repaired.Count) 154"}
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
        for ($i=$repaired.Count-1;$i -ge 0;$i--) {
            Write-TransferProgress rollback ($repaired.Count-1-$i) $repaired.Count
            try {
                Assert-TextSession
                $key=$repaired[$i]
                if (Test-ImportSlabCell $key $Slab.Fields[$key]) {
                    $cell=Get-ProjectCell $key
                    if ($key -cmatch '!(G6|G7)$') {$cell.Value2=[double]2}
                    else {[void]$cell.MergeArea.ClearContents()}
                    if (Test-ImportSlabCell $key $Slab.Fields[$key]) {throw 'F2'}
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
$climateDirectory=Join-Path (Split-Path -Parent $base) 'template\clima'
$hours=Get-KlimaHausStationHours $inputDoc $climateDirectory
if ($importing -and $null -ne $hours) {throw 'Klima / Clima - IMPORTA'}
if ($textImport -and $null -ne $inputDoc.Texte.PSObject.Properties['weather']) {
    $profile=[pscustomobject]@{Stundenklima=$inputDoc.Texte.weather}
    $hours=Get-KlimaHausStationHours $profile $climateDirectory
}
$heightKey="Objektdaten - dati dell'oggetto!G18"
if ($null -ne $hours -and (!$changes.Contains($heightKey) -or $null -eq $changes[$heightKey])) {
    throw 'Klima / Clima - G18'
}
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
            if ($Aktion -eq 'Eintragen' -and (Get-StructureAddress $key)) {
                Assert-StructureDisplay $book.Windows.Item(1).Hwnd
                if ([KhProject]::IsIconic([IntPtr]$excel.ActiveWindow.Hwnd)) {
                    throw 'Excel - B6 - Fenster einblenden / Mostrare la finestra'
                }
                Assert-StructureName $cell $key $changes[$key]
            }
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
        Assert-ProjectCalculationSession
        $n=0
        $packed=@{}
        $tried=@{}
        $entrySheet=$excel.ActiveSheet
        Write-TransferProgress fill 0 $changes.Count
        foreach ($key in Get-ProjectWriteKeys) {
            $name=$key.Split('!')[0]
            if (!$tried.ContainsKey($name)) {
                $tried[$name]=$true
                switch -CaseSensitive ($name) {
                    'aussen-ext' {Set-ProjectRows $name 'DEFGHIJKL' 8 107}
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
                if (($null -ne $hours -and $key -ceq $heightKey) -or !(Test-SameValue $cell.Value2 $changes[$key] 1e-8)) {
                    $written.Add($key)
                    Set-ProjectValue $cell $changes[$key] $key
                    if (!$excel.EnableEvents -or $excel.Calculation -ne -4105 -or $excel.ActiveWorkbook.FullName -ine $target.FullName) {
                        throw "Excel - $key - Projekt und Makros pruefen / Verificare progetto e macro"
                    }
                }
            }
            $n++
            Write-TransferProgress fill $n $changes.Count
        }
        Assert-ProjectCalculationSession
        if ($excel.ActiveSheet.Name -cne $entrySheet.Name) {[void]$entrySheet.Activate()}
        Write-TransferProgress calculate 0 0
        Invoke-ProjectCalculation
        foreach ($page in $book.Worksheets) {
            if ($null -ne $page.CircularReference) {throw "Zirkelbezug / Riferimento circolare - $($page.Name)"}
        }
    }
    if ($null -ne $hours) {
        Assert-KlimaHausStationHours $hours $book.Worksheets.Item('Clima Provinz (h)').Range('E34:F8793')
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
        Assert-ProjectCalculationSession
        if (!$excel.Ready -or $excel.CalculationState -ne 0 -or (Get-ProjectHash) -ne $ProjektSHA256) {
            throw 'Projektstand in Excel pruefen. / Verificare lo stato del progetto in Excel.'
        }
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
        $command=Get-ProjectExportCommand
        if ($excel.ActiveWorkbook.FullName -ine $target.FullName -or $excel.CalculationState -ne 0 -or
            !$excel.Ready -or !$excel.DisplayAlerts -or !$excel.Interactive -or !$excel.EnableEvents -or
            $book.ReadOnly -or !$book.VBASigned -or $book.AutoSaveOn -or
            $book.Windows.Item(1).Hwnd -ne $excel.ActiveWindow.Hwnd -or
            $sheet.Range('E13').Value2 -cne $inputDoc.Eingaben.'Allg. Daten - dati generali!E13' -or
            (Get-ProjectHash) -ne $ProjektSHA256) {throw 'Excel - Esporta'}
        if ($snapshot) {Assert-RegisteredSession $snapshot}
        Write-TransferProgress dialog 0 0
        Invoke-ProjectExport $command $buttons[0]
    }
} catch {
    $errorRecord=$_
    $failed=$false
    for ($i=$written.Count-1;$i -ge 0;$i--) {
        Write-TransferProgress rollback ($written.Count-1-$i) $written.Count
        $key=$written[$i]
        try {
            $cell=Get-ProjectCell $key
            if (Test-SameValue $cell.Value2 $changes[$key] 1e-8) {Set-ProjectValue $cell $old[$key] $key}
            if (!(Test-SameValue $cell.Value2 $old[$key] 1e-8)) {$failed=$true}
        } catch {$failed=$true}
    }
    if ($failed) {throw "Excel ohne Speichern schliessen / Chiudere senza salvare - $errorRecord"}
    throw $errorRecord
}

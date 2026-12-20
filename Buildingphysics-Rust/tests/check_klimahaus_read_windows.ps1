#requires -Version 5.1
# Exercise the window reader with stand-ins, without calling the top-level
# entry point or contacting Excel. Guard against accidental write operations.
$ErrorActionPreference='Stop'
Set-StrictMode -Version Latest
$errors=$null
$tree=[System.Management.Automation.Language.Parser]::ParseFile(
    (Resolve-Path "$PSScriptRoot/../KlimaHaus-Fenster.ps1"),[ref]$null,[ref]$errors)
if ($errors.Count) {throw $errors[0]}

$commands='Confirm-Books','Confirm-Local','ConvertFrom-Json','ConvertTo-Json','Get-Content','Get-Item',
    'Join-Path','Read-LocalHash','Read-Point','Read-Window','Set-StrictMode','Write-Output'
foreach($node in $tree.FindAll({param($n)$n -is [System.Management.Automation.Language.CommandAst]},$true)) {
    if ($node.GetCommandName() -notin $commands) {throw $node.Extent.Text}
}
$methods='Address','ComputeHash','Create','Dispose','GetActiveObject','GetValue','HasFlag','Item',
    'new','Range','Replace','Split','ToArray','ToLowerInvariant','ToString','XLookup'
foreach($node in $tree.FindAll({param($n)$n -is [System.Management.Automation.Language.InvokeMemberExpressionAst]},$true)) {
    if ($node.Member.Extent.Text -eq 'Open') {
        if ($node.Expression.Extent.Text -ne '[IO.File]' -or $node.Arguments[2].Extent.Text -ne '[IO.FileAccess]::Read') {
            throw $node.Extent.Text
        }
    } elseif ($node.Member.Extent.Text -eq 'Add') {
        if ($node.Expression.Extent.Text -ne '$all') {throw $node.Extent.Text}
    } elseif ($node.Member.Extent.Text -notin $methods) {throw $node.Extent.Text}
}
foreach ($node in $tree.FindAll({param($n)$n -is [System.Management.Automation.Language.AssignmentStatementAst]},$true)) {
    if ($node.Left -is [System.Management.Automation.Language.MemberExpressionAst] -and
        $node.Left.Extent.Text -ne '[Console]::OutputEncoding') {throw $node.Extent.Text}
}
foreach ($name in 'Confirm-Books','Read-Point') {
    $def=$tree.Find({param($n) $n -is [System.Management.Automation.Language.FunctionDefinitionAst] -and $n.Name -eq $name},$false)
    . ([scriptblock]::Create($def.Extent.Text))
}
function Assert-Rejection([scriptblock]$Action) {
    $rejected=$false
    try {& $Action | Out-Null} catch {$rejected=$true}
    if (!$rejected) {throw 'Expected rejection'}
    $script:count++
}

$count=0
$active=100
$calculation=191029
$plan=@{project='Synthetic A'}
$app=[pscustomobject]@{
    Visible=$true;Interactive=$true;Ready=$true;EnableEvents=$true;DisplayAlerts=$true
    Calculation=-4105;CalculationState=0;CalculationVersion=$calculation;ActiveWindow=@{Hwnd=$active}
}
$cell=[pscustomobject]@{Value2=123.5;HasFormula=$true;CountLarge=1}
$cell|Add-Member ScriptMethod Address {return '$A$1'}
$sheet=[pscustomobject]@{Name='Office';TestCell=$cell}
$sheet|Add-Member ScriptMethod Range { param($address)
    switch($address){
        'K4' {return @{Value2='1.3.7'}}
        'E13' {return @{Value2='Synthetic A'}}
        default {return $this.TestCell}
    }
}
$sheets=[pscustomobject]@{Count=93;TestSheet=$sheet}
$sheets|Add-Member ScriptMethod Item {param($key) return $this.TestSheet}
$sides=@(foreach($number in 100,101){
    $windows=[pscustomobject]@{Count=1;Check=@{Visible=$true;Hwnd=$number}}
    $windows|Add-Member ScriptMethod Item {param($key) return $this.Check}
    $filename="S$number.xlsm"
    $book=[pscustomobject]@{FullName=$filename;Windows=$windows;Worksheets=$sheets;Sheets=@{Count=98};
        Saved=($number -eq 100);AutoSaveOn=$false}
    @{file=@{FullName=$filename};book=$book;saved=$book.Saved;hwnd=$number}
})
Confirm-Books
foreach($name in 'Visible','Ready','Interactive','EnableEvents','DisplayAlerts'){
    $app.$name=$false
    Assert-Rejection {Confirm-Books}
    $app.$name=$true
}
foreach($name in 'CalculationState','CalculationVersion','Calculation'){
    $old=$app.$name
    $app.$name=1
    Assert-Rejection {Confirm-Books}
    $app.$name=$old
}
$app.ActiveWindow.Hwnd++
Assert-Rejection {Confirm-Books}
$app.ActiveWindow.Hwnd=$active
foreach ($side in $sides){
    $book=$side.book
    $book.Saved=!$book.Saved
    Assert-Rejection {Confirm-Books}
    $book.Saved=$side.saved
    $book.AutoSaveOn=$true
    Assert-Rejection {Confirm-Books}
    $book.AutoSaveOn=$false
    $book.Windows.Check.Visible=$false
    Assert-Rejection {Confirm-Books}
    $book.Windows.Check.Visible=$true
    $book.FullName='Other.xlsm'
    Assert-Rejection {Confirm-Books}
    $book.FullName=$side.file.FullName
}
Confirm-Books
if ((Read-Point $book 'Office!A1' $false).value -ne 123.5) {throw 'number'}
Assert-Rejection {Read-Point $book 'Office!A1' $true}
$cell.Value2=-2146826273
if ((Read-Point $book 'Office!A1' $false).error -ne '#VALUE!') {throw 'error'}
$cell.HasFormula=$false
foreach($v in @($null,'',0.0,$false,'0')){
    $cell.Value2=$v
    $seen=(Read-Point $book 'Office!A1' $true).value
    if (![object]::Equals($seen,$v)) {throw 'type'}
}
foreach($key in 'Office!A2','Office!$A$1','Office!A1:A2','Other!A1','[Book]Office!A1','Office!A1!A1'){
    Assert-Rejection {Read-Point $book $key $true}
}
if ($count -ne 24) {throw $count}
"BP-OPEN-READONLY $count OK"

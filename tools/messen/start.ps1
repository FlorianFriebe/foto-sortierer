# Misst, wie lange ein Programm braucht, bis sein Fenster da ist und auf Eingaben wartet.
# Endet mit einem Fehler, wenn kein Fenster erscheint oder es anders heißt.
param(
    [Parameter(Mandatory)] [string] $Programm,
    [Parameter(Mandatory)] [string] $Titel,
    [int] $Anzahl = 5
)
$ErrorActionPreference = 'Stop'
$pfad = (Resolve-Path $Programm).Path
$zeiten = @()
# Beim Messen fragt das Programm nicht nach neuen Versionen
$env:FOTO_SORTIERER_OHNE_UPDATES = '1'
for ($i = 0; $i -lt $Anzahl; $i++) {
    $uhr = [Diagnostics.Stopwatch]::StartNew()
    $p = Start-Process $pfad -PassThru
    try {
        while ($true) {
            $p.Refresh()
            if ($p.HasExited) { throw "Das Programm hat sich mit Code $($p.ExitCode) beendet." }
            if ($p.MainWindowHandle -ne 0 -and $p.MainWindowTitle) { break }
            if ($uhr.Elapsed.TotalSeconds -gt 30) { throw 'Nach 30 s ist kein Fenster da.' }
            Start-Sleep -Milliseconds 5
        }
        [void] $p.WaitForInputIdle(10000)
        $zeiten += $uhr.ElapsedMilliseconds
        if ($p.MainWindowTitle -ne $Titel) { throw "Das Fenster heißt '$($p.MainWindowTitle)' statt '$Titel'." }
    } finally {
        if (-not $p.HasExited) { $p.Kill(); $p.WaitForExit() }
    }
}
$mitte = ($zeiten | Sort-Object)[[math]::Floor($Anzahl / 2)]
"MESSWERT Start bis Fenster: $mitte ms (alle: $($zeiten -join ', '))"

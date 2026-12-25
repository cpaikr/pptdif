# A stand-in for PowerPoint, for the tests of export.ps1 and close.ps1. It goes
# between common.ps1 and either, after a line that says how it is:
#   $fake = @{ log = 'FILE'; running = $true; ... }
# Every call goes into the log, a line each, and what the scripts before this one
# did to it is read from there, as if it had run on all the while. No PowerPoint
# of this computer is touched, as the commands that would reach it are replaced.
foreach ($default in @{
    running = $false # whether one runs before the first script does
    installed = $true; visible = 0; protected = 0; security = 1
    leaving = 0 # how often it is still listed after its end, without a window
    decks = @() # the paths of what is open in it
    busy = @() # the calls, by their number over all scripts, that are turned down
    dialog = '' # after which call one opens and stays open
    fails = '' # which calls are refused outright
    hangs = '' # at which call it waits until the test lets go of it
    tables = @() # the slides with a table
  }.GetEnumerator()) { if (-not $fake.ContainsKey($default.Key)) { $fake[$default.Key] = $default.Value } }

# A call as the settings above name it, `open 1/deck.pptx -1 0 0`: a line of the
# log with a longer path has tabs between its parts.
function Get-Short([string]$line) {
  @($line.Split([char]9) | ForEach-Object { if ($_ -match '[\\/]') { ($_ -split '[\\/]')[-2, -1] -join '/' } else { $_ } }) -join ' '
}

$fake.calls = 0
$fake.stuck = $false
$decks = [Collections.ArrayList]::new(@($fake.decks))
if ([IO.File]::Exists($fake.log)) {
  foreach ($line in [IO.File]::ReadAllLines($fake.log)) {
    $fake.calls++
    $part = $line.Split([char]9)
    if ($part[0] -eq 'start') { $fake.running = $true }
    if ($part[0] -eq 'quit') { $fake.running = $false; $fake.security = 1; $decks.Clear() }
    if ($part[0] -eq 'open') { $null = $decks.Add($part[1]) }
    if ($part[0] -eq 'close') { $decks.Remove($part[1]) }
    if ($part[0] -eq 'macros') { $fake.security = [int]$part[1] }
    if ((Get-Short $line) -eq $fake.dialog) { $fake.stuck = $true }
  }
}

# A call to PowerPoint: turned down, refused, or done. The log says which.
function Receive-Call([string]$line = '.') {
  $fake.calls++
  $what = Get-Short $line
  $failure = $null
  if ($fake.busy -contains $fake.calls -or $fake.stuck) {
    $failure = [Runtime.InteropServices.COMException]::new('Call was rejected by callee.', -2147418111)
  } elseif ($fake.fails -contains $what) {
    $failure = [Runtime.InteropServices.COMException]::new('It would not ' + $what, -2147467259)
  }
  [IO.File]::AppendAllText($fake.log, $(if ($failure) { '-' } else { $line }) + [char]10)
  if ($failure) { throw $failure }
  if ($what -eq $fake.dialog) { $fake.stuck = $true }
  if ($what -eq $fake.hangs) {
    for ($i = 0; $i -lt 600 -and -not [IO.File]::Exists($fake.log + '.go'); $i++) { [Threading.Thread]::Sleep(100) }
  }
}

# A collection as PowerPoint has them, counted from 1.
function New-Collection([object[]]$items) {
  $all = [pscustomobject]@{ List = [Collections.ArrayList]::new($items) }
  $all | Add-Member ScriptProperty Count { Receive-Call; $this.List.Count }
  $all | Add-Member ScriptMethod Item { param($i) Receive-Call; $this.List[$i - 1] }
  $all
}

function New-Slide([string]$deck, [int]$n) {
  $shapes = @()
  if ($fake.tables -contains $n) {
    $table = [pscustomobject]@{
      Rows = New-Collection @(20, 40.5 | ForEach-Object { [pscustomobject]@{ Height = $_ } })
      Columns = New-Collection @(100, 200, 300 | ForEach-Object { [pscustomobject]@{ Width = $_ } })
    }
    $shapes = @(
      [pscustomobject]@{ HasTable = -1; Id = 9; Left = 1; Top = 1; Width = 1; Height = 1 } # says no more
      [pscustomobject]@{ HasTable = 0; Id = 2 }
      [pscustomobject]@{ HasTable = -1; Id = 4; Left = 1.5; Top = 2; Width = 600; Height = 60.5; Table = $table }
    )
  }
  $slide = [pscustomobject]@{ Deck = $deck; N = $n; Shapes = New-Collection $shapes }
  $slide | Add-Member ScriptMethod Export { param($file, $filter, $width, $height)
    Receive-Call ('export', $this.Deck, $this.N -join [char]9)
    if ($filter -ne 'PNG') { throw 'not a PNG' }
    # As a PNG ends, with the size as its text.
    [byte[]]$end = 73, 69, 78, 68, 174, 66, 96, 130
    [IO.File]::WriteAllBytes($file, [Text.Encoding]::ASCII.GetBytes([string]$width + 'x' + [string]$height) + $end)
  }
  $slide
}

function New-Deck([string]$path) {
  $slides = New-Collection @(1..3 | ForEach-Object { New-Slide $path $_ })
  $deck = [pscustomobject]@{ Path = $path; Slides = $slides }
  $deck | Add-Member ScriptProperty FullName { Receive-Call; $this.Path }
  $deck | Add-Member ScriptMethod Close { Receive-Call ('close', $this.Path -join [char]9); $script:open.List.Remove($this) }
  $deck
}

$script:open = New-Collection @($decks | ForEach-Object { New-Deck $_ })
$open | Add-Member ScriptMethod Open { param($path, $readOnly, $untitled, $window)
  if (-not [IO.File]::Exists($path)) { throw ('there is no ' + $path) }
  Receive-Call ('open', $path, $readOnly, $untitled, $window -join [char]9)
  $deck = New-Deck $path
  $null = $script:open.List.Add($deck)
  $deck
}

$script:powerpoint = [pscustomobject]@{ ProtectedViewWindows = New-Collection @(@(1) * $fake.protected) }
$powerpoint | Add-Member ScriptProperty Presentations { Receive-Call; $script:open }
$powerpoint | Add-Member ScriptProperty Visible { Receive-Call; $fake.visible }
$powerpoint | Add-Member ScriptProperty AutomationSecurity { Receive-Call; $fake.security } {
  param($value) Receive-Call ('macros', $value -join [char]9); $fake.security = $value
}
$powerpoint | Add-Member ScriptMethod Quit { Receive-Call 'quit'; $fake.running = $false }

function New-Object([string]$ComObject) {
  if ($ComObject -ne 'PowerPoint.Application') { throw ('not expected: ' + $ComObject) }
  if ($fake.running) { Receive-Call } else { Receive-Call 'start'; $fake.running = $true }
  $script:powerpoint
}

# All processes are this computer's own but for PowerPoint, which runs in another
# session of Windows as well.
function Get-Process($Id, $Name, $ErrorAction) {
  if ($Id) { return Microsoft.PowerShell.Management\Get-Process -Id $Id }
  if ($Name -ne 'POWERPNT') { throw ('not expected: ' + $Name) }
  $session = (Microsoft.PowerShell.Management\Get-Process -Id $PID).SessionId
  [pscustomobject]@{ SessionId = $session + 1; MainWindowHandle = [IntPtr]0 }
  if ($fake.running) { [pscustomobject]@{ SessionId = $session; MainWindowHandle = [IntPtr][int]$fake.visible } }
  elseif ($fake.leaving-- -gt 0) { [pscustomobject]@{ SessionId = $session; MainWindowHandle = [IntPtr]0 } }
}
function Test-Path($LiteralPath) { $fake.installed }

# Nobody waits for a time that is made up.
$script:now = [DateTime]'2026-01-01'
function Get-Date { $script:now }
function Start-Sleep([int]$Milliseconds) { $script:now = $script:now.AddMilliseconds($Milliseconds) }

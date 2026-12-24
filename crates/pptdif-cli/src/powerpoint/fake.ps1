# A stand-in for PowerPoint, for the tests of export.ps1 and close.ps1. It goes
# between common.ps1 and either, after a line that says how it is:
#   $fake = @{ log = 'FILE'; running = $true; ... }
# What it is asked to do goes into the log, a line each. No PowerPoint of this
# computer is touched, as the commands that would reach it are replaced.
foreach ($default in @{
    running = $false # whether one runs before the script does
    installed = $true; visible = 0; protected = 0; security = 1
    decks = @() # the paths of what is open in it
    busy = @() # the calls, by their number, that are turned down
    dialog = '' # after which call one opens and stays open, as in the log
    fails = '' # what is refused outright, as in the log
    tables = @() # the slides with a table
  }.GetEnumerator()) { if (-not $fake.ContainsKey($default.Key)) { $fake[$default.Key] = $default.Value } }
$fake.calls = 0

function Write-Log([string]$line) { [IO.File]::AppendAllText($fake.log, $line + [char]10) }

# A call to PowerPoint: turned down, refused, or done and in the log.
function Receive-Call([string]$what) {
  $fake.calls++
  if ($fake.busy -contains $fake.calls -or $fake.stuck) {
    throw [Runtime.InteropServices.COMException]::new('Call was rejected by callee.', -2147418111)
  }
  if ($what -and $what -eq $fake.fails) { throw [Runtime.InteropServices.COMException]::new('It would not ' + $what, -2147467259) }
  if ($what) { Write-Log $what }
  if ($what -and $what -eq $fake.dialog) { $fake.stuck = $true }
}

# `1/deck.pptx` of a longer path.
function Get-Short([string]$path) { ($path -split '[\\/]')[-2, -1] -join '/' }

# A collection as PowerPoint has them, counted from 1.
function New-Collection([object[]]$items) {
  $all = [pscustomobject]@{ List = [Collections.ArrayList]::new($items) }
  $all | Add-Member ScriptProperty Count { Receive-Call ''; $this.List.Count }
  $all | Add-Member ScriptMethod Item { param($i) Receive-Call ''; $this.List[$i - 1] }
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
    Receive-Call ('export ' + $this.Deck + ' ' + $this.N)
    if ($filter -ne 'PNG') { throw 'not a PNG' }
    # As a PNG ends, with the size as its text.
    [byte[]]$end = 73, 69, 78, 68, 174, 66, 96, 130
    [IO.File]::WriteAllBytes($file, [Text.Encoding]::ASCII.GetBytes([string]$width + 'x' + [string]$height) + $end)
  }
  $slide
}

function New-Deck([string]$path) {
  $slides = New-Collection @(1..3 | ForEach-Object { New-Slide (Get-Short $path) $_ })
  $deck = [pscustomobject]@{ Path = $path; Slides = $slides }
  $deck | Add-Member ScriptProperty FullName { Receive-Call ''; $this.Path }
  $deck | Add-Member ScriptMethod Close { Receive-Call ('close ' + (Get-Short $this.Path)); $script:open.List.Remove($this) }
  $deck
}

$script:open = New-Collection @($fake.decks | ForEach-Object { New-Deck $_ })
$open | Add-Member ScriptMethod Open { param($path, $readOnly, $untitled, $window)
  Receive-Call ('open ' + (Get-Short $path) + ' ' + $readOnly + ' ' + $untitled + ' ' + $window)
  $deck = New-Deck $path
  $null = $script:open.List.Add($deck)
  $deck
}

$script:powerpoint = [pscustomobject]@{ ProtectedViewWindows = New-Collection @(@(1) * $fake.protected) }
$powerpoint | Add-Member ScriptProperty Presentations { Receive-Call ''; $script:open }
$powerpoint | Add-Member ScriptProperty Visible { Receive-Call ''; $fake.visible }
$powerpoint | Add-Member ScriptProperty AutomationSecurity { Receive-Call ''; $fake.security } {
  param($value) Receive-Call ('macros ' + $value); $fake.security = $value
}
$powerpoint | Add-Member ScriptMethod Quit { Receive-Call 'quit'; $fake.running = $false }

function New-Object([string]$ComObject) {
  if ($ComObject -ne 'PowerPoint.Application') { throw ('not expected: ' + $ComObject) }
  Receive-Call ''
  if (-not $fake.running) { Write-Log 'start'; $fake.running = $true }
  $script:powerpoint
}
function Get-Process($Id, $Name, $ErrorAction) {
  if ($Id -or $fake.running) { [pscustomobject]@{ SessionId = 1 } }
}
function Test-Path($LiteralPath) { $fake.installed }
# Nobody waits for a time that is made up.
$script:now = [DateTime]'2026-01-01'
function Get-Date { $script:now }
function Start-Sleep([int]$Milliseconds) { $script:now = $script:now.AddMilliseconds($Milliseconds) }

# Exports the slides of both decks in one PowerPoint session: starting PowerPoint
# takes most of the time (45 seconds cold, observed 2026-11-26), so it is paid
# once.
try {
  # Exit code 3 says that there is no PowerPoint.
  if (-not (Test-Path -LiteralPath 'Registry::HKEY_CLASSES_ROOT\PowerPoint.Application')) { exit 3 }

  # pptdif may be ended while this goes on. Then nobody waits for the images, and
  # what pptdif would do afterwards is done here. The handle keeps its id from
  # being another process's.
  try { $pptdif = Get-Process -Id $env:PPTDIF_PID; $null = $pptdif.Handle } catch { }
  function Test-Gone { try { -not $pptdif -or $pptdif.HasExited } catch { $false } }

  # One without a window may be on its way out, after the last report for one. It
  # would pass for the user's own, and then one more be started that nobody quits.
  # One that is still there after a while belongs to somebody.
  $until = (Get-Date).AddSeconds(20)
  while ((Get-PowerPoint | Where-Object { $_.MainWindowHandle -eq 0 }) -and (Get-Date) -lt $until) {
    Start-Sleep -Milliseconds 250
  }
  $own = -not (Get-PowerPoint)

  # What close.ps1 has to undo if this doesn't get to it: whose work it is,
  # whether PowerPoint is one to quit, and the user's setting for macros while it
  # is another. A line for each change, so that the last one is always whole. The
  # file goes when nothing is left to undo.
  $self = [string]$PID + ' ' + (Get-Process -Id $PID).StartTime.ToFileTimeUtc()
  $security = $null
  function Save-State { [IO.File]::AppendAllText($env:PPTDIF_STATE, $self + ' ' + $own + ' ' + $security + [char]10) }

  # No macro of a deck runs while it is drawn (msoAutomationSecurityForceDisable).
  # The setting is for every deck that is opened by a program, whoever's, so it
  # goes back at once. Where it didn't, it is not read again: it would be ours.
  function Open-Copy([string]$path) {
    if ($null -eq $security) {
      $script:security = [int](Ask { Read-Property $app 'AutomationSecurity' })
      Save-State
    }
    try {
      Ask { $app.AutomationSecurity = 3 }
      # ReadOnly, not Untitled, no window.
      $open = Ask { Read-Property $app 'Presentations' }
      Ask { $open.Open($path, -1, 0, 0) }
    } finally { Restore-Security }
  }
  function Restore-Security {
    if ($null -eq $security) { return }
    Ask { $app.AutomationSecurity = $security }
    $script:security = $null
    Save-State
  }

  # Where PowerPoint drew the tables of a slide, and their rows and columns, in
  # EMU: it lays a table out anew on opening the deck. One that can't be measured
  # leaves the others theirs, and none is worth waiting for.
  function Get-Tables($slide) {
    $tables = @{}
    $shapes = Read-Property $slide 'Shapes'
    for ($i = 1; $i -le (Read-Property $shapes 'Count'); $i++) {
      try {
        $shape = $shapes.Item($i)
        if (-not (Read-Property $shape 'HasTable')) { continue }
        $size = @{}
        foreach ($name in 'Left', 'Top', 'Width', 'Height') { $size[$name] = [long]((Read-Property $shape $name) * 12700) }
        $table = Read-Property $shape 'Table'
        foreach ($track in @(@('Rows', 'Height'), @('Columns', 'Width'))) {
          $of = Read-Property $table $track[0]
          $size[$track[0]] = @(for ($j = 1; $j -le (Read-Property $of 'Count'); $j++) {
              [long]((Read-Property $of.Item($j) $track[1]) * 12700)
            })
        }
        $tables[[string](Read-Property $shape 'Id')] = @{
          x = $size.Left; y = $size.Top; cx = $size.Width; cy = $size.Height; heights = $size.Rows; widths = $size.Columns
        }
      } catch { continue }
    }
    $tables
  }

  Save-State
  if (-not (Test-Gone)) {
    $app = Ask { New-Object -ComObject PowerPoint.Application }
    foreach ($k in 1, 2) {
      $path = [Environment]::GetEnvironmentVariable('PPTDIF_DECK' + $k)
      $slides = [Environment]::GetEnvironmentVariable('PPTDIF_SLIDES' + $k)
      if (-not $path -or -not $slides) { continue }
      $out = [Environment]::GetEnvironmentVariable('PPTDIF_OUT' + $k)
      $width = [int][Environment]::GetEnvironmentVariable('PPTDIF_WIDTH' + $k)
      $height = [int][Environment]::GetEnvironmentVariable('PPTDIF_HEIGHT' + $k)
      # Whatever fails here fails for this deck or this slide alone.
      try {
        if (Test-Gone) { break }
        $deck = Open-Copy $path
        $drawn = Ask { Read-Property $deck 'Slides' }
        foreach ($n in $slides.Split(',')) {
          if (Test-Gone) { break }
          try {
            $slide = Ask { $drawn.Item([int]$n) }
            Ask { $slide.Export((Join-Path $out ($n + '.png')), 'PNG', $width, $height) }
          } catch {
            Tell $_
            continue
          }
          # Measured after the export, which it must not cost.
          try {
            $tables = Get-Tables $slide
            if ($tables.Count) {
              $json = ConvertTo-Json -InputObject $tables -Depth 4 -Compress
              [IO.File]::WriteAllText((Join-Path $out ($n + '.json')), $json)
            }
          } catch { }
        }
      } catch { Tell $_ }
      try { $null = Close-Copies } catch { Tell $_ }
    }
    $null = Close-Copies
    Restore-Security
    Stop-Own $own
  }
  [IO.File]::Delete($env:PPTDIF_STATE)
  if (Test-Gone) {
    # PowerPoint may hold a copy for a moment after closing it. One of a deck that
    # is read-only is so as well.
    for ($i = 0; $i -lt 20; $i++) {
      try { Remove-Item -LiteralPath $env:PPTDIF_FOLDER -Recurse -Force; break } catch { Start-Sleep -Milliseconds 250 }
    }
  }
} catch {
  Tell $_
  exit 1
}

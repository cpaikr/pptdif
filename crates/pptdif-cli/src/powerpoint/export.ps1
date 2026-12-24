# Exports the slides of both decks in one PowerPoint session: starting PowerPoint
# takes most of the time (45 seconds cold, observed 2026-11-26), so it is paid
# once.
try {
  # Exit code 3 says that there is no PowerPoint.
  if (-not (Test-Path -LiteralPath 'Registry::HKEY_CLASSES_ROOT\PowerPoint.Application')) { exit 3 }
  $own = -not (Test-Running)
  # What close.ps1 has to undo if this ends on the way: whether PowerPoint is
  # one to quit, and the setting for macros while it is another. The file goes
  # when nothing is left to undo.
  function Save-State($security) { [IO.File]::WriteAllText($env:PPTDIF_STATE, [string]$own + ' ' + $security) }
  Save-State ''
  $app = Ask { New-Object -ComObject PowerPoint.Application }
  if (Close-Copies) { $own = $true; Save-State '' }

  # No macro of a deck runs while it is drawn (msoAutomationSecurityForceDisable).
  # The setting is for every deck that is opened by a program, whoever's, so it
  # goes back at once.
  function Open-Copy([string]$path) {
    $before = [int](Ask { Read-Property $app 'AutomationSecurity' })
    Save-State $before
    try {
      Ask { $app.AutomationSecurity = 3 }
      # ReadOnly, not Untitled, no window.
      $open = Ask { Read-Property $app 'Presentations' }
      Ask { $open.Open($path, -1, 0, 0) }
    } finally {
      Ask { $app.AutomationSecurity = $before }
      Save-State ''
    }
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

  foreach ($k in 1, 2) {
    $path = [Environment]::GetEnvironmentVariable('PPTDIF_DECK' + $k)
    $slides = [Environment]::GetEnvironmentVariable('PPTDIF_SLIDES' + $k)
    if (-not $path -or -not $slides) { continue }
    $out = [Environment]::GetEnvironmentVariable('PPTDIF_OUT' + $k)
    $width = [int][Environment]::GetEnvironmentVariable('PPTDIF_WIDTH' + $k)
    $height = [int][Environment]::GetEnvironmentVariable('PPTDIF_HEIGHT' + $k)
    # Whatever fails here fails for this deck or this slide alone.
    try {
      $deck = Open-Copy $path
      $drawn = Ask { Read-Property $deck 'Slides' }
      foreach ($n in $slides.Split(',')) {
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
  Stop-Own $own
  [IO.File]::Delete($env:PPTDIF_STATE)
} catch {
  Tell $_
  exit 1
}

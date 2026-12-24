# Undoes what export.ps1 had done when it was ended, or couldn't undo itself.
try {
  # Where PowerPoint has ended there is nothing to undo, and it is not started
  # for that.
  if (-not (Test-Running)) { exit 0 }
  $own, $security = [IO.File]::ReadAllText($env:PPTDIF_STATE).Split(' ')
  $app = Ask { New-Object -ComObject PowerPoint.Application }
  try {
    if ($security) { Ask { $app.AutomationSecurity = [int]$security } }
  } finally {
    $null = Close-Copies
    Stop-Own ($own -eq 'True')
  }
} catch {
  Tell $_
  exit 1
}

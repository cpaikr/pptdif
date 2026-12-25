# Undoes what export.ps1 had done when it was ended, or couldn't undo itself. The
# state it left goes when that is done.
try {
  # The last line of it, word by word. There is none where export.ps1 came to its
  # end after all, and none of v0.0.18 and before.
  function Read-State {
    if ([IO.File]::Exists($env:PPTDIF_STATE)) { , ([string][IO.File]::ReadAllLines($env:PPTDIF_STATE)[-1]).Split(' ') }
  }
  $state = Read-State
  if ($state) {
    # If only pptdif was ended, the script may still be at work. Another process
    # that has its id by now didn't start when it did, or won't say when.
    try {
      $other = Get-Process -Id $state[0]
      if ([string]$other.StartTime.ToFileTimeUtc() -eq $state[1]) {
        $other.Kill()
        $null = $other.WaitForExit(10000)
      }
    } catch { }
    $state = Read-State
  }
  # Where PowerPoint has ended there is nothing to undo, and it is not started
  # for that.
  if (Get-PowerPoint) {
    $app = Ask { New-Object -ComObject PowerPoint.Application }
    try {
      if ($state -and $state[3]) { Ask { $app.AutomationSecurity = [int]$state[3] } }
    } finally {
      $closed = Close-Copies
      Stop-Own $(if ($state) { $state[2] -eq 'True' } else { $closed -gt 0 })
    }
  }
  [IO.File]::Delete($env:PPTDIF_STATE)
} catch {
  Tell $_
  exit 1
}

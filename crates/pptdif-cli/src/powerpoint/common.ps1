# What export.ps1 and close.ps1 both begin with. pptdif puts it before either and
# hands them to Windows PowerShell 5.1 as one command: no double quotes, which
# would have to survive two rounds of quoting, and nothing newer than 5.1 knows.
# All they are told comes in the environment, so nothing in a path is ever read
# as code.
$ErrorActionPreference = 'Stop'

# What goes wrong is told in a file: on the error stream it comes cut into lines
# and in the code page of the user's console. Only the first is told.
function Tell($failure) {
  if (-not [IO.File]::Exists($env:PPTDIF_SAID)) {
    [IO.File]::WriteAllText($env:PPTDIF_SAID, $failure.Exception.GetBaseException().Message)
  }
}

# Office turns a call down while it is busy, for one while a dialog of the user's
# is open, and leaves it to the caller to ask again. That is done for 20 seconds;
# where it was in vain, the calls after it try once each until one gets through.
$script:busySince = $null
function Ask([scriptblock]$call) {
  while ($true) {
    try {
      $answer = & $call
      $script:busySince = $null
      # As one thing, though it may be a collection.
      if ($null -ne $answer) { , $answer }
      return
    } catch {
      $busy = $false
      for ($cause = $_.Exception; $cause; $cause = $cause.InnerException) {
        # RPC_E_CALL_REJECTED and RPC_E_SERVERCALL_RETRYLATER.
        if (@(-2147418111, -2147417846) -contains $cause.HResult) { $busy = $true }
      }
      if (-not $busy) { throw }
      if (-not $script:busySince) { $script:busySince = Get-Date }
      if (((Get-Date) - $script:busySince).TotalSeconds -gt 20) { throw }
      Start-Sleep -Milliseconds 250
    }
  }
}

# What a property says. PowerShell goes on with $null where one can't be read,
# and says nothing, so that a busy PowerPoint would seem to have no window and
# nothing open. None of those read here is ever empty.
function Read-Property($object, [string]$name) {
  $value = $object.$name
  if ($null -eq $value) {
    throw [Runtime.InteropServices.COMException]::new('PowerPoint did not say its ' + $name, -2147418111)
  }
  , $value
}

# PowerPoint runs once in each session of Windows.
function Test-Running {
  $session = (Get-Process -Id $PID).SessionId
  @(Get-Process -Name POWERPNT -ErrorAction SilentlyContinue | Where-Object { $_.SessionId -eq $session }).Count -gt 0
}

# Closes the copies that pptdif opened, by where they lie: those of this run, and
# any that a run left open which was ended from outside. No other run is at work,
# as each waits for its turn. Says how many there were.
function Close-Copies {
  $closed = 0
  $open = Ask { Read-Property $app 'Presentations' }
  # From the last, as those after one that closes move up.
  for ($i = Ask { Read-Property $open 'Count' }; $i -ge 1; $i--) {
    $deck = Ask { $open.Item($i) }
    if ((Ask { Read-Property $deck 'FullName' }) -match '[\\/]pptdif-images-\w+[\\/][12][\\/]deck\.\w+$') {
      Ask { $deck.Close() }
      $closed++
    }
  }
  $closed
}

# Ends a PowerPoint that was started for the images alone, and never one that
# the user has begun to use since: it has a window, a deck, or a deck from
# elsewhere that is open for reading only.
function Stop-Own([bool]$own) {
  if (-not $own -or (Ask { Read-Property $app 'Visible' })) { return }
  foreach ($kind in 'Presentations', 'ProtectedViewWindows') {
    $open = Ask { Read-Property $app $kind }
    if (Ask { Read-Property $open 'Count' }) { return }
  }
  Ask { $app.Quit() }
}

# Second review of the command line and the PowerPoint scripts

Of the commits `88fdb52`, `4ca358f`, and `ba9f38b` on `handoff/charts-and-powerpoint`, word for word. All nine faults were fixed after it, in `52a57d2` and `64e2622`, which nobody has reviewed. A new review can hold the fixes against this list. Line numbers are those before the fixes.

I found nine faults, the worst first. "Reproduced" means run here. The rest are read from code and Microsoft's documentation, because there is no Windows here.

## Faults
1. **Started from PowerShell 7, a report gets no images.** pptdif passes its environment on, and [Microsoft](https://learn.microsoft.com/en-us/powershell/module/microsoft.powershell.core/about/about_psmodulepath?view=powershell-7.5) describes this case: Windows PowerShell started by a program that PowerShell 7 launched finds version 7's modules, can't load them, and `CommandNotFoundException` follows.
   - `Test-Path` (export.ps1:6) and `New-Object` (:13) come from such modules. Removing `PSModulePath` in `run` (powerpoint.rs:151) is Microsoft's own remedy. There before.
   - `ci.yml` names no shell, and [GitHub's default on Windows is pwsh](https://docs.github.com/en/actions/reference/workflows-and-actions/workflow-syntax), so the new script tests should fail there too.
2. **If only pptdif is ended, its PowerShell goes on without the lock.** Windows [doesn't end child processes](https://learn.microsoft.com/en-us/windows/win32/procthread/terminating-a-process), and only pptdif holds the lock (powerpoint.rs:130).
   - A retry then works in the same PowerPoint. `Close-Copies` closes every `pptdif-images-` copy, so each run closes the other's, and either may quit PowerPoint or mix up the macro setting. "No other run is at work" (common.ps1:60) is wrong here.
   - ba9f38b; the script before it closed only its own paths.
3. **`--force` can lose both the old and the new report.** 4ca358f. Reproduced twice:
   - Folder that takes no new file (output.rs:131): with `chmod 500` and `ulimit -f 100`, the old report is gone and 51,200 bytes of the new one are there. Any error of `beside` leads here, not only missing rights.
   - Old file half written, then `persist` fails (output.rs:139-142): the new file is deleted with the error. I simulated the full disk with a small library and had a link lead into a closed folder: 1,000 bytes are left. By reading, the same happens with a link to another disk, or on Windows with a program that holds the old file without delete sharing.
4. **`--force`, interrupted, leaves half a report.** Reproduced: `report.html` has 1,000 bytes and the whole report is beside it as `.pptdif-gdr3yj`. Nothing says so or ever removes it. The old report was safe here before 4ca358f. The window is short on a local disk, longer on a share.
5. **The user's macro setting can stay at 3 (macros off), and nobody is told.** ba9f38b.
   - A run ended while a copy opens leaves 3. The next run takes 3 for the user's own and gives it back, though the old folder's `state.txt` has the right value. Reproduced: `security = 3` plus a leftover copy ends with `macros 3`.
   - If the busy time ends between two calls after the 20 seconds, export.ps1:93 deletes the state although the setting isn't back. Reproduced: `busy = 6..88` and `6..90` end with exit 0, state none, setting 3. This window is very short.
   - A hidden PowerPoint left between two decks is never quit, for the same reason: nobody reads the old state.
6. **A closed report can become open to others.** 4ca358f. Reproduced: while a 0600 report is replaced, the file beside it is 0644. If the disk fills, that one takes its place, and stays 0644. On Windows it would have the folder's rights (output.rs:115, 142).
7. **With a dialog open, the reason given helps nobody.** Reproduced: "PowerPoint did not export them (Call was rejected by callee.)" or "(PowerPoint did not say its Presentations)". A dialog now ends in this path after 20 seconds, so the text that mentions a dialog is rarely reached. ba9f38b.
8. **Folders and decks count as pptdif's by name alone.** ba9f38b.
   - `clear` (powerpoint.rs:141) removes any folder `pptdif-images-*` in the temporary folder that is an hour old, such as somebody's `pptdif-images-out`.
   - Reproduced: the user's open `D:\work\pptdif-images-2024\1\deck.pptx` is closed; by [Microsoft's description](https://learn.microsoft.com/en-us/office/vba/api/powerpoint.presentation.close) check whether unsaved work is lost. Compare with the temporary folder's path as well.
9. **Documents that aren't true.**
   - ARCHITECTURE.md ("a write that fails leaves the old report"), README.md, and the comment at output.rs:119: see 3 and 4.
   - PLAN.md:167 says the scripts ran on 5.1 in CI. The last CI run was on 1e58af6, before they existed.
   - PLAN.md says a dialog left open ends the command "after some minutes". By the code it is about 40 seconds, unless a call hangs.

## The 14 old faults
1. Gone for up to 20 seconds of being busy. After that the copy stays, with a warning, but see 5.
2. Partly: a later report removes the folder, and comparing.md says so. Without a later one it stays, and no run mentions it.
3. Gone: there is no sync any more.
4. Gone in the normal case; see 6.
5. Gone, except for 2.
6. Gone.
7. Gone for a new report; new with `--force`, see 4.
8. Gone.
9. Gone, in the listing and in JSON.
10. Gone (`p`, `ppt`, `slides`, `./p`).
11. Gone.
12. Gone, at the price of 3.
13. Gone without `--force`. With it, a pipe that nobody reads still waits for ever, as it does in a shell.
14. The Task Manager is named now. The Korean tooltip still has pptdif's own English: "PowerPoint did not export them", "PowerShell failed", "cannot copy", "no reason given" (powerpoint.rs:112, 166, 190, 239).

## Tests
- `Host::draw`, the lock, `clear`, and the time limit are tested under `cfg(unix)` only, never on the one system that uses them.
- Tested nowhere: the colon in a name on Windows, a `persist` that fails after a half write, a write that fails in a closed folder, the way without `persist_noclobber`, and a macro setting left by an earlier run.
- The stand-in differs from PowerPoint in two ways: `Quit` ends it at once, and an `Open` held by a dialog returns.

## Suspicions
- Right after `Quit`, POWERPNT may still be listed. The next report then takes it for the user's, starts a new one, and never quits it, or fails with an error that isn't retried. Two reports at once would meet this.
- Two sessions with different `TEMP` folders don't share the lock, but do share PowerPoint.
- A share may report a write error only on closing. Rust drops it, and the whole copy beside is already being deleted.

## In order
- Decks are refused by link, hard link, other case, and `..`, and stayed the same. Folders, a trailing slash, an empty name, `/dev/null`, a 300-letter name, and read-only files behave. stderr stayed empty.
- By the sources of `std` and `tempfile`: `remove_dir_all` follows no link or junction, and the old file's handle is closed before `persist`.
- Scripts by reading for 5.1: no double quotes, ASCII only, both busy codes right, arrays of one stay arrays, files are UTF-8.
- With the stand-in: a failed open, export, close, or quit costs only its own images. A PowerPoint that dies ends the script. One with a window isn't quit, even with a leftover copy in it.
- The Korean sentences read naturally.

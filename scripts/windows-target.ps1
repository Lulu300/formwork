# Keeps the compiled dependencies of the Windows job between its runs, in one folder of the
# runner: `formwork-target`, beside the runner's work folder. The path never changes, because
# some build scripts write absolute paths into what they generate, and each run has its own
# checkout.
#
# The folder serves one job at a time. `take` writes the job's checkout into its `owner`
# file, and only `release`, after a job that passed, writes `released` there. So:
# - `released`: the last job ended well. This one builds on what it left.
# - It names a running job: this one builds in the `target` of its checkout, as it would alone.
# - Anything else, or no file: the last job failed or was stopped. What it left is deleted, unread.
# `release` first removes everything built from this repository: the next job always
# compiles our crates from its own checkout.
#
# Usage: scripts/windows-target.ps1 take|release (PowerShell 7, in the Windows job)
# A failure here never fails the job: it only leads to a build from nothing.
param([Parameter(Mandatory)][ValidateSet('take', 'release')][string]$Action)
Set-StrictMode -Version Latest
$ErrorActionPreference = 'Stop'

# What old versions of the dependencies and of Rust may add up to. Beyond, all of it goes.
$maxSize = 10GB
# No job runs that long: an older owner is gone, even when its checkout was left behind.
$maxHours = 3
$checkout = $env:GITHUB_WORKSPACE

# Marks the folder as this job's, and says whether what it holds can be used. The open file
# is the lock between two jobs that start together: the second fails to open it.
function Lock-Folder {
    $file = [IO.File]::Open($owner, 'OpenOrCreate', 'ReadWrite', 'None')
    try {
        $last = [IO.StreamReader]::new($file).ReadToEnd()
        $age = (Get-Date) - (Get-Item $owner).LastWriteTime
        # `Exists` is false, without an error, for a text that is no path (a power cut can leave one).
        if ([IO.Directory]::Exists($last) -and $age.TotalHours -lt $maxHours) {
            throw "in use by the job in $last"
        }
        $file.SetLength(0)
        $file.Write([Text.Encoding]::UTF8.GetBytes($checkout))
        $file.Flush($true)
    } finally {
        $file.Dispose()
    }
    $last -eq 'released'
}

try {
    $folder = Join-Path (Split-Path (Split-Path (Split-Path $checkout))) 'formwork-target'
    $owner = Join-Path $folder 'owner'
    $target = Join-Path $folder 'target'
    if ($Action -eq 'take') {
        New-Item -ItemType Directory -Force $folder | Out-Null
        if (-not (Lock-Folder) -and (Test-Path $target)) {
            'The last job did not finish: deleting what it left.'
            Remove-Item -Recurse -Force $target
        }
        $found = Test-Path $target
        Add-Content $env:GITHUB_ENV "CARGO_TARGET_DIR=$target"
        "Building in $target, $($found ? 'with the dependencies of the last run' : 'from nothing')."
    } elseif ($env:CARGO_TARGET_DIR -eq $target) {
        if ([IO.File]::ReadAllText($owner) -ne $checkout) { throw 'another job took the folder' }
        cargo clean --workspace
        if ($LASTEXITCODE -ne 0) { throw 'cargo clean failed' }
        $files = Get-ChildItem -Recurse -Force $target
        $ours = @($files | Where-Object Name -Like '*formwork*')
        if ($ours) { throw "cargo clean left $($ours[0])" }
        $size = ($files | Measure-Object Length -Sum).Sum
        if ($size -gt $maxSize) { Remove-Item -Recurse -Force $target }
        [IO.File]::WriteAllText($owner, 'released')
        '{0}: {1:N1} GB, {2}.' -f $target, ($size / 1GB), ($size -gt $maxSize ? 'too large, deleted' : 'kept')
    }
} catch {
    "$($Action -eq 'take' ? 'This job builds in its own checkout' : 'The next job starts from nothing'): $_"
}
'Free on the disk: {0:N1} GB.' -f ((Get-Item $checkout).PSDrive.Free / 1GB)
exit 0

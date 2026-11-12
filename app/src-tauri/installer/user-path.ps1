# Adds a folder to the user PATH or removes it, for the Formwork installer (hooks.nsh).
# Only the entries naming that folder change: the rest of the value keeps its text, its
# %VARIABLES% unexpanded and its registry type. Adding twice leaves one entry.
# Runs in Windows PowerShell 5.1, which every Windows 10 has.
param(
    [Parameter(Mandatory)] [ValidateSet('Add', 'Remove')] [string] $Action,
    [Parameter(Mandatory)] [string] $Folder
)
$ErrorActionPreference = 'Stop'

$key = [Microsoft.Win32.Registry]::CurrentUser.CreateSubKey('Environment')
try {
    $old = [string] $key.GetValue('Path', '', 'DoNotExpandEnvironmentNames')
    $kind = if ($key.GetValueNames() -contains 'Path') { $key.GetValueKind('Path') } else { 'ExpandString' }
    # `-ne` ignores case, like Windows paths.
    $new = ($old -split ';' | Where-Object { $_.TrimEnd('\') -ne $Folder.TrimEnd('\') }) -join ';'
    if ($Action -eq 'Add') {
        # A value ending with `;` keeps its ending, so that Remove gives it back unchanged.
        $new = if (-not $new) { $Folder } elseif ($new.EndsWith(';')) { "$new$Folder;" } else { "$new;$Folder" }
    }
    if ($new -eq $old) {
        return
    }
    if ($new) {
        $key.SetValue('Path', $new, $kind)
    } else {
        $key.DeleteValue('Path')
    }
} finally {
    $key.Close()
}

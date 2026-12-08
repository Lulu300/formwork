# Builds the Windows installer: one unsigned NSIS setup file, x64, for Windows 10 or later,
# that installs the app and the `formwork` CLI for the current user and puts the CLI on the
# user PATH (app/src-tauri/installer/hooks.nsh). The app runs that CLI, in the `bin` folder
# of its install folder, to draw diagrams (V4-D9). Both programs link the C runtime
# statically (.cargo/config.toml). The install folder also gets THIRD_PARTY_NOTICES.txt, the
# licences of the third-party code inside. The programs name no folder of the build machine:
# panic locations show /cargo\…, /rustup\… or /formwork\… instead. The script then checks
# the setup file it wrote, without installing it. The setup file is also what the app's
# updater runs: the script signs it for the updater (as scripts/sign-update.sh does).
#
# Usage: scripts/package-windows.ps1 (PowerShell 7)
# Builds the `release` profile; FORMWORK_DIST=1 builds `dist` (full LTO), for a final release.
# Needs: rustup with the x86_64-pc-windows-msvc target, the Visual Studio C++ build tools,
# Node and npm. 7-Zip is optional: with it, the script lists the files of the setup file.
# Installs nothing but the app's npm packages; Tauri downloads NSIS on its first build.
# Writes: target/package/Formwork-<version>-windows-x64-setup.exe, its .sha256 file and its
# .sig file (the updater signature, when TAURI_SIGNING_PRIVATE_KEY is set).
Set-StrictMode -Version Latest
$ErrorActionPreference = 'Stop'

$target = 'x86_64-pc-windows-msvc'
$buildProfile = if ($env:FORMWORK_DIST) { 'dist' } else { 'release' }
$root = Split-Path -Parent $PSScriptRoot
Set-Location $root

# Runs a program and stops the script when it fails.
function Invoke-Checked {
    # Always an array: splatting a single string would pass its characters.
    $program = $args[0]
    $arguments = @($args | Select-Object -Skip 1)
    & $program @arguments
    if ($LASTEXITCODE -ne 0) {
        throw "$program failed with exit code $LASTEXITCODE"
    }
}

# Fails when a program loads the Visual C++ runtime DLLs, which a clean Windows lacks.
function Assert-StaticRuntime($program) {
    if (-not (Test-Path $program)) {
        throw "$program is missing"
    }
    $dlls = Invoke-Checked $dumpbin /nologo /dependents $program |
        Where-Object { $_ -match '^\s+\S+\.dll$' } | ForEach-Object { $_.Trim() }
    "$(Split-Path -Leaf $program) loads: $($dlls -join ', ')"
    $runtime = $dlls | Where-Object { $_ -match '^(vcruntime|msvcp)' }
    if ($runtime) {
        throw "$program needs the Visual C++ runtime: $($runtime -join ', ')"
    }
}

# A program's bytes as text, each byte one character, to search its strings.
function Get-BinaryText($program) {
    [Text.Encoding]::ASCII.GetString([IO.File]::ReadAllBytes($program))
}

# Whether a program's bytes name merman, the diagram renderer, as its strings do.
function Test-Renderer($program) {
    (Get-BinaryText $program).Contains('merman')
}

# Fails when a program names a build folder or any user's home folder, in any case, as
# Windows paths ignore it, and with either separator.
function Assert-NoBuildPaths($program) {
    $folders = @($remaps.Keys | ForEach-Object { "$_\"; "$($_.Replace('\', '/'))/" })
    $pattern = (@($folders) + '/Users/', '/home/', 'C:\Users\' |
        ForEach-Object { [regex]::Escape($_) }) -join '|'
    # The printable runs of the program, as `strings` lists them.
    $found = @((Get-BinaryText $program) -split '[^\x20-\x7e]+' | Where-Object { $_ -match $pattern })
    "$(Split-Path -Leaf $program): $($found.Count) build-machine paths"
    if ($found) {
        throw "$program names build-machine folders:`n$(($found | Select-Object -First 5) -join "`n")"
    }
}

if (-not $IsWindows) {
    throw 'this script builds the Windows installer'
}
foreach ($tool in 'rustup', 'cargo', 'node', 'npm', 'npx') {
    if (-not (Get-Command $tool -ErrorAction SilentlyContinue)) {
        throw "$tool not found in PATH"
    }
}
if ((Invoke-Checked rustup target list --installed) -notcontains $target) {
    throw "the Rust target $target is missing; add it with: rustup target add $target"
}
# dumpbin lists the DLLs a program loads. It comes with the C++ build tools.
$vswhere = "${env:ProgramFiles(x86)}\Microsoft Visual Studio\Installer\vswhere.exe"
$dumpbin = if (Test-Path $vswhere) {
    Invoke-Checked $vswhere -latest -products * -find 'VC\Tools\MSVC\**\bin\Hostx64\x64\dumpbin.exe' |
        Select-Object -First 1
}
if (-not $dumpbin) {
    throw 'dumpbin not found: install the Visual Studio C++ build tools'
}
$sevenZip = (Get-Command 7z -ErrorAction SilentlyContinue)?.Source
if (-not $sevenZip -and (Test-Path "$env:ProgramFiles\7-Zip\7z.exe")) {
    $sevenZip = "$env:ProgramFiles\7-Zip\7z.exe"
}

# The workspace version, e.g. `path+file:///C:/…/crates/cli#formwork@1.0.0` → 1.0.0.
$version = (Invoke-Checked cargo pkgid -p formwork) -replace '.*@', ''
$out = Join-Path $root 'target\package'
$name = "Formwork-$version-windows-x64-setup.exe"
$setup = Join-Path $out $name
# The CLI has its own target folder, apart from the app build in target\<profile>: should the
# app binary ever be named Formwork.exe, it would overwrite formwork.exe, since Windows names
# ignore case. installer/hooks.nsh reads the CLI from `FORMWORK_CLI`.
$cli = Join-Path $root "target\$target\$buildProfile\formwork.exe"
# Tauri keeps the Cargo binary name, and the setup file installs it under that name.
$app = Join-Path $root "target\$buildProfile\formwork-app.exe"
$notices = Join-Path $root 'THIRD_PARTY_NOTICES.txt'
if (-not (Test-Path $notices)) {
    throw "$notices is missing; write it with: node scripts/notices.mjs"
}

# The release programs must not name the build machine's folders (FIX-24): the home folder,
# the checkout, and Cargo's and rustup's folders, which hold the sources of the dependencies
# and of the standard library. Panic locations and `file!()` show a short prefix instead,
# then the path inside, e.g. /cargo\registry\src\index.crates.io-…\serde-1.0.228\src\lib.rs.
$cargoHome = if ($env:CARGO_HOME) { $env:CARGO_HOME } else { Join-Path $HOME '.cargo' }
$rustupHome = if ($env:RUSTUP_HOME) { $env:RUSTUP_HOME } else { Join-Path $HOME '.rustup' }
# rustc applies the last prefix that matches: the home folder, which holds the others, first.
$remaps = [ordered]@{}
foreach ($pair in ($HOME, '~'), ($root, '/formwork'), ($cargoHome, '/cargo'), ($rustupHome, '/rustup')) {
    $remaps[[IO.Path]::GetFullPath($pair[0]).TrimEnd('\')] = $pair[1]
}
$rustflags = foreach ($folder in $remaps.Keys) {
    # Cargo splits these flags at spaces.
    if ($folder -match '\s') {
        throw "the build folder '$folder' holds a space"
    }
    "--remap-path-prefix=$folder=$($remaps[$folder])"
}
# Cargo adds them to the rustflags of .cargo/config.toml, which link the C runtime statically.
$env:CARGO_TARGET_X86_64_PC_WINDOWS_MSVC_RUSTFLAGS = $rustflags -join ' '

Write-Host "==> Building the CLI $version"
# `--locked` fails on an outdated Cargo.lock, which the whole workspace shares.
Invoke-Checked cargo build --profile $buildProfile --locked -p formwork --target $target

Write-Host "==> Building the app $version and the setup file"
# The notices go into the install folder (`bundle.resources`), through a config file that
# Tauri merges with tauri.conf.json: a JSON argument would lose its quotes on the way to npx.
$work = New-Item -ItemType Directory (Join-Path ([IO.Path]::GetTempPath()) "formwork-$(New-Guid)")
Push-Location app
try {
    $config = Join-Path $work 'notices.json'
    @{ bundle = @{ resources = @{ $notices = 'THIRD_PARTY_NOTICES.txt' } } } |
        ConvertTo-Json -Depth 4 | Set-Content -Encoding utf8NoBOM $config
    Invoke-Checked npm ci
    # npx.cmd, not `npm run tauri build -- …` or npx.ps1: PowerShell drops the `--` it would pass
    # to a .ps1 script, and Tauri needs it to pass --profile on to Cargo. The `--` is quoted:
    # bare, PowerShell takes it as the end of Invoke-Checked's parameters and drops it.
    $env:FORMWORK_CLI = $cli
    Invoke-Checked npx.cmd tauri build --bundles nsis --config $config '--' --profile $buildProfile
} finally {
    Pop-Location
    Remove-Item -Recurse -Force $work
}
if (Test-Path $out) {
    Remove-Item -Recurse -Force $out
}
New-Item -ItemType Directory $out | Out-Null
Copy-Item (Join-Path $root "target\$buildProfile\bundle\nsis\Formwork_${version}_x64-setup.exe") $setup

Write-Host '==> Checking the setup file'
$info = (Get-Item $setup).VersionInfo
if ($info.ProductVersion -ne $version) {
    throw "the setup file version is '$($info.ProductVersion)', not $version"
}
Assert-StaticRuntime $cli
Assert-StaticRuntime $app
$cliVersion = Invoke-Checked $cli --version
if ($cliVersion -ne "formwork $version") {
    throw "formwork --version prints '$cliVersion'"
}
# Only the CLI links the diagram renderer (V4-D9).
if (-not (Test-Renderer $cli)) {
    throw "$cli does not contain the diagram renderer"
}
if (Test-Renderer $app) {
    throw "$app contains the diagram renderer"
}
Assert-NoBuildPaths $cli
Assert-NoBuildPaths $app
# The diagram helper answers this version: its header only, for a request with no diagram.
$header = "{""protocol"":1,""version"":""$version"",""diagrams"":[]}" | & $cli render-diagrams |
    Select-Object -First 1
if ($header -ne "{""protocol"":1,""version"":""$version""}") {
    throw "the diagram helper answers '$header'"
}
if ($sevenZip) {
    $files = Invoke-Checked $sevenZip l -ba -slt $setup |
        Where-Object { $_ -like 'Path = *' } | ForEach-Object { $_.Substring(7) }
    "setup file contents: $($files -join ', ')"
    foreach ($file in (Split-Path -Leaf $app), 'bin\formwork.exe', 'THIRD_PARTY_NOTICES.txt') {
        if (-not ($files | Where-Object { $_ -eq $file -or $_ -like "*\$file" })) {
            throw "$file is missing from the setup file"
        }
    }
} else {
    Write-Warning '7-Zip not found: the files inside the setup file are not checked'
}

$hash = (Get-FileHash -Algorithm SHA256 $setup).Hash.ToLowerInvariant()
# The format of `shasum -a 256`, as for the macOS package.
[IO.File]::WriteAllText("$setup.sha256", "$hash  $name`n")

# The updater signature, bound to this version. The key and its password come from
# TAURI_SIGNING_PRIVATE_KEY and TAURI_SIGNING_PRIVATE_KEY_PASSWORD; neither is printed.
if ($env:TAURI_SIGNING_PRIVATE_KEY) {
    Push-Location app
    try {
        # The CLI prints the signature, which is public.
        Invoke-Checked npx.cmd tauri signer sign --app-version $version $setup | Out-Null
    } finally {
        Pop-Location
    }
    if (-not (Test-Path "$setup.sig")) {
        throw "$name.sig was not written"
    }
    "signed:  $name.sig"
} elseif ($env:FORMWORK_DIST) {
    throw 'a dist build signs its update file: set TAURI_SIGNING_PRIVATE_KEY'
} else {
    Write-Warning "TAURI_SIGNING_PRIVATE_KEY is not set: $name gets no update signature"
}
Write-Host '==> Done'
"setup:  $setup ({0:N1} MB)" -f ((Get-Item $setup).Length / 1MB)
"sha256: $hash"

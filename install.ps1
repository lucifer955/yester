# Install yester on Windows (PowerShell):
#
#   irm https://raw.githubusercontent.com/lucifer955/yester/main/install.ps1 | iex
#
# Options (environment variables):
#   $env:YESTER_VERSION = "v0.5.0"        install a specific release instead of the latest
#   $env:YESTER_INSTALL_DIR = "C:\tools"  install somewhere else
#                                       (default: %LOCALAPPDATA%\Programs\yester, no admin needed)

function Install-Yester {
    $ErrorActionPreference = 'Stop'
    $ProgressPreference = 'SilentlyContinue'  # much faster downloads on Windows PowerShell 5

    $Repo = 'lucifer955/yester'
    $Version = if ($env:YESTER_VERSION) { $env:YESTER_VERSION } else { 'latest' }
    $BaseUrl = if ($env:YESTER_BASE_URL) {
        $env:YESTER_BASE_URL
    } elseif ($Version -eq 'latest') {
        "https://github.com/$Repo/releases/latest/download"
    } else {
        "https://github.com/$Repo/releases/download/$Version"
    }

    # x64 binaries also run on Windows on ARM through emulation.
    if (-not [Environment]::Is64BitOperatingSystem) {
        throw 'yester install: a 64-bit Windows is required.'
    }
    $Asset = 'yester-x86_64-windows.zip'

    $Dir = if ($env:YESTER_INSTALL_DIR) {
        $env:YESTER_INSTALL_DIR
    } else {
        Join-Path $env:LOCALAPPDATA 'Programs\yester'
    }

    function Get-File($Url, $OutFile) {
        if ($Url -match '^https?://') {
            [Net.ServicePointManager]::SecurityProtocol = [Net.SecurityProtocolType]::Tls12
            Invoke-WebRequest -UseBasicParsing -Uri $Url -OutFile $OutFile
        } else {
            Copy-Item -Path $Url -Destination $OutFile  # local folder, used for testing
        }
    }

    $Tmp = Join-Path ([IO.Path]::GetTempPath()) ("yester-install-" + [guid]::NewGuid())
    New-Item -ItemType Directory -Path $Tmp | Out-Null
    try {
        Write-Host "Downloading $Asset ($Version)..."
        $Zip = Join-Path $Tmp $Asset
        Get-File "$BaseUrl/$Asset" $Zip
        Get-File "$BaseUrl/$Asset.sha256" "$Zip.sha256"

        $Expected = ((Get-Content "$Zip.sha256" -Raw).Trim() -split '\s+')[0].ToLower()
        $Actual = (Get-FileHash $Zip -Algorithm SHA256).Hash.ToLower()
        if ($Expected -ne $Actual) {
            throw 'yester install: checksum mismatch; not installing.'
        }

        Expand-Archive -Path $Zip -DestinationPath $Tmp -Force
        New-Item -ItemType Directory -Path $Dir -Force | Out-Null
        Copy-Item -Path (Join-Path $Tmp 'yester.exe') -Destination $Dir -Force
    } finally {
        Remove-Item -Recurse -Force $Tmp -ErrorAction SilentlyContinue
    }

    $Exe = Join-Path $Dir 'yester.exe'
    Write-Host "Installed $(& $Exe --version) to $Exe"

    # Add the folder to the user's PATH (no admin needed).
    $UserPath = [Environment]::GetEnvironmentVariable('Path', 'User')
    $Entries = if ($UserPath) { $UserPath -split ';' } else { @() }
    if ($Entries -notcontains $Dir) {
        $NewPath = (@($Entries | Where-Object { $_ }) + $Dir) -join ';'
        [Environment]::SetEnvironmentVariable('Path', $NewPath, 'User')
        Write-Host "Added $Dir to your PATH. Open a new terminal to use 'yester' everywhere."
    }
    if (($env:Path -split ';') -notcontains $Dir) {
        $env:Path = "$env:Path;$Dir"
    }

    if (-not (Get-Command git -ErrorAction SilentlyContinue)) {
        Write-Host 'Note: yester needs git: winget install Git.Git'
    }
    if (-not (Get-Command gh -ErrorAction SilentlyContinue)) {
        Write-Host 'Note: to sync with GitHub, install gh: winget install GitHub.cli'
    }

    Write-Host ''
    Write-Host "Next: run 'yester setup'"
}

Install-Yester

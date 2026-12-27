param(
    [Parameter(Mandatory = $true)]
    [ValidateSet("optinel-shell", "optinel-data")]
    [string]$Product,

    [Parameter(Mandatory = $true)]
    [string]$Version,

    [Parameter(Mandatory = $true)]
    [string]$SourceDir,

    [string]$OutDir = "dist",

    [ValidateSet("x64", "x86")]
    [string]$Arch = "x64",

    [string]$IconPath = "resources/windows/optinel.ico"
)

$ErrorActionPreference = "Stop"
$repoRoot = (Resolve-Path (Join-Path $PSScriptRoot "..\..")).Path
$installerDir = $PSScriptRoot

$products = @{
    "optinel-shell" = @{
        ProductName        = "Optinel Shell"
        ExeName            = "optinel-shell.exe"
        UpgradeCode        = "5C95DF71-F046-4E35-831D-7ADDFD131ED1"
        InstallDirName     = "Optinel Shell"
        RegistryKey        = "OptinelShell"
        BundleId           = "OptinelShell"
        ProductDescription = "Optinel Shell - SSH, SFTP, Terminal, Port Forwarding"
    }
    "optinel-data" = @{
        ProductName        = "Optinel Data"
        ExeName            = "optinel-data.exe"
        UpgradeCode        = "0C71B198-9B4D-43E3-A992-E316FD22231A"
        InstallDirName     = "Optinel Data"
        RegistryKey        = "OptinelData"
        BundleId           = "OptinelData"
        ProductDescription = "Optinel Data - Database, Redis, MongoDB, SQL"
    }
}

$config = $products[$Product]
$resolvedSourceDir = (Resolve-Path $SourceDir).Path
# -OutDir / -IconPath 既接受相对仓库根的路径，也接受绝对路径（CI 传的是
# ${{ github.workspace }}\dist-product）。Join-Path 遇到绝对路径会拼出
# `D:\a\optinel\optinel\D:\a\optinel\optinel\dist-product` 这种非法路径。
function Resolve-RepoPath([string]$Path) {
    if ([System.IO.Path]::IsPathRooted($Path)) {
        return (Resolve-Path -LiteralPath $Path).Path
    }
    return (Resolve-Path -LiteralPath (Join-Path $repoRoot $Path)).Path
}

$resolvedIconPath = Resolve-RepoPath $IconPath
$resolvedOutDir = if ([System.IO.Path]::IsPathRooted($OutDir)) {
    $OutDir
} else {
    Join-Path $repoRoot $OutDir
}
New-Item -ItemType Directory -Force -Path $resolvedOutDir | Out-Null

$msiVersion = ($Version -split "-")[0]
if ($msiVersion -notmatch "^\d+\.\d+\.\d+$") {
    $msiVersion = "0.0.0"
}

$msiPath = Join-Path $resolvedOutDir "$Product-$Version-$Arch.msi"
$exePath = Join-Path $resolvedOutDir "$Product-$Version-$Arch.exe"

$commonDefines = @(
    "-d", "ProductName=$($config.ProductName)",
    "-d", "ProductDescription=$($config.ProductDescription)",
    "-d", "Version=$msiVersion",
    "-d", "SourceDir=$resolvedSourceDir",
    "-d", "ExeName=$($config.ExeName)",
    "-d", "UpgradeCode=$($config.UpgradeCode)",
    "-d", "InstallDirName=$($config.InstallDirName)",
    "-d", "RegistryKey=$($config.RegistryKey)",
    "-d", "IconPath=$resolvedIconPath"
)

& wix build (Join-Path $installerDir "optinel-product.wxs") `
    -ext WixToolset.UI.wixext `
    -culture en-US `
    -loc (Join-Path $installerDir "optinel.wxl") `
    -arch $Arch `
    @commonDefines `
    -out $msiPath
if ($LASTEXITCODE -ne 0) {
    throw "wix build failed for $Product MSI"
}

& wix build (Join-Path $installerDir "optinel-product-bundle.wxs") `
    -ext WixToolset.BootstrapperApplications.wixext `
    -arch $Arch `
    -d "ProductName=$($config.ProductName)" `
    -d "Version=$msiVersion" `
    -d "BundleId=$($config.BundleId)" `
    -d "IconPath=$resolvedIconPath" `
    -d "MsiPath=$msiPath" `
    -out $exePath
if ($LASTEXITCODE -ne 0) {
    throw "wix build failed for $Product bundle"
}

Write-Host "Built $msiPath"
Write-Host "Built $exePath"

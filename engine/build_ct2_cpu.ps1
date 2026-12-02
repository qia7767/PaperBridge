param(
    [Parameter(Mandatory=$true)][string]$Source,
    [Parameter(Mandatory=$true)][string]$BuildRoot,
    [Parameter(Mandatory=$true)][string]$Python,
    [string]$CMake = 'cmake'
)
$ErrorActionPreference = 'Stop'
$ct2Source = (Resolve-Path -LiteralPath $Source).Path
$ct2Build = [System.IO.Path]::GetFullPath($BuildRoot)
$ct2Install = Join-Path $ct2Build 'install'
& $CMake -S $ct2Source -B (Join-Path $ct2Build 'native') -G 'Visual Studio 17 2022' -A x64 '-DCMAKE_CXX_FLAGS=/utf-8' -DWITH_MKL=OFF -DWITH_DNNL=OFF -DWITH_RUY=ON -DOPENMP_RUNTIME=NONE -DWITH_CUDA=OFF -DBUILD_CLI=OFF -DBUILD_TESTS=OFF "-DCMAKE_INSTALL_PREFIX=$ct2Install"
if ($LASTEXITCODE -ne 0) { throw 'CTranslate2 configure failed' }
& $CMake --build (Join-Path $ct2Build 'native') --config Release --parallel 2
if ($LASTEXITCODE -ne 0) { throw 'CTranslate2 build failed' }
& $CMake --install (Join-Path $ct2Build 'native') --config Release
if ($LASTEXITCODE -ne 0) { throw 'CTranslate2 install failed' }
$ct2Dll = Get-ChildItem -LiteralPath $ct2Install -Recurse -Filter ctranslate2.dll | Select-Object -First 1
if (-not $ct2Dll) { throw 'CTranslate2 DLL is missing' }
Copy-Item -LiteralPath $ct2Dll.FullName -Destination (Join-Path $ct2Source 'python/ctranslate2/ctranslate2.dll')
$ct2PreviousRoot = $env:CTRANSLATE2_ROOT
$ct2PreviousJobs = $env:CMAKE_BUILD_PARALLEL_LEVEL
$ct2PreviousFlags = $env:CL
try {
    $env:CTRANSLATE2_ROOT = $ct2Install
    $env:CMAKE_BUILD_PARALLEL_LEVEL = '2'
    $env:CL = '/utf-8'
    Push-Location (Join-Path $ct2Source 'python')
    try {
        & $Python setup.py bdist_wheel --dist-dir (Join-Path $ct2Build 'wheels')
        if ($LASTEXITCODE -ne 0) { throw 'CTranslate2 Python wheel build failed' }
    } finally { Pop-Location }
} finally {
    $env:CTRANSLATE2_ROOT = $ct2PreviousRoot
    $env:CMAKE_BUILD_PARALLEL_LEVEL = $ct2PreviousJobs
    $env:CL = $ct2PreviousFlags
}

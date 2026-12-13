# Prepara o runtime embutido do instalador Windows:
#   Pi standalone (fixado) + OfficeCLI + pi-code, em
#   src-tauri/resources/pi-runtime e pi-packages.
# Corre na máquina de build (GitHub Actions windows-latest ou um
# Windows de desenvolvimento) — nunca no PC do utilizador final.
# Requer: PowerShell, Node 22+ e npm (só para empacotar o pi-code).
$ErrorActionPreference = "Stop"

$PiVersao = "1.8.0"          # última dentro do intervalo suportado 1.0-1.8
$OfficeCliVersao = "v1.0.164"
$PiCodeVersao = "1.10.2"

$Raiz = Split-Path -Parent $PSScriptRoot
$Runtime = Join-Path $Raiz "src-tauri\resources\pi-runtime"
$Packages = Join-Path $Raiz "src-tauri\resources\pi-packages"
$Temp = Join-Path ([System.IO.Path]::GetTempPath()) "assistente-runtime"
New-Item -ItemType Directory -Force $Runtime, $Packages, $Temp | Out-Null

function Descarregar($Url, $Destino) {
    Write-Host "A descarregar $Url"
    Invoke-WebRequest -Uri $Url -OutFile $Destino
    if (-not (Test-Path $Destino) -or (Get-Item $Destino).Length -eq 0) {
        throw "Download falhou ou veio vazio: $Url"
    }
}

# 1. Pi standalone oficial (sem Node embutido).
$PiZip = Join-Path $Temp "pi-windows-x64.zip"
Descarregar "https://github.com/earendil-works/pi/releases/download/v$PiVersao/pi-windows-x64.zip" $PiZip
$PiExtraido = Join-Path $Temp "pi"
Expand-Archive -Force $PiZip $PiExtraido
$PiExe = Get-ChildItem -Recurse $PiExtraido -Filter "pi.exe" | Select-Object -First 1
if (-not $PiExe) { throw "pi.exe não encontrado dentro de pi-windows-x64.zip" }
Copy-Item -Recurse -Force (Join-Path $PiExe.DirectoryName "*") $Runtime
& (Join-Path $Runtime "pi.exe") --version

# 2. OfficeCLI (binário único, Apache-2.0).
Descarregar "https://github.com/iOfficeAI/OfficeCLI/releases/download/$OfficeCliVersao/officecli-win-x64.exe" (Join-Path $Runtime "officecli.exe")

# 3. pi-code como package local, com dependências já instaladas.
$PiCodeTemp = Join-Path $Temp "pi-code"
New-Item -ItemType Directory -Force $PiCodeTemp | Out-Null
Push-Location $PiCodeTemp
try {
    npm pack "pi-code@$PiCodeVersao" | Out-Null
    $Tarball = Get-ChildItem -Filter "pi-code-*.tgz" | Select-Object -First 1
    tar -xzf $Tarball.FullName
    Push-Location "package"
    try { npm install --omit=dev --ignore-scripts --no-audit --no-fund | Out-Null }
    finally { Pop-Location }
    $Destino = Join-Path $Packages "pi-code"
    if (Test-Path $Destino) { Remove-Item -Recurse -Force $Destino }
    Copy-Item -Recurse "package" $Destino
} finally { Pop-Location }

# 4. Avisos de licenças de terceiros.
@"
# Avisos de terceiros

- Pi $PiVersao (earendil-works/pi) — MIT. Ver LICENSE incluído no pacote.
- pi-code $PiCodeVersao — MIT.
- OfficeCLI $OfficeCliVersao (iOfficeAI/OfficeCLI) — Apache-2.0.
- Microsoft Edge WebView2 Runtime — termos Microsoft; o instalador
  usa o bootstrapper oficial incorporado.
"@ | Set-Content -Encoding UTF8 (Join-Path $Runtime "THIRD-PARTY-NOTICES.md")

Write-Host "Runtime pronto em $Runtime e $Packages"
Get-ChildItem -Recurse $Runtime, $Packages |
    Measure-Object -Property Length -Sum |
    ForEach-Object { "Total embutido: {0:N1} MB" -f ($_.Sum / 1MB) }

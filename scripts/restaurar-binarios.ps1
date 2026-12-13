# Restaura os binários (ícones e mascote) a partir dos .b64 versionados
# em assets-base64/. A publicação no GitHub é feita por snapshot só-texto,
# por isso os binários viajam em base64 e são repostos antes do build.
$ErrorActionPreference = "Stop"
$raiz = Split-Path -Parent $PSScriptRoot
$origem = Join-Path $raiz "assets-base64"
Get-ChildItem -Recurse $origem -Filter *.b64 | ForEach-Object {
  $relativo = $_.FullName.Substring($origem.Length + 1) -replace '\.b64$',''
  $destino = Join-Path $raiz $relativo
  New-Item -ItemType Directory -Force (Split-Path -Parent $destino) | Out-Null
  $b64 = (Get-Content $_.FullName -Raw) -replace '\s',''
  [IO.File]::WriteAllBytes($destino, [Convert]::FromBase64String($b64))
  Write-Host "Restaurado $relativo"
}

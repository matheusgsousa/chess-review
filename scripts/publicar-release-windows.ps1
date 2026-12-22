param(
    [string]$Tag = "v0.1.0"
)

$ErrorActionPreference = "Stop"
$RepoRoot = Split-Path -Parent $PSScriptRoot
Push-Location $RepoRoot

$ResourcesDir = Join-Path $RepoRoot "src-tauri\resources"
$SfExeDest = Join-Path $ResourcesDir "stockfish.exe"
$CopyingDest = Join-Path $ResourcesDir "COPYING"

try {
    foreach ($cmd in @("node", "npm")) {
        if (-not (Get-Command $cmd -ErrorAction SilentlyContinue)) {
            throw "Ferramenta obrigatoria nao encontrada no PATH: $cmd. Instale o Node.js LTS antes de continuar."
        }
    }
    if (-not (Get-Command "cargo" -ErrorAction SilentlyContinue)) {
        throw "Rust/Cargo nao encontrado no PATH. Instale com: winget install --id Rustlang.Rustup"
    }

    $TempDir = Join-Path ([System.IO.Path]::GetTempPath()) ("chess-review-win-" + [System.Guid]::NewGuid().ToString("N"))
    New-Item -ItemType Directory -Force -Path $TempDir | Out-Null

    try {
        Write-Host "[1/4] Baixando Stockfish 19 oficial (Windows x64)..."
        $SfZip = Join-Path $TempDir "stockfish.zip"
        $SfExtract = Join-Path $TempDir "extract"
        Invoke-WebRequest -Uri "https://github.com/official-stockfish/Stockfish/releases/download/sf_19/stockfish-windows-x86-64-universal.zip" -OutFile $SfZip
        Expand-Archive -Path $SfZip -DestinationPath $SfExtract -Force

        $SfExe = Get-ChildItem -Path $SfExtract -Recurse -Filter "stockfish*.exe" | Select-Object -First 1
        if (-not $SfExe) { throw "stockfish.exe nao encontrado no pacote baixado." }

        New-Item -ItemType Directory -Force -Path $ResourcesDir | Out-Null
        Copy-Item -Path $SfExe.FullName -Destination $SfExeDest -Force
        Invoke-WebRequest -Uri "https://raw.githubusercontent.com/official-stockfish/Stockfish/sf_19/Copying.txt" -OutFile $CopyingDest

        Write-Host "[2/4] Instalando dependencias e compilando app Tauri (NSIS + .exe)..."
        Push-Location (Join-Path $RepoRoot "ui")
        try {
            npm install
            if ($LASTEXITCODE -ne 0) { throw "Falha em npm install" }
            npm run tauri build -- --bundles nsis
            if ($LASTEXITCODE -ne 0) { throw "Falha em npm run tauri build" }
        } finally {
            Pop-Location
        }

        Write-Host "[3/4] Empacotando versao portatil e instalador em dist-release/..."
        $ExePath = Join-Path $RepoRoot "src-tauri\target\release\chess-review.exe"
        if (-not (Test-Path $ExePath)) { throw "Executavel nao encontrado em $ExePath" }

        $PortableStage = Join-Path $TempDir "portable"
        New-Item -ItemType Directory -Force -Path (Join-Path $PortableStage "resources") | Out-Null
        Copy-Item $ExePath (Join-Path $PortableStage "chess-review.exe") -Force
        Copy-Item $SfExeDest (Join-Path $PortableStage "resources\stockfish.exe") -Force
        Copy-Item $CopyingDest (Join-Path $PortableStage "resources\COPYING") -Force

        $OutDir = Join-Path $RepoRoot "dist-release"
        New-Item -ItemType Directory -Force -Path $OutDir | Out-Null
        $PortableZip = Join-Path $OutDir "chess-review-windows-x64-portable.zip"
        Compress-Archive -Path (Join-Path $PortableStage "*") -DestinationPath $PortableZip -Force

        $Installers = Get-ChildItem -Path (Join-Path $RepoRoot "src-tauri\target\release\bundle\nsis\*.exe") -ErrorAction SilentlyContinue
        if (-not $Installers -or $Installers.Count -eq 0) { throw "Instalador NSIS nao encontrado." }
        $Assets = @($PortableZip)
        foreach ($inst in $Installers) {
            $DestInst = Join-Path $OutDir $inst.Name
            Copy-Item $inst.FullName $DestInst -Force
            $Assets += $DestInst
        }

        Write-Host "[4/4] Publicando artefatos Windows na Release $Tag..."
        $HasGh = $false
        if (Get-Command "gh" -ErrorAction SilentlyContinue) {
            gh auth status *> $null
            if ($LASTEXITCODE -eq 0) { $HasGh = $true }
        }

        if ($HasGh) {
            gh release view $Tag *> $null
            if ($LASTEXITCODE -eq 0) {
                gh release upload $Tag @Assets --clobber
            } else {
                gh release create $Tag @Assets --target main --title "Chess Review $Tag" --latest
            }
            if ($LASTEXITCODE -ne 0) { throw "Falha ao enviar artefatos para a Release $Tag." }
            Write-Host "Sucesso! Pacotes Windows publicados na Release $Tag do GitHub."
        } else {
            Write-Host "GitHub CLI (gh) nao autenticado no Windows."
            Write-Host "Os pacotes Windows prontos foram salvos em: $OutDir"
            Start-Process explorer.exe $OutDir
        }
    } finally {
        if (Test-Path $TempDir) { Remove-Item -Recurse -Force $TempDir -ErrorAction SilentlyContinue }
    }
} finally {
    if (Test-Path $SfExeDest) { Remove-Item -Force $SfExeDest -ErrorAction SilentlyContinue }
    if (Test-Path $CopyingDest) { Remove-Item -Force $CopyingDest -ErrorAction SilentlyContinue }
    Pop-Location
}

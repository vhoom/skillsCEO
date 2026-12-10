param(
    # 构建配置，默认使用 Release。
    [ValidateSet('Debug', 'Release')]
    [string]$Configuration = 'Release'
)

$ErrorActionPreference = 'Stop'
$env:PATH = "$env:USERPROFILE\.cargo\bin;$env:PATH"
Push-Location -LiteralPath (Split-Path -Parent $PSScriptRoot)
try {
    New-Item -ItemType Directory -Path dist -Force | Out-Null
    $profileName = $Configuration.ToLowerInvariant()

    foreach ($arch in 'x64', 'x86') {
        $target = if ($arch -eq 'x64') { 'x86_64-pc-windows-msvc' } else { 'i686-pc-windows-msvc' }

        $cargoArguments = @('build', '--locked', '--target', $target, '--target-dir', 'target/package-build',
            '--config', "target.$target.rustflags=['-C','target-feature=+crt-static']")
        if ($Configuration -eq 'Release') { $cargoArguments += '--release' }
        & cargo @cargoArguments
        if ($LASTEXITCODE -ne 0) { throw "构建失败：$arch" }

        $binary = (Resolve-Path "target/package-build/$target/$profileName/SkillsCEO.exe").Path
        $version = [System.Diagnostics.FileVersionInfo]::GetVersionInfo($binary).ProductVersion
        if (-not $version) { throw "程序缺少构建日期版本：$arch" }
        Copy-Item -LiteralPath $binary -Destination "dist/SkillsCEO-$version-windows-$arch.exe" -Force
    }
} finally {
    Pop-Location
}

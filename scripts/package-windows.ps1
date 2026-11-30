$env:PATH = "$env:USERPROFILE\.cargo\bin;$env:PATH"
New-Item -ItemType Directory -Path dist -Force | Out-Null

foreach ($arch in 'x64', 'x86') {
    $target = if ($arch -eq 'x64') { 'x86_64-pc-windows-msvc' } else { 'i686-pc-windows-msvc' }

    cargo build --release --locked --target $target --target-dir target/package-build `
        --config "target.$target.rustflags=['-C','target-feature=+crt-static']"
    if ($LASTEXITCODE -ne 0) { throw "构建失败：$arch" }

    Copy-Item "target/package-build/$target/release/skillsceo.exe" `
        "dist/SkillsCEO-1.11.29-windows-$arch.exe" -Force
}
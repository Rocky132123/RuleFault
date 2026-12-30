@echo off
setlocal
if exist "%~dp0..\.cargo\bin\cargo.exe" (
    set "CARGO_HOME=%~dp0..\.cargo"
    set "RUSTUP_HOME=%~dp0..\.rustup"
    set "PATH=%~dp0..\.cargo\bin;%~dp0..\relay\probe\target\mingw64\bin;%PATH%"
)
cargo run --quiet --offline --locked --manifest-path "%~dp0probe\Cargo.toml" --example review -- %*
exit /b %errorlevel%

@echo off
setlocal
set "CARGO_NET_OFFLINE=true"
if /i "%~1"=="--workspace-tools" (
    set "CARGO_HOME=%~dp0..\.cargo"
    set "RUSTUP_HOME=%~dp0..\.rustup"
    set "PATH=%~dp0..\.cargo\bin;%~dp0..\relay\probe\target\mingw64\bin;%PATH%"
)
pushd "%~dp0" || exit /b 1
call :verify resolution || goto failed
cd probe || goto failed
call :verify simulate || goto failed
popd
exit /b 0

:verify
cargo fmt --check || exit /b 1
cargo clippy --locked --all-targets -- -D warnings || exit /b 1
cargo test --locked || exit /b 1
cargo run --locked --example %1 || exit /b 1
exit /b 0

:failed
popd
exit /b 1

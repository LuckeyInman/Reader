@echo off
setlocal
cd /d "%~dp0"
set "RUSTFLAGS=-C target-feature=+crt-static"
for %%A in (x86_64 i686) do (
  rustup target add %%A-pc-windows-msvc || exit /b 1
  call :build %%A Lite --no-default-features || exit /b 1
  call :build %%A Full || exit /b 1
)
exit /b 0

:build
cargo build --release --locked --target %1-pc-windows-msvc %3 || exit /b 1
set "dest=publish\%1-%2"
if not exist "%dest%" mkdir "%dest%"
copy /y "target\%1-pc-windows-msvc\release\Reader.exe" "%dest%\" || exit /b 1
copy /y GUIDE.md "%dest%\" || exit /b 1
exit /b 0

@echo off
setlocal
set "ROOT=%~dp0"
if "%ROOT:~-1%"=="\" set "ROOT=%ROOT:~0,-1%"
set "PATH=%USERPROFILE%\.cargo\bin;%PATH%"

if exist "%ROOT%\release\Axiom-Island-Rust-3.1.0-Portable.exe" (
    start "" "%ROOT%\release\Axiom-Island-Rust-3.1.0-Portable.exe"
    exit /b 0
)
if exist "%ROOT%\src-tauri\target\release\axiom-island-rust.exe" (
    start "" "%ROOT%\src-tauri\target\release\axiom-island-rust.exe"
    exit /b 0
)

cd /d "%ROOT%"
call pnpm tauri:dev
endlocal

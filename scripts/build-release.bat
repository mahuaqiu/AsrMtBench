@echo off
setlocal EnableExtensions

set "VERSION=0.1.0"
if not "%~1"=="" set "VERSION=%~1"
set "TARGET=x86_64-pc-windows-msvc"
set "ROOT=%~dp0.."
for %%I in ("%ROOT%") do set "ROOT=%%~fI"
set "DIST=%ROOT%\dist"
set "PACKAGE_NAME=AsrMtBench-%VERSION%-windows-x64"
set "PACKAGE=%DIST%\%PACKAGE_NAME%"
set "RELEASE_DIR=%ROOT%\target\%TARGET%\release"

echo [1/5] Building release binaries...
where cargo >nul 2>nul
if errorlevel 1 (
    echo ERROR: cargo was not found. Install Rust and ensure cargo is on PATH.
    goto :failed
)
cargo build --workspace --release --locked --target "%TARGET%"
if errorlevel 1 (
    echo ERROR: Cargo build failed.
    goto :failed
)

if not exist "%RELEASE_DIR%\asrmtbench.exe" (
    echo ERROR: Missing %RELEASE_DIR%\asrmtbench.exe
    goto :failed
)
if not exist "%RELEASE_DIR%\asrmtbench-gui.exe" (
    echo ERROR: Missing %RELEASE_DIR%\asrmtbench-gui.exe
    goto :failed
)

echo [2/5] Checking bundled Marian runtime...
if not exist "%ROOT%\marian.exe" (
    echo ERROR: Missing %ROOT%\marian.exe
    goto :failed
)
if not exist "%ROOT%\marian-scorer.exe" (
    echo ERROR: Missing %ROOT%\marian-scorer.exe
    goto :failed
)
if not exist "%ROOT%\libopenblas.dll" (
    echo ERROR: Missing %ROOT%\libopenblas.dll
    goto :failed
)

echo [3/5] Preparing package directory...
if exist "%PACKAGE%" rmdir /s /q "%PACKAGE%"
if exist "%PACKAGE%" (
    echo ERROR: Cannot remove old package directory: %PACKAGE%
    goto :failed
)
if not exist "%DIST%" mkdir "%DIST%"
mkdir "%PACKAGE%" >nul
mkdir "%PACKAGE%\licenses" >nul
mkdir "%PACKAGE%\samples" >nul

copy /y "%RELEASE_DIR%\asrmtbench.exe" "%PACKAGE%\" >nul
if errorlevel 1 goto :copy_failed
copy /y "%RELEASE_DIR%\asrmtbench-gui.exe" "%PACKAGE%\" >nul
if errorlevel 1 goto :copy_failed
copy /y "%ROOT%\marian.exe" "%PACKAGE%\" >nul
if errorlevel 1 goto :copy_failed
copy /y "%ROOT%\marian-scorer.exe" "%PACKAGE%\" >nul
if errorlevel 1 goto :copy_failed
copy /y "%ROOT%\libopenblas.dll" "%PACKAGE%\" >nul
if errorlevel 1 goto :copy_failed
copy /y "%ROOT%\docs\USER_GUIDE.md" "%PACKAGE%\" >nul
if errorlevel 1 goto :copy_failed
copy /y "%ROOT%\docs\COMETKIWI_VALIDATION.md" "%PACKAGE%\" >nul
if errorlevel 1 goto :copy_failed
copy /y "%ROOT%\licenses\THIRD_PARTY.md" "%PACKAGE%\licenses\" >nul
if errorlevel 1 goto :copy_failed
copy /y "%ROOT%\samples\asr-reference.txt" "%PACKAGE%\samples\" >nul
if errorlevel 1 goto :copy_failed
copy /y "%ROOT%\samples\asr-hypothesis.txt" "%PACKAGE%\samples\" >nul
if errorlevel 1 goto :copy_failed
copy /y "%ROOT%\samples\mt-source.txt" "%PACKAGE%\samples\" >nul
if errorlevel 1 goto :copy_failed
copy /y "%ROOT%\samples\mt-reference.txt" "%PACKAGE%\samples\" >nul
if errorlevel 1 goto :copy_failed
copy /y "%ROOT%\samples\mt-hypothesis.txt" "%PACKAGE%\samples\" >nul
if errorlevel 1 goto :copy_failed
copy /y "%ROOT%\config.example.toml" "%PACKAGE%\" >nul
if errorlevel 1 goto :copy_failed

(
    echo {
    echo   "package": "%PACKAGE_NAME%",
    echo   "target": "%TARGET%",
    echo   "version": "%VERSION%",
    echo   "includes_models": false,
    echo   "includes_marian_runtime": true,
    echo   "marian_runtime_files": ["marian.exe", "marian-scorer.exe", "libopenblas.dll"],
    echo   "cometkiwi_model_directory": "wmt22-cometkiwi-da-marian",
    echo   "binaries": ["asrmtbench.exe", "asrmtbench-gui.exe", "marian.exe", "marian-scorer.exe"]
    echo }
) > "%PACKAGE%\MANIFEST.json"

echo [4/5] Creating ZIP archive...
where tar >nul 2>nul
if errorlevel 1 (
    echo ERROR: tar was not found. Windows 10/11 includes tar by default.
    goto :failed
)
set "ZIP=%DIST%\%PACKAGE_NAME%.zip"
if exist "%ZIP%" del /q "%ZIP%"
tar -a -c -f "%ZIP%" -C "%DIST%" "%PACKAGE_NAME%"
if errorlevel 1 (
    echo ERROR: ZIP creation failed.
    goto :failed
)

echo [5/5] Done.
echo Package: %ZIP%
echo The model directory is not included. Place wmt22-cometkiwi-da-marian next to the EXE.
pause
exit /b 0

:copy_failed
echo ERROR: Failed to copy a release file.
goto :failed

:failed
echo.
echo Build failed. Review the error above.
pause
exit /b 1

@echo off
rem Optional, once: translates every shader of the game ahead of time and builds the
rem pipelines earlier runs wrote down, so playing does not stop to make them.
rem Takes a while (CPU-bound); what is done is kept if you close the window, and the
rem next run goes on from there. Run it from the game's folder, like victory-play.cmd.
rem (The same thing with the game starting afterwards: victory-play.cmd preload, or
rem F1 in the game, PRELOAD SHADERS.)
setlocal
if not exist "%~dp0victory.exe" (
    echo victory.exe is not in this folder.
    pause
    exit /b 1
)
if not defined VICTORY_HOME if exist "E:\victory" set "VICTORY_HOME=E:\victory"
if not defined VICTORY_HOST_WAVE set "VICTORY_HOST_WAVE=32"
pushd "%~dp0"
"%~dp0victory.exe" preload "%~dp0."
set "CODE=%ERRORLEVEL%"
popd
echo.
if "%CODE%"=="0" (echo Done. Now run victory-play.cmd.) else (echo Preload ended with code %CODE%; what it did is kept.)
pause
endlocal & exit /b %CODE%

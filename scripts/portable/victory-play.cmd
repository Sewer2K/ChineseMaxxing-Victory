@echo off
rem Starts the game through this fork's victory.exe, with the settings `victory play`
rem has built in (the same ones scripts\play-foxhound.ps1 sets).
rem
rem Put victory.exe and these victory-*.cmd files in the game's folder, next to
rem game_scarlett_master.exe, and run this. Nothing is written beside them or to C:
rem caches, saves, the F1 menu's victory-settings.txt, NVIDIA's files and the logs
rem live under E:\victory (VICTORY_HOME names another folder).
rem
rem Series S and DLSS Quality (1280x720 scene, 1920x1080 picture) are the default;
rem what the F1 menu saved in E:\victory\victory-settings.txt goes over the words below.
rem
rem   victory-play.cmd                 Series S, DLSS Quality, no frame generation
rem   victory-play.cmd framegen        DLSS Frame Generation, 2 frames shown per rendered one
rem   victory-play.cmd framegen4       ... 4 shown per rendered one (2 to 6; RTX 50 for more than 2)
rem   victory-play.cmd balanced        DLSS Balanced (626-line scene); also: dlaa, performance
rem   victory-play.cmd nodlss          the title's own upscaling, no DLSS (scene stays 720)
rem   victory-play.cmd series-x        the Series X profile instead of Series S
rem   victory-play.cmd fps30           at most 30 frames a second (fps60, fps120; default uncapped)
rem   victory-play.cmd raytracing      the title's ray-traced indirect light (slower)
rem   victory-play.cmd nohud           no F3 numbers at the start (F3 toggles them either way)
rem   victory-play.cmd preload         translate every shader first, then start (a while, once)
rem   victory-play.cmd pagefile        A/B: use the old pagefile-backed XMem sections instead of sparse files on E:
rem   victory-play.cmd mapruns         A/B: map runs of consecutive 64 KiB pages through one host view
rem   victory-play.cmd widemerge       A/B: merge shader writes into title memory on several threads
rem
rem Words go together in any order: victory-play.cmd balanced framegen fps60
rem F1 in the game: settings (saves, restarts). F3: the numbers overlay.
setlocal
if not exist "%~dp0victory.exe" (
    echo victory.exe is not in this folder.
    pause
    exit /b 1
)
if not exist "%~dp0game_scarlett_master.exe" (
    echo game_scarlett_master.exe is not in this folder: put these files in the game's folder.
    pause
    exit /b 1
)

rem Where our files are (E:, never C:); say otherwise before running this to change it.
if not defined VICTORY_HOME if exist "E:\victory" set "VICTORY_HOME=E:\victory"
rem This PC's card has 32-lane waves; naming it kept the first start from being killed.
if not defined VICTORY_HOST_WAVE set "VICTORY_HOST_WAVE=32"
rem What goes into the log (a start's switches are always its first line).
if not defined VICTORY_LOG set "VICTORY_LOG=warn,victory_gpu::host=info,victory_gpu::copystat=info,victory_hle::modules::xmem=info"

set "CONSOLE=--series-s"
set "DLSS=quality"
set "FRAMEGEN="
set "FGTYPE=auto"
set "FPS=1000"
set "MORE="
set "PRELOAD="
:words
if "%~1"=="" goto words_done
if /i "%~1"=="series-s" set "CONSOLE=--series-s"
if /i "%~1"=="series-x" set "CONSOLE="
if /i "%~1"=="dlaa" set "DLSS=dlaa"
if /i "%~1"=="quality" set "DLSS=quality"
if /i "%~1"=="balanced" set "DLSS=balanced"
if /i "%~1"=="performance" set "DLSS=performance"
if /i "%~1"=="nodlss" set "DLSS=off"
if /i "%~1"=="dlss" set "DLSS=quality"
if /i "%~1"=="framegen" set "FRAMEGEN=--framegen 2"
if /i "%~1"=="framegen2" set "FRAMEGEN=--framegen 2"
if /i "%~1"=="framegen3" set "FRAMEGEN=--framegen 3"
if /i "%~1"=="framegen4" set "FRAMEGEN=--framegen 4"
if /i "%~1"=="framegen5" set "FRAMEGEN=--framegen 5"
if /i "%~1"=="framegen6" set "FRAMEGEN=--framegen 6"
if /i "%~1"=="fgfsr" set "FGTYPE=fsr"
if /i "%~1"=="fps30" set "FPS=30"
if /i "%~1"=="fps60" set "FPS=60"
if /i "%~1"=="fps120" set "FPS=120"
if /i "%~1"=="uncapped" set "FPS=1000"
if /i "%~1"=="raytracing" set "MORE=%MORE% --set VICTORY_BVH_BUILDER=1"
if /i "%~1"=="hud" set "MORE=%MORE% --set VICTORY_PANEL=1"
if /i "%~1"=="nohud" set "MORE=%MORE% --set VICTORY_PANEL=0"
if /i "%~1"=="preload" set "PRELOAD=--preload"
if /i "%~1"=="pagefile" set "MORE=%MORE% --set VICTORY_XMEM_FILE=0"
if /i "%~1"=="mapruns" set "MORE=%MORE% --set VICTORY_MAP_RUNS=1"
if /i "%~1"=="widemerge" set "MORE=%MORE% --set VICTORY_WIDE_MERGE=1"
shift /1
goto words
:words_done

echo Starting: victory.exe play %CONSOLE% --dlss %DLSS% %FRAMEGEN% --fg-type %FGTYPE% --fps %FPS% %MORE% --set VICTORY_HOST_WAVE=32 --set VICTORY_DLSS_MODE=quality %PRELOAD%
echo Logs and settings: %VICTORY_HOME%\logs and %VICTORY_HOME%\victory-settings.txt
echo F1 settings, F3 numbers. Close the game's window to stop.
echo.
pushd "%~dp0"
"%~dp0victory.exe" play "%~dp0game_scarlett_master.exe" %CONSOLE% --dlss %DLSS% %FRAMEGEN% --fg-type %FGTYPE% --fps %FPS% %MORE% --set VICTORY_HOST_WAVE=32 --set VICTORY_DLSS_MODE=quality %PRELOAD%
set "CODE=%ERRORLEVEL%"
popd
echo.
echo victory.exe ended with code %CODE% (0 is normal).
pause
endlocal & exit /b %CODE%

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
rem The four CPU/copy switches below are ON by default (the best measured on this PC).
rem   victory-play.cmd nomapruns       A/B: turn off map-runs view mapping
rem   victory-play.cmd nowidemerge     A/B: turn off multi-thread shader-write merge
rem   victory-play.cmd nojoinparts     A/B: turn off 16-part submission joining (back to 8)
rem   victory-play.cmd nojoinlists     A/B: turn off 128-list submission joining (back to 48)
rem   victory-play.cmd join256         A/B: join up to 256 submission lists instead of 128
rem   victory-play.cmd landskip        A/B: skip fetches an earlier landing already holds
rem   victory-play.cmd copyskip        A/B: title memcpy/memset writes beside the guards (no protection change)
rem   victory-play.cmd storeskip       A/B: faulting stores done beside the guards
rem   victory-play.cmd constants       A/B: constants heap in place (renderer port 1)
rem   victory-play.cmd learnsites      run 1 of 2: learn write sites into E:\victory\write-sites.txt
rem   victory-play.cmd usesites        run 2 of 2: apply the learned write sites
rem   victory-play.cmd norefused       A/B: turn off kernel-refused write-watch caching (upstream #2834)
rem   victory-play.cmd keysfile        inject keys from E:\victory\keys.txt (append "Enter" at the prompt)
rem   victory-play.cmd nocardkb        A/B: back to comparing card copies from 64 KB
rem   victory-play.cmd nocopyskip      A/B: back to default guarded copies
rem   victory-play.cmd nostoreskip     A/B: turn off look-first stores
rem   victory-play.cmd cardstep1       A/B: GPU-side fills only (no card copies): fewer GPU commands
rem   victory-play.cmd rocheck         verify GPU read-only clipping (keeps old full ranges, warns on violations)
rem   victory-play.cmd noroskip        A/B: GPU read-only clipping OFF (old behaviour)
rem   victory-play.cmd roskip          A/B: GPU read-only clipping ON (default in the new build)
rem   victory-play.cmd texkeep0        A/B: older idle-texture eviction rule (free VRAM room sooner)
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
rem The four CPU/copy switches measured best on this PC; graphics are untouched.
rem Each is a separate piece so an A/B "no..." word can leave just that one out.
set "SW_MAPRUNS= --set VICTORY_MAP_RUNS=1"
set "SW_WIDEMERGE= --set VICTORY_WIDE_MERGE=1"
set "SW_JOINPARTS= --set VICTORY_JOIN_PARTS=16"
set "SW_JOINLISTS= --set VICTORY_JOIN_LISTS=128"
set "SW_REFUSED= --set VICTORY_REFUSED_KEEP=1"
set "SW_CARDKB= --set VICTORY_CARD_BUFFERS_MIN_KB=1024"
set "SW_COPYSKIP= --set VICTORY_COPY_BESIDE=1"
set "SW_STORESKIP= --set VICTORY_STORE_BESIDE=1"
set "SW_NARROW= --set VICTORY_NARROW_BARRIERS=groups"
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
if /i "%~1"=="nomapruns" set "SW_MAPRUNS="
if /i "%~1"=="nowidemerge" set "SW_WIDEMERGE="
if /i "%~1"=="nojoinparts" set "SW_JOINPARTS="
if /i "%~1"=="nojoinlists" set "SW_JOINLISTS="
if /i "%~1"=="join256" set "SW_JOINLISTS= --set VICTORY_JOIN_LISTS=256"
if /i "%~1"=="slot512" set "MORE=%MORE% --set VICTORY_SLOT_EVICT_MB=512"
if /i "%~1"=="landskip" set "MORE=%MORE% --set VICTORY_LAND_SKIP=1"
if /i "%~1"=="nocopyskip" set "SW_COPYSKIP="
if /i "%~1"=="nostoreskip" set "SW_STORESKIP="
if /i "%~1"=="constants" set "MORE=%MORE% --set VICTORY_PORT_CONSTANTS=1"
if /i "%~1"=="learnsites" set "MORE=%MORE% --set VICTORY_WRITE_SITES=E:\victory\write-sites.txt"
if /i "%~1"=="usesites" set "MORE=%MORE% --set VICTORY_WRITE_SITES=E:\victory\write-sites.txt"
if /i "%~1"=="norefused" set "SW_REFUSED="
if /i "%~1"=="keysfile" set "MORE=%MORE% --set VICTORY_KEYS_FILE=E:\victory\keys.txt"
if /i "%~1"=="nocardkb" set "SW_CARDKB="
if /i "%~1"=="nonarrow" set "SW_NARROW="
if /i "%~1"=="cardstep1" set "MORE=%MORE% --set VICTORY_CARD_STEPS=1"
if /i "%~1"=="rocheck" set "MORE=%MORE% --set VICTORY_GPU_RO_CHECK=1"
if /i "%~1"=="noroskip" set "MORE=%MORE% --set VICTORY_GPU_RO_SKIP=0"
if /i "%~1"=="roskip" set "MORE=%MORE% --set VICTORY_GPU_RO_SKIP=1"
if /i "%~1"=="texkeep0" set "MORE=%MORE% --set VICTORY_TEXTURE_KEEP=0"
if /i "%~1"=="narrow" set "MORE=%MORE% --set VICTORY_NARROW_BARRIERS=1"
if /i "%~1"=="narrowplace" set "MORE=%MORE% --set VICTORY_NARROW_BARRIERS=place"
if /i "%~1"=="narrowgroups" set "MORE=%MORE% --set VICTORY_NARROW_BARRIERS=groups"
if /i "%~1"=="narrowlegacy" set "MORE=%MORE% --set VICTORY_NARROW_BARRIERS=legacy"
if /i "%~1"=="narrowsync" set "MORE=%MORE% --set VICTORY_NARROW_BARRIERS=sync"
if /i "%~1"=="vkbackend" set "MORE=%MORE% --set VICTORY_BACKEND=vulkan"
shift /1
goto words
:words_done
set "MORE=%SW_MAPRUNS%%SW_WIDEMERGE%%SW_JOINPARTS%%SW_JOINLISTS%%SW_REFUSED%%SW_CARDKB%%SW_COPYSKIP%%SW_STORESKIP%%SW_NARROW%%MORE%"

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

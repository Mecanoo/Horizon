@echo off
title Activar tecla Win (fallback Scancode Map) para Harbor
echo ============================================================================
echo  AVISO - FALLBACK LEGACY (Scancode Map)
echo ============================================================================
echo  Harbor ya intercepta la tecla Win de forma nativa en modo usuario
echo  (WH_KEYBOARD_LL) conservando todos los atajos Win + tecla (Win+Shift+S,
echo  Win+D, Win+E, Win+L, etc.).
echo.
echo  Este script solo es necesario si un antivirus muy estricto bloquea los
echo  hooks de teclado. Al activarlo:
echo   - La tecla Win Izquierda se remapea a F23 en el kernel.
echo   - TODOS los atajos Win Izq + tecla dejaran de funcionar.
echo   - Si luego ejecutas install-horizon.ps1, usa -KeepScancodeMap para no
echo     borrar este mapeo automaticamente.
echo ============================================================================
echo.
choice /C SN /M "¿Seguro que deseas aplicar Scancode Map?"
if %errorlevel% neq 1 (
  echo Operacion cancelada.
  exit /b 0
)

net session >nul 2>&1
if %errorlevel% neq 0 (
  echo Solicitando permisos de Administrador...
  powershell -NoProfile -Command "Start-Process -FilePath '%~f0' -Verb RunAs"
  exit /b
)

echo Escribiendo Scancode Map (Win Izquierda -> F23)...
reg add "HKLM\SYSTEM\CurrentControlSet\Control\Keyboard Layout" /v "Scancode Map" /t REG_BINARY /d 0000000000000000020000006e005be000000000 /f

echo.
echo Verificando registro:
reg query "HKLM\SYSTEM\CurrentControlSet\Control\Keyboard Layout" /v "Scancode Map"
echo.
echo Listo. Reinicia el PC para que el driver de teclado aplique el cambio.
pause

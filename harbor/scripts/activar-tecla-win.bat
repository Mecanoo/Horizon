@echo off
title Activar tecla Win para Harbor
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

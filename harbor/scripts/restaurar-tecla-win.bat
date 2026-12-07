@echo off
title Restaurar tecla Win original de Windows
net session >nul 2>&1
if %errorlevel% neq 0 (
  echo Solicitando permisos de Administrador...
  powershell -NoProfile -Command "Start-Process -FilePath '%~f0' -Verb RunAs"
  exit /b
)

echo Eliminando Scancode Map...
reg delete "HKLM\SYSTEM\CurrentControlSet\Control\Keyboard Layout" /v "Scancode Map" /f
echo.
echo Listo. Reinicia el PC para restaurar la tecla Win original de Windows.
pause

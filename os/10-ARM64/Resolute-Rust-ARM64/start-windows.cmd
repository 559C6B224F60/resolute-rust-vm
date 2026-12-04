@echo off
setlocal
cd /d "%~dp0"
where py >nul 2>nul
if errorlevel 1 goto python
py -3 run.py %*
goto end
:python
python run.py %*
:end
if errorlevel 1 pause

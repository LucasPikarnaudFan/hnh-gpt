@echo off
setlocal
cd /d "%~dp0" || exit /b 1
title HNH Duo - Essais isoles
echo.
echo    HNH DUO     /     Series X     /     prototype C22
echo.
echo    1    Verifier l'installation sans ouvrir le jeu
echo    2    Diagnostic reseau - hote, sans jeu
echo    3    Diagnostic reseau - invite, sans jeu
echo.
echo    4    Essai B - partenaire simule en jeu
echo    5    Essai C - jouer en hote, experimental
echo    6    Essai C - rejoindre, experimental
echo    7    Fermer
echo.
echo    Ne lance les essais en jeu qu'apres fermeture du solo.
echo    Teste le 4 avant le 5 ou le 6. Profil neuf, uniquement a pied.
echo.
choice /C 1234567 /N /M "Choix [1-7] "
if errorlevel 7 exit /b 0
if errorlevel 6 goto invite
if errorlevel 5 goto hote
if errorlevel 4 goto local
if errorlevel 3 goto diagnostic2
if errorlevel 2 goto diagnostic1
if errorlevel 1 goto controle
exit /b 1
:controle
node.exe duo.cjs controle
goto fin
:diagnostic1
node.exe duo.cjs hote diagnostic
goto fin
:diagnostic2
node.exe duo.cjs invite diagnostic
goto fin
:local
node.exe duo.cjs hote temoin
goto fin
:hote
node.exe duo.cjs hote partie
goto fin
:invite
node.exe duo.cjs invite partie
:fin
set "res=%errorlevel%"
echo.
pause
exit /b %res%

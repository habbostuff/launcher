#!/bin/zsh
# Faz o arquivo de baixar do Mac. Uso: dmg.sh <HabboStuff.app> <saida.dmg>
set -e
app=${1:A}; saida=${2:A}; pasta=$(mktemp -d)
trap 'rm -rf "$pasta"' EXIT
codesign --verify --deep --strict "$app"
ditto "$app" "$pasta/HabboStuff.app"
ln -s /Applications "$pasta/Aplicativos"
hdiutil create -quiet -ov -volname HabboStuff -srcfolder "$pasta" -fs HFS+ -format ULFO "$saida"
hdiutil verify -quiet "$saida"
echo "pronto: $saida ($(du -h "$saida" | cut -f1 | xargs))"

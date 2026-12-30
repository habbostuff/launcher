#!/bin/zsh
# Monta o Tocador.app. Uso: montar.sh <pasta> [-DTESTE]
set -e
aqui=${0:A:h}; app="$1/Tocador.app"
mkdir -p "$app/Contents/MacOS" "$app/Contents/Resources"
cp "$aqui/Tocador.plist" "$app/Contents/Info.plist"
cp "$aqui/fontes/LICENCA.txt" "$app/Contents/Resources/LICENCA-fonte.txt"
node --no-warnings "$aqui/pagina.mjs" "$app/Contents/Resources/tocador.html"
# Sem o alvo, o programa só abriria na versão de macOS de quem montou.
swiftc -O -target "${CHIP:-$(uname -m)}-apple-macos13.0" $2 "$aqui/Tocador.swift" -o "$app/Contents/MacOS/habbostuff-tocador"
plutil -lint -s "$app/Contents/Info.plist"
codesign --force --sign - "$app" 2>/dev/null

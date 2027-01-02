#!/bin/zsh
# Compila e monta dist/HabboStuff.app. Assinatura local (ad hoc): serve neste Mac, não para distribuir.
set -e
cd "${0:A:h}"
FORK=../rustbbo-fork
# CHIP=arm64 monta para o chip da Apple também num Mac Intel, e vice-versa. Sem ele, vale o chip deste Mac.
export CHIP=${CHIP:-$(uname -m)}
ALVO=(); SAIDA=target/release
if [[ "$CHIP" != "$(uname -m)" ]]; then
  NOME="${CHIP/arm64/aarch64}-apple-darwin"; ALVO=(--target "$NOME"); SAIDA="target/$NOME/release"
fi
# O jogo compila junto: o app nunca sai com um programa velho dentro.
(cd "$FORK" && cargo build --release --locked $ALVO -p client --bin rustbbo)
cargo build --release --locked $ALVO
APP=dist/HabboStuff.app
NOVO=dist/.novo.app
rm -rf "$NOVO"
mkdir -p "$NOVO/Contents/MacOS" "$NOVO/Contents/Resources"
cp "$SAIDA/habbostuff-launcher" "$NOVO/Contents/MacOS/HabboStuff"
cp mac/Info.plist "$NOVO/Contents/Info.plist"
cp mac/HabboStuff.icns "$NOVO/Contents/Resources/HabboStuff.icns"
cp ui/ruido/LICENCA.txt "$NOVO/Contents/Resources/LICENCA-filtro-de-ruido.txt"
cp ui/livekit-client.LICENSE "$NOVO/Contents/Resources/LICENCA-livekit.txt"
# O nosso cliente em Rust vai junto, num app próprio, com a licença MIT do Rustbbo.
JOGO="$NOVO/Contents/Resources/Jogo.app"
mkdir -p "$JOGO/Contents/MacOS" "$JOGO/Contents/Resources"
cp "$FORK/$SAIDA/rustbbo" "$JOGO/Contents/MacOS/habbostuff-jogo"
cp "$FORK/LICENSE" "$JOGO/Contents/Resources/LICENSE-Rustbbo"
cp mac/HabboStuff.icns "$JOGO/Contents/Resources/HabboStuff.icns"
cp mac/Jogo.plist "$JOGO/Contents/Info.plist"
cp mac/jogo.sb "$NOVO/Contents/Resources/jogo.sb"
# O tocador do "Ouvir junto", que o rádio da barra do jogo abre e fecha.
tocador/montar.sh "$NOVO/Contents/Resources"
plutil -lint -s "$JOGO/Contents/Info.plist"
codesign --force --sign - "$JOGO"
plutil -lint -s "$NOVO/Contents/Info.plist"
codesign --force --sign - "$NOVO"
codesign --verify --strict "$NOVO"
for programa in "$NOVO/Contents/MacOS/HabboStuff" "$JOGO/Contents/MacOS/habbostuff-jogo" "$NOVO/Contents/Resources/Tocador.app/Contents/MacOS/habbostuff-tocador"; do
  [[ "$(lipo -archs "$programa")" == "$CHIP" ]] || { echo "$programa saiu para outro chip"; exit 1; }
done
rm -rf "$APP"
mv "$NOVO" "$APP"
# Dentro da caixa, o jogo tem de conseguir ler a própria pasta e a ficha. Sem isso o Mac o abre sem teclado e atrás das outras janelas.
FICHA="$PWD/$APP/Contents/Resources/Jogo.app"
for ver in "/bin/ls $FICHA" "/bin/cat $FICHA/Contents/Info.plist"; do
  sandbox-exec -D CASA="$HOME" -f mac/jogo.sb ${=ver} > /dev/null || { echo "a caixa não deixa o jogo ler a própria ficha"; exit 1; }
done
echo "pronto: $PWD/$APP ($(du -sh "$APP" | cut -f1))"

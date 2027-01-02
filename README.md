# HabboStuff Launcher

Launcher do [HabboStuff](https://github.com/habbostuff) para jogar Habbo com um cliente nativo em Rust, ouvir música junto e conversar por voz sem sair do jogo.

**Em teste fechado.** Qualquer um pode ver o código, mas o jogo pelo launcher, a música e a chamada só abrem para quem a equipe liberou.

| Pasta | O que é |
|---|---|
| `launcher/` | O app (Rust e Tauri 2) e o tocador do "Ouvir junto". Comece pelo [LEIAME](launcher/LEIAME.md) |
| `rustbbo-fork/` | O jogo: nosso fork do [Rustbbo](https://github.com/michyaraque/rustbbo), de michyaraque, sob a licença MIT dele |
| `src/juntos/` | As regras da sala de música, as mesmas que o site usa |

## Montar no Mac

Precisa de Rust, Node 22 e das ferramentas de linha de comando da Apple.

    ./launcher/empacotar.sh

## Windows

O instalador é montado e testado pelo GitHub a cada mudança, em [Actions](https://github.com/habbostuff/launcher/actions/workflows/windows.yml). Linux está a caminho.

## Licença

O código do launcher é aberto, sob a [licença MIT](LICENSE). O jogo, em `rustbbo-fork/`, segue a [licença MIT do Rustbbo](rustbbo-fork/LICENSE). As bibliotecas de terceiros mantêm as licenças delas.

## Aviso

Projeto de fãs, sem ligação com a Sulake. Habbo é marca da Sulake Oy.

# Launcher do HabboStuff

App de Mac e de Windows em Rust (Tauri 2). A tela é HTML em `ui/`; o que mexe no computador fica em `src/`.

    ./empacotar.sh        # compila o jogo (../rustbbo-fork) e o launcher, e monta dist/HabboStuff.app (assinatura local: serve só neste Mac)
    cargo test            # testes

## O que cada parte faz
- `rust.rs`: o único cliente que o launcher abre, o nosso fork do Rustbbo, que vai dentro do app. Quem quiser o Habbo oficial baixa no site do Habbo. Roda na caixa `mac/jogo.sb`: não lê os documentos da pessoa e só grava em `jogo/`. O código de login vai pela entrada padrão, nunca pela linha de comando nem pelo ambiente.
- `jogo.rs`: o botão Jogar. Espera o código copiado do site, apaga-o da área de transferência e abre o jogo. O código nunca é gravado nem mostrado. Anota memória e processador a cada minuto em `medicao-rust.csv`.
- `canal.rs`: por onde o cliente em Rust conta o quarto (`jogo/canal.sock`, só este usuário do computador abre). Uma linha JSON por aviso. O que as pessoas falam não passa por aqui. Com "Mostrar quem está no quarto" desligado, o launcher joga fora o quarto na hora, mas o canal continua, para o retrato e a rádio.
- `pedidos.rs`: o caminho de volta. O jogo pede o retrato de quem foi clicado, a página da pessoa ou o tocador, e o launcher responde pelo mesmo canal.
- `src/tocador/` e `tocador/`: o "Ouvir junto". O rádio da barra do jogo abre e fecha uma janela sem moldura presa ao canto de cima do jogo. No Mac ela é um programa à parte, o `Tocador.app`, que recebe a sessão da conta pela entrada padrão, nunca pela linha de comando. Só existe enquanto está aberto e termina se o launcher ou o jogo fecharem. A página vai inteira dentro do app; de fora vem só o player do YouTube, que as regras deles exigem à vista (200x200) enquanto toca. A busca por nome passa pelo site (`GET /api/musicas`), que guarda a chave do YouTube (`YOUTUBE_CHAVE`, posta por `scripts/guardar-chave-youtube.sh`): 100 buscas por dia, por isso só sai quando a pessoa pede. A fila e os votos ficam no site.
- `conta.rs`: a prova de que o habbo é da pessoa, com um código na missão, uma vez só. A sessão fica em `conta.json`, que só este usuário do computador lê. Uma conta do Habbo tem vários avatares: o jogo diz com qual a pessoa entrou, e é ele que aparece no neon, na chamada e na música, com o acesso do habbo confirmado. Avatar que outra conta confirmou não vale. Provar não basta: o dono do site libera cada habbo (`GET /api/launcher`), e até lá não há Jogar. Com o site fora do ar, a última liberação vale por 7 dias. A trava de verdade está no site.
- `moderacao.rs`: o que a equipe decidiu sobre esta pessoa. O site escreve os textos; o launcher os mostra e manda ao jogo. Num ban, o jogo conta 20 segundos e fecha; se travar, o launcher o fecha aos 25. Quem está com qualquer limite some da tela de quem usa o launcher: o site manda os nicks junto com a lista de presença, e o jogo os esconde.
- `presenca.rs`: o neon sobre a cabeça. Com o jogo ligado e o habbo provado, pergunta ao site (`/api/presenca`) quem usa o launcher, ouve música ou está em chamada, e entrega a lista ao jogo a cada mudança. Aparecer não é opção: com o jogo aberto e o habbo confirmado, todo mundo tem o neon. O site nunca sabe o quarto. Quem está falando vem direto da sala de voz.
- `rosto.rs`: o retrato da ficha do jogo. Baixa a figurinha, recorta o busto sobre o amarelo e deixa um PNG no tamanho exato da tela em `jogo/retratos/` (no máximo 200). O WebP é lido pelo `sips`, que já vem no Mac; no Windows, pela biblioteca `image-webp`.
- `sala.rs`: quem está no quarto, para a tela: só nicks e o nome do quarto.
- `ui/voz.js`: o som da chamada, sem nada na tela. Música e chamada só têm botões dentro do jogo. A biblioteca do LiveKit só é lida ao entrar, e o microfone só é pedido quando a pessoa o liga.
- `ui/voz-limpa.js`: limpa a voz antes de ela sair: filtro de ruído, equalização e nível. Entra no primeiro clique do microfone e para com ele desligado. Se o filtro falhar, volta o do sistema e a voz continua.
- `ui/ruido/`: o filtro de ruído, GTCRN, de código aberto (`LICENCA.txt`). Pesa 0,2 MB, roda no fio do som (`filtro.js`) e serve com qualquer servidor de voz. Não tira a voz de outra pessoa ao fundo. `voz/montar.mjs` só é usado para trocar a versão dele.
- `site.rs`: figurinhas e notícias do HabboStuff, com a última cópia guardada para quando o site estiver fora do ar.

## No Windows
O GitHub monta e testa: `.github/workflows/windows.yml` faz o instalador (`HabboStuff-Windows`, nos arquivos da montagem), instala num Windows de verdade e roda `ensaio-windows/ensaio.ps1`, com site e jogo de mentira e fotos da tela. O que muda em relação ao Mac:
- **Canal** (`porta.rs`): uma porta só deste computador, com senha nova a cada abertura. As duas ficam em `jogo/canal.sock`.
- **Tocador** (`src/tocador/janela.rs`): uma janela do próprio launcher, que segue a do jogo. Não é "filha" dela, para não amarrar o teclado dos dois. A página pede tudo ao launcher, que fala com o site (`rede.rs`).
- **Sem a caixa**: o jogo roda como um programa comum.
- `tauri.windows.conf.json` tem o instalador, em português e sem pedir administrador. O endereço do site vem da variável `HABBOSTUFF_SITE` do repositório.

## Onde guarda
`~/Library/Application Support/HabboStuff`, ou `%LOCALAPPDATA%\br.habbostuff.launcher` no Windows: `launcher.json` (nick, opção do quarto, volume da chamada e da música), `conta.json` (sessão do HabboStuff), `inicio.json`, `medicao-rust.csv` e `jogo/` (imagens, opções e registro do cliente em Rust).

## Endereço do site
`http://127.0.0.1:4310`, ou o que estiver em `HABBOSTUFF_SITE` ao compilar. `HABBOSTUFF_URL` vale mais que os dois, para testar. Fora deste computador, só https.

## A caixa do jogo
`mac/jogo.sb` precisa deixar o jogo ler a própria pasta (`Jogo.app`) e a ficha dela. Sem isso o Mac o registra como `BackgroundOnly`: a janela aparece, mas fica atrás das outras e sem teclado. O `empacotar.sh` confere. Para ver num jogo aberto: `lsappinfo info -app "$(lsappinfo find pid=N)"` tem de dizer `type="Foreground"`.

## Performance vem antes
- Nada novo segura o laço do jogo: o canal tem fila com teto e uma thread só dele. Se o launcher atrasar, perde-se um aviso, nunca um quadro.
- Não rodar `sample` no jogo com a pessoa jogando: ele para o programa por alguns segundos.

## Falta para distribuir
Site na internet, assinatura e notarização da Apple, assinatura do instalador do Windows (sem ela, o Windows avisa que não conhece o programa), Linux.

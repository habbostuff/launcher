import './voz.js';
import { acompanharAcesso, conferirAcesso, podeJogar } from './prova.js';

const { invoke } = window.__TAURI__.core;
const { listen } = window.__TAURI__.event;
const $ = (id) => document.getElementById(id);

/** Acima disto o jogo já passou do dobro do maior pico que medimos (679 MB). */
const PESADO_MB = 1536;
const SALA_VAZIA = { lendo: false, dentro: false, quarto: null, pessoas: [] };
const estado = { nick: null, eu: null, jogo: { fase: 'parado', aviso: null }, sala: SALA_VAZIA, noPalco: null };

const bonecoDe = (nick, size = 'l') => 'https://www.habbo.com.br/habbo-imaging/avatarimage?' + new URLSearchParams({ user: nick, direction: 2, head_direction: 2, size, gesture: 'sml' });

// O palco -----------------------------------------------------------------------------------------------------

function trocar(img, src, alt) {
  const quadro = img.parentElement;
  quadro.classList.add('sem-imagem');
  img.classList.remove('troca');
  img.onload = () => { quadro.classList.remove('sem-imagem'); img.classList.add('troca'); };
  img.onerror = () => quadro.classList.add('sem-imagem');
  img.alt = alt;
  if (src) img.src = src;
  else img.removeAttribute('src');
}

/** Põe alguém no palco: você, com o Jogar, ou a pessoa de uma figurinha. */
function subir(nick, figurinha) {
  const souEu = nick === estado.nick;
  estado.noPalco = nick;
  $('titulo').textContent = nick;
  $('frase').textContent = souEu || !figurinha ? '' : 'O mesmo habbo, no hotel e no álbum.';
  $('jogo').hidden = !souEu;
  $('voltar').hidden = souEu;
  $('pagina').hidden = souEu || !figurinha;
  $('trocar-nick').hidden = !souEu;
  $('form-nick').hidden = true;
  trocar($('pixel'), bonecoDe(nick), `${nick} no hotel`);
  if (figurinha) { $('anime').width = figurinha.largura; $('anime').height = figurinha.altura; }
  trocar($('anime'), figurinha?.endereco, `${nick} em anime`);
  $('legenda-anime').textContent = figurinha ? 'No HabboStuff' : 'Ainda sem figurinha';
  for (const b of document.querySelectorAll('.fig')) b.setAttribute('aria-pressed', String(b.dataset.nick === nick));
}

function perguntarNick() {
  estado.noPalco = null;
  for (const id of ['pixel', 'anime']) trocar($(id), null, '');
  $('legenda-anime').textContent = 'No HabboStuff';
  $('titulo').textContent = 'Qual é o seu habbo?';
  $('frase').textContent = 'Ele aparece aqui nos dois estilos: o do hotel e o do álbum.';
  $('form-nick').hidden = false;
  $('nick').value = estado.nick ?? '';
  for (const id of ['jogo', 'voltar', 'pagina', 'trocar-nick']) $(id).hidden = true;
  $('nick').focus();
}

// O site ------------------------------------------------------------------------------------------------------

/** Uma pessoa na faixa de baixo: em anime se tiver figurinha, senão em pixel, como no hotel. */
function cartao(nick, figurinha) {
  const li = document.createElement('li');
  const b = document.createElement('button');
  b.type = 'button'; b.className = 'fig'; b.dataset.nick = nick;
  b.setAttribute('aria-pressed', String(nick === estado.noPalco));
  const img = figurinha ? new Image(figurinha.largura, figurinha.altura) : new Image(64, 110);
  img.loading = 'lazy';
  img.alt = '';
  if (!figurinha) img.className = 'boneco';
  img.src = figurinha?.endereco ?? bonecoDe(nick, 'm');
  const nome = document.createElement('span');
  nome.textContent = nick;
  b.append(img, nome);
  b.addEventListener('click', () => subir(nick, figurinha));
  li.append(b);
  return li;
}

function montarFigurinhas(lista) {
  $('figurinhas').replaceChildren(...lista.map((f) => cartao(f.nick, f)));
  if (lista.length === 0) $('figurinhas').append(vazio('As figurinhas aparecem aqui quando o HabboStuff responder.'));
}

function montarNoticias(lista) {
  $('noticias').replaceChildren(...lista.map((n) => {
    const li = document.createElement('li');
    const b = document.createElement('button');
    b.type = 'button';
    b.textContent = n.titulo;
    b.addEventListener('click', () => invoke('abrir_link', { url: n.endereco }).catch(() => {}));
    li.append(b);
    return li;
  }));
}

function vazio(texto) {
  const li = document.createElement('li');
  li.className = 'vazio';
  li.textContent = texto;
  return li;
}

function haQuanto(segundos) {
  const quando = new Date(segundos * 1000);
  const hoje = quando.toDateString() === new Date().toDateString();
  return quando.toLocaleString('pt-BR', hoje ? { hour: '2-digit', minute: '2-digit' } : { day: '2-digit', month: '2-digit' });
}

const RELER_SITE_MS = 5 * 60_000;
async function lerSite() {
  const r = await invoke('inicio');
  $('recado').textContent = r.no_ar ? '' : r.lido_em ? `Sem o HabboStuff agora. Mostrando o de ${haQuanto(r.lido_em)}.` : podeJogar() ? 'O HabboStuff não respondeu. O Jogar funciona mesmo assim.' : '';
  montarNoticias(r.noticias);
  montarFigurinhas(r.figurinhas);
  const mudei = estado.eu?.endereco !== r.eu?.endereco;
  estado.eu = r.eu;
  if (estado.sala.dentro) mostrarSala(estado.sala);
  if (mudei && estado.nick && estado.noPalco === estado.nick) subir(estado.nick, r.eu);
}

// O jogo ------------------------------------------------------------------------------------------------------

const tamanho = (mb) => (mb < 1000 ? `${mb} MB` : `${(mb / 1024).toLocaleString('pt-BR', { maximumFractionDigits: 1 })} GB`);
function duracao(desde) {
  const min = Math.max(0, Math.floor((Date.now() / 1000 - desde) / 60));
  return min < 1 ? 'há menos de 1 min' : min < 60 ? `há ${min} min` : `há ${Math.floor(min / 60)} h ${String(min % 60).padStart(2, '0')}`;
}

function mostrarJogo(j) {
  const antes = estado.jogo.fase;
  estado.jogo = j;
  const { fase } = j;
  $('jogar').hidden = fase !== 'parado' || !podeJogar();
  $('opcao-quarto').hidden = !podeJogar();
  $('andamento').hidden = !['preparando', 'abrindo'].includes(fase);
  $('form-codigo').hidden = fase !== 'esperando';
  $('cancelar').hidden = !['preparando', 'esperando'].includes(fase);
  $('aberto').hidden = fase !== 'aberto';
  $('peso').hidden = !(fase === 'aberto' && j.mb >= PESADO_MB);
  $('erro-jogo').textContent = j.aviso ?? '';
  if (fase === 'preparando' || fase === 'abrindo') {
    $('andamento-texto').textContent = fase === 'abrindo' ? 'Abrindo o Habbo' : 'Preparando o Habbo';
  }
  if (fase === 'aberto') $('aberto').textContent = `Habbo aberto ${duracao(j.desde)}, usando ${tamanho(j.mb)}`;
  if (fase !== 'esperando') { $('codigo').value = ''; $('erro-codigo').textContent = ''; }
  // Quem estava jogando ou esperando volta a ter o botão sob o foco.
  if (fase === 'parado' && antes !== 'parado' && !$('jogo').hidden) $('jogar').focus({ focusVisible: false });
}

// O quarto ----------------------------------------------------------------------------------------------------

/** Quem já está na tela, para mexer só em quem entrou, saiu ou ganhou figurinha. */
const naTela = new Map();

function mostrarSala(s) {
  estado.sala = s;
  const { dentro } = s;
  $('tela').classList.toggle('no-quarto', dentro);
  $('figurinhas').hidden = dentro;
  $('pessoas').hidden = !dentro;
  const minha = (p) => (p.nick === estado.nick ? estado.eu : p.figurinha);
  const pessoas = s.pessoas.map((p) => ({ nick: p.nick, figurinha: minha(p) }));
  const comFigurinha = pessoas.filter((p) => p.figurinha).length;
  $('album-titulo').textContent = dentro ? s.quarto || 'No quarto' : 'Figurinhas novas';
  $('album-resumo').textContent = dentro ? `${pessoas.length} ${pessoas.length === 1 ? 'pessoa' : 'pessoas'}, ${comFigurinha} com figurinha` : '';

  const vistos = new Set(pessoas.map((p) => p.nick));
  for (const [nick, { li }] of naTela) if (!vistos.has(nick)) { li.remove(); naTela.delete(nick); }
  let lugar = $('pessoas').firstElementChild;
  for (const p of pessoas) {
    const endereco = p.figurinha?.endereco ?? null;
    let atual = naTela.get(p.nick);
    if (atual?.endereco !== endereco) {
      const li = cartao(p.nick, p.figurinha);
      if (atual?.li === lugar) lugar = lugar.nextElementSibling;
      atual?.li.remove();
      atual = { li, endereco };
      naTela.set(p.nick, atual);
    }
    if (atual.li === lugar) lugar = lugar.nextElementSibling;
    else $('pessoas').insertBefore(atual.li, lugar);
  }
  avisarSala();
}

function avisarSala() {
  const { lendo, dentro } = estado.sala;
  $('aviso-sala').textContent = lendo && !dentro ? 'Entre num quarto para ver quem está lá.' : '';
}

// Cliques -----------------------------------------------------------------------------------------------------

$('jogar').addEventListener('click', () => invoke('jogar'));
$('cancelar').addEventListener('click', () => invoke('cancelar'));
$('voltar').addEventListener('click', () => subir(estado.nick, estado.eu));
$('pagina').addEventListener('click', () => invoke('abrir_pessoa', { nick: estado.noPalco }).catch(() => {}));
$('ler-quarto').addEventListener('change', async () => {
  const ligado = $('ler-quarto').checked;
  try { await invoke('ler_quarto', { ligado }); } catch { $('ler-quarto').checked = !ligado; }
});
$('trocar-nick').addEventListener('click', perguntarNick);

$('codigo').addEventListener('input', async () => {
  const texto = $('codigo').value;
  if (!texto) { $('erro-codigo').textContent = ''; return; }
  if (await invoke('colar', { texto })) $('codigo').value = '';
  else $('erro-codigo').textContent = 'Isto não parece o código do Habbo. Copie de novo no site.';
});
$('form-codigo').addEventListener('submit', (e) => e.preventDefault());

$('form-nick').addEventListener('submit', async (e) => {
  e.preventDefault();
  $('erro-nick').textContent = '';
  try {
    estado.nick = await invoke('guardar_nick', { nick: $('nick').value });
  } catch (motivo) {
    $('erro-nick').textContent = String(motivo);
    return;
  }
  estado.eu = null;
  subir(estado.nick, null);
  await Promise.all([conferirAcesso('conferindo'), lerSite()]);
});

await listen('jogo', (e) => mostrarJogo(e.payload));
await listen('sala', (e) => mostrarSala(e.payload));
const agora = await invoke('agora');
estado.nick = agora.nick;
$('ler-quarto').checked = agora.ler_quarto;
acompanharAcesso(() => mostrarJogo(estado.jogo));
mostrarJogo(agora.jogo);
mostrarSala(agora.sala);
if (estado.nick) { subir(estado.nick, null); conferirAcesso(agora.liberado ? 'liberado' : 'conferindo'); }
else perguntarNick();
await lerSite();
setInterval(() => { lerSite(); if (estado.nick) conferirAcesso(); }, RELER_SITE_MS);

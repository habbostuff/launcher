// A lista (CASA) e as regras da sala (Sala) vêm de src/juntos, do site, e entram aqui na montagem: são as mesmas nos dois lugares.
const MUSICAS = CASA.map((m) => ({ ...m })), DEMORA_MS = 4000, EU = 'eu';

const $ = (q) => document.querySelector(q), corpo = document.body, dono = window.hospede ?? window.webkit?.messageHandlers;
const musica = (id) => MUSICAS.find((m) => m.id === id);
let vista = null, qual = '', comecou = 0;   // o que a sala disse por último, e quando a música dela começou
let naSala = false, sozinho = null;         // com o site fora do ar, uma sala de uma pessoa só
let player, criando = false, ligada = false, antes = 40, aviso = null;
let pronta = false, valeu = false, erros = 0, acertou = 0, ultima = { pos: 0, em: 0 };

/* ---------- a sala: o site diz o que toca e em que ponto; o som vem do YouTube ---------- */
const receber = (v) => {
  vista = v; comecou = performance.now() - (v.atual?.pos ?? 0) * 1000;
  const agora = `${v.vez} ${v.atual?.id}`;
  if (agora !== qual) {
    qual = agora; tocar();
    if (v.atual) $('.capinha').style.backgroundImage = `url(https://i.ytimg.com/vi/${v.atual.id}/mqdefault.jpg)`;   // até o player abrir por cima
  }
  desenhar();
};
// O app chama a cada mudança. Vazio: a ligação caiu, e ele tenta de novo sozinho.
const daSala = (v) => {
  if (!ligada) return;
  naSala = !!v;
  if (v) { sozinho = null; receber(v); }
  else if (!vista) ficarSozinho();
  else desenhar();   // a música que está tocando vai até o fim
};
const ficarSozinho = () => { sozinho = new Sala(CASA); sozinho.entrar(EU); receber(sozinho.vista(EU)); };
const agir = async (acao) => {
  if (!sozinho) return (await dono?.agir.postMessage(JSON.stringify(acao)).catch(() => null))?.vez > 0;
  const valeu = sozinho.agir(EU, acao);
  if (valeu) receber(sozinho.vista(EU));
  return valeu;
};

/* ---------- o que toca ---------- */
const tocar = () => {
  if (!ligada || !vista?.atual) return;
  if (!player) return abrir();
  if (!player.loadVideoById) return;   // ainda abrindo; quando abrir, toca
  const { id, dura } = vista.atual, agora = performance.now(), pos = (agora - comecou) / 1000;
  pronta = valeu = false; acertou = 0; ultima = { pos, em: agora };
  // Quem entra no meio pega a música no ponto de todos, contando o segundo que ela leva para abrir.
  player.loadVideoById({ videoId: id, startSeconds: dura && pos > 2 ? pos + 1 : 0 });
};

const conferir = () => {
  if (!ligada || !vista?.atual) return;
  if (sozinho?.passar()) return receber(sozinho.vista(EU));
  const agora = performance.now(), { dura } = vista.atual, certo = (agora - comecou) / 1000;
  if (!naSala && !sozinho && certo > (dura || SEM_DURACAO_MS / 1000)) return ficarSozinho();
  // Até a nova começar, o player ainda responde com a posição da anterior.
  const pos = pronta ? player.getCurrentTime() || 0 : ultima.pos;
  if (Math.abs(pos - ultima.pos) > 0.05) {
    valeu = true; erros = 0; ultima = { pos, em: agora };
    if (!dura) agir({ ouvi: { vez: vista.vez, dura: player.getDuration(), pos } });
    // Comercial ou internet lenta deixam a pessoa para trás: volta ao ponto de todos, sem insistir.
    else if (Math.abs(certo - pos) > 2 && certo < dura - 3 && agora - acertou > 15_000) { acertou = agora; player.seekTo(certo + 0.3, true); }
  } else if (agora - ultima.em > DEMORA_MS && !(dura && certo > dura - 5)) {
    // Parada no mesmo ponto: pode ser comercial, internet lenta ou a pessoa, que pausou na capa, e aí espera.
    if (!valeu && player.getPlayerState() === 5) parar();
  }
};

// O código do player vem junto com a etiqueta (é pequeno); o player, que pesa, só quando a pessoa manda tocar.
const baixar = () => {
  if (criando) return;
  criando = true;
  document.head.append(Object.assign(document.createElement('script'), {
    src: 'https://www.youtube.com/iframe_api', async: true, onerror: () => { criando = false; if (ligada) parar('Sem internet'); },
  }));
};
window.onYouTubeIframeAPIReady = () => { if (ligada) abrir(); };
// Só cobre o player enquanto ele abre: no máximo 1 s, para um comercial nunca ficar escondido.
const mostrarPlayer = () => $('.capinha').classList.add('aberta');
const abrir = () => {
  if (player || !window.YT?.Player || !vista?.atual) return;
  player = new YT.Player('player', {
    width: 200, height: 200, videoId: vista.atual.id,
    playerVars: { controls: 0, disablekb: 1, fs: 0, rel: 0, playsinline: 1, iv_load_policy: 3 },
    events: {
      onReady: () => { setTimeout(mostrarPlayer, 1000); player.setVolume(Number($('#volume').value)); tocar(); setInterval(conferir, 1000); },
      onStateChange: ({ data }) => {
        if (data === YT.PlayerState.PAUSED) acertou = 0;   // quando voltar, vai direto ao ponto de todos
        if (data !== YT.PlayerState.PLAYING) return;
        mostrarPlayer();
        if (ligada) pronta ||= player.getVideoUrl().includes(vista?.atual?.id); else player.pauseVideo();
      },
      onError: ({ data }) => {
        if (!ligada || !vista?.atual) return;
        const m = musica(vista.atual.id);
        if (m) m.bloqueada = [100, 101, 150].includes(data);
        if (++erros >= 3) parar('Sem sinal do YouTube'); else agir({ falhou: vista.vez });
      },
    },
  });
};
const ligar = () => {
  ligada = true; desenhar(); baixar();
  if (dono) dono.sala.postMessage(true); else daSala(null);
};
const parar = (texto) => {
  ligada = naSala = false; vista = sozinho = null; qual = ''; dono?.sala.postMessage(false);
  buscar(false); player?.pauseVideo?.(); aviso = texto; desenhar(); aviso = null;
};
const meuPedido = () => vista?.fila.some((m) => m.meu) ?? false;

/* ---------- movimento: só posição, altura e transparência, e só enquanto algo muda ---------- */
const calmo = matchMedia('(prefers-reduced-motion: reduce)'), JEITO = { duration: 180, easing: 'cubic-bezier(.2,0,0,1)' };
const bloco = $('#bloco');
let abrindo, solta, tamanho = '';
const mudar = (fazer) => {
  const [l, a] = [bloco.offsetWidth, bloco.offsetHeight];
  abrindo?.cancel(); fazer();
  const [nl, na] = [bloco.offsetWidth, bloco.offsetHeight];
  // A janela do jogo tem o tamanho do bloco mais o contorno (1 de cada lado e 2 embaixo).
  if (tamanho !== `${nl}x${na}`) { tamanho = `${nl}x${na}`; dono?.tamanho.postMessage([nl + 2, na + 3]); }
  if (l === nl && a === na) return;
  // O que aparece debaixo do mouse não recebe o fim do clique que o fez aparecer (nem um clique duplo).
  bloco.style.pointerEvents = 'none'; clearTimeout(solta); solta = setTimeout(() => { bloco.style.pointerEvents = ''; }, 250);
  if (calmo.matches) return;
  bloco.style.overflow = 'hidden';
  abrindo = bloco.animate([{ width: `${l}px`, height: `${a}px` }, { width: `${nl}px`, height: `${na}px` }], JEITO);
  abrindo.onfinish = () => { bloco.style.overflow = ''; };
};
// Nome que não cabe passa de um lado ao outro, com uma pausa em cada ponta. O que cabe fica parado.
const passar = (el) => {
  el.classList.remove('passa');   // mede sem o recuo de quando passa
  const dentro = el.firstElementChild, sobra = el.clientWidth && dentro.scrollWidth - el.clientWidth;
  if (sobra > 0) { dentro.style.setProperty('--ate', `${-sobra - 8}px`); dentro.style.setProperty('--tempo', `${Math.max(4, (sobra + 8) / 22 / 0.6)}s`); }
  el.classList.toggle('passa', sobra > 0);
};
const escrever = (el, texto) => {
  if (el.textContent !== texto || !el.firstElementChild) {
    const trocou = !!el.firstElementChild;
    el.replaceChildren(Object.assign(document.createElement('span'), { textContent: texto })); el.classList.add('anda');
    if (trocou && !calmo.matches) el.animate([{ opacity: 0, transform: 'translateX(6px)' }, { opacity: 1, transform: 'none' }], { ...JEITO, duration: 240 });
  }
  if (el.id !== 'artista' && !el.closest('#lista')) passar(el);
};
const buscar = (sim) => {
  mudar(() => { $('#vista-pedir').hidden = !sim; $('#mesa').classList.toggle('pedindo', sim); });
  if (!sim) { $('#busca').blur(); nomes(); }
  escreve();   // sem o teclado, a página não recebe os avisos de foco
};
const nomes = () => ['#titulo', '#vem'].forEach((q) => $(q).firstElementChild && passar($(q)));
const semAcento = (t) => t.normalize('NFD').replace(/[\u0300-\u036f]/g, '').toLowerCase();
// Colou um link do YouTube: pergunta o nome da música e deixa pedir, sem gastar busca.
const idDo = (texto) => texto.match(/(?:youtu\.be\/|[?&]v=|shorts\/|embed\/)([\w-]{11})/)?.[1];
const doLink = async (texto) => {
  const id = idDo(texto);
  if (!id) return false;
  let m = musica(id);
  if (!m) {
    dizer('Procurando...');
    const r = await dono?.musica.postMessage(id).catch(() => null);
    if (texto !== $('#busca').value) return true;   // a pessoa já escreveu outra coisa
    if (!r) return dizer('Não consegui procurar. Tente de novo.'), true;
    if (!r.title) return dizer('Essa música não pode tocar aqui.'), true;
    m = { id, ...nomeLimpo(r.title, r.author_name) };
  }
  return listar([m]), true;
};
// O resto do YouTube, só quando a pessoa pede (Enter ou a primeira linha): são 100 buscas por dia, somando todo mundo.
const SEM_BUSCA = {
  acabou: 'As buscas de hoje acabaram. Cole o link da música.', chave: 'O YouTube recusou a nossa chave. Cole o link da música.',
  sem_chave: 'A busca ainda não está ligada. Cole o link da música.',
};
const procurar = async () => {
  const texto = $('#busca').value.trim();
  if (!texto || idDo(texto)) return;
  dizer('Procurando...');
  const r = await dono?.buscar.postMessage(texto).catch(() => null);
  if (texto !== $('#busca').value.trim()) return;   // a pessoa já escreveu outra coisa
  if (!r?.musicas) return dizer(SEM_BUSCA[r?.erro] ?? 'Não consegui procurar. Tente de novo.');
  if (!r.musicas.length) return dizer('Não achei. Tente com o nome do artista.');
  listar(r.musicas.map(({ id, titulo, canal }) => musica(id) ?? { id, ...nomeLimpo(titulo, canal) }));
};
// O YouTube junta tudo no título: "Artista - Música (Official Video)". Os canais "Topic" já separam.
const nomeLimpo = (titulo, canal) => {
  const limpo = titulo.replace(/\s*[([][^)\]]*(official|oficial|audio|áudio|video|vídeo|clipe|lyric|remaster|hd|4k)[^)\]]*[)\]]/gi, '').trim(), partes = limpo.split(/\s+[-–]\s+/);
  return canal.endsWith(' - Topic') || partes.length < 2 ? { titulo: limpo, artista: canal.replace(/ - Topic$|VEVO$/, '') } : { titulo: partes.slice(1).join(' - '), artista: partes[0] };
};
const dizer = (texto) => $('#lista').replaceChildren(Object.assign(document.createElement('p'), { textContent: texto }));
const pedir = async (m) => {
  const pedido = { id: m.id, titulo: m.titulo.slice(0, 200) || 'Sem nome', artista: m.artista.slice(0, 200) };
  if (!(await agir({ pedir: pedido }))) return dizer(naSala || sozinho ? 'Essa não dá para pedir agora.' : 'A sala caiu. Tente daqui a pouco.');
  if (!musica(m.id)) MUSICAS.push(m);   // a de fora entra na nossa lista só quando a pessoa a pede
  buscar(false);
};
const linha = (nome, quem) => {
  const li = document.createElement('li'), b = document.createElement('button'), n = document.createElement('span'), q = document.createElement('small');
  escrever(n, nome); escrever(q, quem); b.append(n, q); li.append(b);
  b.onpointerenter = () => { passar(n); passar(q); }; b.onpointerleave = () => [n, q].forEach((e) => e.classList.remove('passa'));
  return { li, b };
};
const listar = (quais) => {
  const texto = $('#busca').value.trim(), busca = semAcento(texto);
  const achadas = (quais ?? MUSICAS.filter((m) => semAcento(`${m.titulo} ${m.artista}`).includes(busca))).filter((m) => !m.bloqueada);
  const naFila = (m) => vista?.fila.some((f) => f.id === m.id), tocou = (m) => vista?.tocadas.includes(m.id), travada = (m) => !!(naFila(m) || tocou(m));
  achadas.sort((a, b) => travada(a) - travada(b));   // o que não dá para pedir agora vai para o fim
  $('#lista').replaceChildren(...achadas.map((m) => {
    const { li, b } = linha(m.titulo, naFila(m) ? 'Já está na fila' : tocou(m) ? 'Tocou há pouco' : m.artista);
    b.disabled = travada(m);
    b.onclick = () => { b.disabled = true; pedir(m); };
    return li;
  }));
  if (quais || !texto) return;
  const { li, b } = linha('Procurar no YouTube', 'ou aperte Enter');
  b.onclick = procurar; $('#lista').prepend(li);
};

/* ---------- tela ---------- */
const nomear = (qual, texto) => { $(qual).title = texto; $(qual).setAttribute('aria-label', texto); };
const volume = (v = Number($('#volume').value)) => {
  $('#volume').value = v; $('#volume').style.setProperty('--v', `${v}%`); player?.setVolume?.(v); if (v) antes = v;
  $('#mudo').classList.toggle('sem-som', !v); nomear('#mudo', v ? 'Tirar o som' : 'Voltar o som');
};
const desenhar = () => {
  const item = vista?.atual, votos = vista?.votos ?? 0, pediu = meuPedido();
  nomear('#tocar', ligada ? 'Parar' : 'Tocar');
  mudar(() => {
    corpo.classList.toggle('ligada', ligada);
    escrever($('#titulo'), item?.titulo ?? aviso ?? (ligada ? 'Entrando...' : 'Ouvir junto')); escrever($('#artista'), item?.artista ?? '');
  });
  const [vem, ...resto] = vista?.fila ?? [], gente = !naSala ? 'sem a sala' : vista.ouvindo > 1 ? `${vista.ouvindo} ouvindo` : 'só você';
  escrever($('#vem'), vem ? `A seguir: ${vem.titulo}${resto.length ? ` +${resto.length}` : ''}` : `Fila vazia · ${gente}`);
  // Um voto em aberto aparece no botão de todos; quem já votou espera.
  $('#pular').disabled = !item || vista.votei;
  $('#pular').classList.toggle('votando', votos > 0); $('#pular b').textContent = votos ? `${votos}/${vista.precisa}` : '';
  $('#pedir').classList.toggle('pediu', pediu);
  nomear('#pular', votos ? `${votos} de ${vista.precisa} votos para pular` : 'Pular esta música'); nomear('#pedir', pediu ? 'Tirar o meu pedido' : 'Pedir música');
  volume();
};

$('#tocar').onclick = () => (ligada ? parar() : ligar());
$('.faixa').onclick = () => { if (!ligada) ligar(); };   // parada, a faixa inteira toca
const lembrar = () => dono?.volume.postMessage(Number($('#volume').value));
$('#volume').oninput = () => volume(); $('#volume').onchange = lembrar;
$('#mudo').onclick = () => { volume(Number($('#volume').value) ? 0 : antes); lembrar(); };
$('#pular').onclick = () => (naSala || sozinho ? agir({ pular: vista.vez }) : ficarSozinho());
$('#pedir').onclick = () => {
  if (meuPedido()) return agir({ tirar: true });
  $('#busca').value = ''; listar(); buscar(true); $('#busca').focus(); escreve();
};
$('#busca').onkeydown = (e) => { if (e.key === 'Escape') buscar(false); else if (e.key === 'Enter' && !e.isComposing) procurar(); };
$('#busca').oninput = async () => { if (!(await doLink($('#busca').value))) listar(); };
$('#voltar').onclick = () => buscar(false);
// O jogo foi minimizado ou escondido: a música para, e volta com ele. Só coberto por outra janela, ela continua.
let voltar = false;
const esconder = (sim) => {
  if (sim && ligada) { voltar = true; parar(); } else if (!sim && voltar) { voltar = false; if (!ligada) ligar(); }
};
// O teclado é do jogo: a janela só o pega enquanto a pessoa escreve na busca.
const escreve = () => dono?.escreve.postMessage(document.activeElement === $('#busca'));
addEventListener('focusin', escreve); addEventListener('focusout', () => setTimeout(escreve, 50));
$('#volume').value = window.volumeGuardado ?? 40;
document.fonts.ready.then(() => { nomes(); desenhar(); dono?.pronto.postMessage(true); baixar(); });
desenhar();

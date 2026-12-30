/**
 * O som da chamada. Não mostra nada: os botões ficam dentro do jogo, e o programa conta aqui o que a pessoa quer.
 * A biblioteca (655 KB) só é lida quando ela entra, e o microfone e a limpeza da voz, só quando ela o liga.
 */
import { VozLimpa } from './voz-limpa.js';

const { invoke } = window.__TAURI__.core;
const { listen } = window.__TAURI__.event;

let quer = { dentro: false, mudo: true, som: true, volume: 80, calados: [] };
let sala = null;

let biblioteca;
function carregar() {
  biblioteca ??= new Promise((certo, errado) => {
    const s = document.createElement('script');
    s.src = 'livekit-client.js';
    s.onload = () => certo(window.LivekitClient);
    s.onerror = () => { biblioteca = undefined; errado(new Error('biblioteca')); };
    document.head.append(s);
  });
  return biblioteca;
}

const ajustar = (p) => p.setVolume(quer.som && !quer.calados.includes(p.identity) ? (quer.volume / 100) ** 2 : 0);

/** Os avisos ao programa vão em fila: o último a chegar é sempre o mais novo. */
let contado = '', fila = Promise.resolve();
const avisar = (comando, dados) => { fila = fila.then(() => invoke(comando, dados)).catch(() => {}); };
function contar(problema = null) {
  if (!sala) return;
  const pessoas = [sala.localParticipant, ...sala.remoteParticipants.values()];
  const falando = new Set(sala.activeSpeakers.map((p) => p.identity));
  const voz = {
    mudo: !sala.localParticipant.isMicrophoneEnabled,
    falando: pessoas.filter((p) => falando.has(p.identity) && p.isMicrophoneEnabled).map((p) => p.identity),
    pessoas: pessoas.map((p) => ({ nick: p.identity, mudo: !p.isMicrophoneEnabled })),
  };
  const agora = JSON.stringify(voz);
  if (agora === contado && !problema) return;
  contado = agora;
  avisar('na_voz', { voz, problema });
}

/** Saiu sem querer: o programa fica sabendo e o jogo volta a oferecer a entrada. */
function cair(porque) {
  sala = null; contado = '';
  quer = { ...quer, dentro: false, mudo: true };
  avisar('voz_caiu', { porque });
}

function largar() {
  const r = sala;
  sala = null; contado = '';
  return r?.disconnect();
}

async function entrar() {
  let r;
  try {
    const [{ Room, RoomEvent, DisconnectReason }, entrada] = await Promise.all([carregar(), invoke('entrada_da_voz')]);
    r = new Room({ publishDefaults: { stopMicTrackOnMute: true }, audioCaptureDefaults: { echoCancellation: true, noiseSuppression: true, autoGainControl: true } });
    const mudou = () => { if (sala === r) contar(); };
    r.on(RoomEvent.TrackSubscribed, (faixa, _, p) => { if (faixa.kind === 'audio') { faixa.attach(); ajustar(p); } })
      .on(RoomEvent.TrackUnsubscribed, (faixa) => { for (const som of faixa.detach()) som.remove(); })
      .on(RoomEvent.SignalReconnecting, () => { if (sala === r) contar('Reconectando'); })
      .on(RoomEvent.Disconnected, (motivo) => { if (sala === r) cair(motivo === DisconnectReason.DUPLICATE_IDENTITY ? 'Entrou por outro lugar' : 'A chamada caiu'); });
    for (const e of ['ParticipantConnected', 'ParticipantDisconnected', 'ActiveSpeakersChanged', 'TrackMuted', 'TrackUnmuted', 'TrackPublished', 'TrackUnpublished', 'LocalTrackPublished', 'LocalTrackUnpublished', 'Reconnected']) r.on(RoomEvent[e], mudou);
    await r.connect(entrada.endereco, entrada.passe);
    sala = r;
    await r.startAudio().catch(() => {});
    contar();
  } catch {
    r?.disconnect();
    cair('A chamada não abriu');
  }
}

/** No Mac, uma janela guardada no Dock não consegue abrir o microfone: o pedido ficaria parado e o prenderia para sempre. */
const guardada = () => document.hidden && navigator.platform.startsWith('Mac');

/** O microfone já está aberto: a limpeza entra logo depois, e se ela falhar a voz continua. */
function limpar(r) {
  const faixa = r.localParticipant.getTrackPublication('microphone')?.audioTrack;
  if (faixa && !faixa.getProcessor()) faixa.setProcessor(new VozLimpa()).catch((e) => console.info('voz sem a limpeza:', e?.message));
}

async function microfone() {
  const r = sala, ligar = !quer.mudo;
  if (ligar && guardada()) {
    quer = { ...quer, mudo: true };
    return contar('Mostre o launcher');
  }
  try {
    await r.localParticipant.setMicrophoneEnabled(ligar);
    contar();
    if (ligar) limpar(r);
  } catch (e) {
    if (sala !== r) return;
    quer = { ...quer, mudo: true };
    contar(e?.name === 'NotAllowedError' ? 'Libere o microfone no sistema' : e?.name === 'NotFoundError' ? 'Nenhum microfone' : 'O microfone não ligou');
  }
}

/** Uma coisa por vez, sempre pelo último pedido: clicar depressa não deixa a sala no meio do caminho. */
let ocupado = false;
async function cumprir() {
  if (ocupado) return;
  ocupado = true;
  for (;;) {
    if (quer.dentro && !sala) await entrar();
    else if (!quer.dentro && sala) await largar();
    else if (sala && sala.localParticipant.isMicrophoneEnabled === quer.mudo) await microfone();
    else break;
  }
  ocupado = false;
}

listen('chamada', ({ payload }) => {
  quer = payload;
  // Sair não espera nem a pergunta do sistema sobre o microfone.
  if (!quer.dentro) largar();
  sala?.remoteParticipants.forEach(ajustar);
  cumprir();
});
// A página recomeçou: a chamada que ela segurava acabou junto.
avisar('voz_caiu', { porque: null });

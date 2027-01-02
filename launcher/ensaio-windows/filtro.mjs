// Dentro do launcher aberto: o filtro de ruído da voz abre, com as travas da página, e tira um chiado? Depois põe uma fala gravada no lugar do
// microfone, porque o bipe do microfone simulado é ruído e o filtro o apaga. Uso: filtro.mjs <porta de depuração> <fala.wav>
import { readFileSync } from 'node:fs';

const paginas = await (await fetch(`http://127.0.0.1:${process.argv[2]}/json`)).json(), pagina = paginas.find((p) => p.type === 'page' && !p.url.startsWith('devtools') && /tauri|index|localhost/.test(p.url));
const ws = new WebSocket(pagina.webSocketDebuggerUrl); await new Promise((r) => { ws.onopen = r; });
async function conferir() {
  const barrado = []; document.addEventListener('securitypolicyviolation', (e) => barrado.push(`${e.violatedDirective} ${e.blockedURI}`));
  const { VozLimpa } = await import(new URL('voz-limpa.js', location.href).href), c = new AudioContext({ sampleRate: 48_000 }); await c.resume();
  const chiado = new AudioBuffer({ length: 96_000, sampleRate: 48_000 }); chiado.getChannelData(0).forEach((_, i, x) => { x[i] = (Math.random() - 0.5) * 0.06; });
  const d = new MediaStreamAudioDestinationNode(c, { channelCount: 1 }), s = new AudioBufferSourceNode(c, { buffer: chiado, loop: true }), [faixa] = d.stream.getAudioTracks(); s.connect(d); s.start();
  faixa.applyConstraints = async () => {};
  const limpa = new VozLimpa(); await limpa.init({ track: faixa }); await new Promise((r) => setTimeout(r, 1_500));
  const nivel = async (f) => { const a = new AnalyserNode(c, { fftSize: 8192 }), b = new Float32Array(8192); new MediaStreamAudioSourceNode(c, { mediaStream: new MediaStream([f]) }).connect(a); await new Promise((r) => setTimeout(r, 500)); a.getFloatTimeDomainData(b); return Math.round(10 * Math.log10(b.reduce((x, y) => x + y * y, 0) / b.length + 1e-12)); };
  const r = { filtrando: limpa.filtrando, antes: await nivel(faixa), depois: await nivel(limpa.processedTrack), barrado }; await limpa.destroy(); await c.close(); return JSON.stringify(r);
}
async function falar(fala) {
  const c = new AudioContext({ sampleRate: 48_000 }); await c.resume();
  const som = await c.decodeAudioData(Uint8Array.from(atob(fala), (x) => x.charCodeAt(0)).buffer);
  navigator.mediaDevices.getUserMedia = async () => {
    const d = new MediaStreamAudioDestinationNode(c, { channelCount: 1 }), s = new AudioBufferSourceNode(c, { buffer: som, loop: true }); s.connect(d); s.start();
    d.stream.getAudioTracks()[0].applyConstraints = async () => {}; return d.stream;
  };
  return `${som.duration.toFixed(1)} s de fala`;
}
let vez = 0;
const naPagina = (f, ...com) => new Promise((r) => {
  const id = ++vez; ws.addEventListener('message', function ouvir({ data }) { const m = JSON.parse(data); if (m.id === id) { ws.removeEventListener('message', ouvir); r(m.result); } });
  ws.send(JSON.stringify({ id, method: 'Runtime.evaluate', params: { expression: `(${f})(${com.map((x) => JSON.stringify(x)).join()})`, awaitPromise: true, userGesture: true, returnByValue: true } }));
});
const resposta = await naPagina(conferir), fala = await naPagina(falar, readFileSync(process.argv[3]).toString('base64'));
const r = JSON.parse(resposta?.result?.value ?? 'null'), certo = Boolean(r?.filtrando && r.antes > -60 && r.depois < r.antes - 15 && !r.barrado.length && fala?.result?.value);
console.log(certo ? 'limpo' : 'FALHOU', JSON.stringify(r ?? resposta).slice(0, 400), JSON.stringify(fala?.result?.value ?? fala).slice(0, 300)); process.exit(certo ? 0 : 1);

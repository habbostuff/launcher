/**
 * Limpa a voz antes de ela sair daqui: tira o ruído (filtro da Krisp, que vem com a LiveKit), corta o grave abafado, clareia e
 * nivela o volume. Se o filtro não servir neste computador ou neste servidor, volta o do próprio sistema e o resto continua.
 * Pesa uns 160 MB e um sexto de um núcleo: só abre no primeiro clique do microfone, para com ele desligado e some ao sair da chamada.
 */
const ESPERA_DO_FILTRO_MS = 8_000;

const comPrazo = (promessa, ms) => Promise.race([promessa, new Promise((_, errado) => setTimeout(() => errado(new Error('demorou')), ms))]);

/**
 * O filtro só abre se o navegador disser que é um dos que ele conhece. A janela do launcher no Mac usa o motor do Safari, mas não diz:
 * enquanto ele abre, ela diz. Ele pede o motor do Safari 17.4, que trouxe esta função; num mais antigo, fica sem o filtro.
 */
async function comoSafari(fazer) {
  const nome = navigator.userAgent;
  if (/Chrome|Safari/.test(nome) || !('setHTMLUnsafe' in Element.prototype)) return fazer();
  Object.defineProperty(navigator, 'userAgent', { value: `${nome} Version/17.4 Safari/605.1.15`, configurable: true });
  try { return await fazer(); } finally { delete navigator.userAgent; }
}

/** O caminho da voz: microfone → porta → filtro → ajustes → chamada. O microfone troca a cada clique; da porta em diante nada recomeça. */
export class VozLimpa {
  name = 'habbostuff-voz-limpa';
  processedTrack;
  #contexto; #crua; #microfone; #porta; #filtro; #saida; #nivel; #nos = []; #faixa;
  #parar = () => this.#contexto?.suspend().catch(() => {});

  async init({ track, localTrack }) {
    const c = this.#contexto = new AudioContext({ sampleRate: 48_000 });
    await this.#acordar();
    // Parado, o som não passaria pelos nossos ajustes: melhor a voz como ela é do que nenhuma.
    if (c.state !== 'running') return this.destroy();
    this.#faixa = localTrack;
    localTrack?.on('muted', this.#parar);
    this.#porta = new MediaStreamAudioDestinationNode(c, { channelCount: 1 });
    const [daPorta] = this.#porta.stream.getAudioTracks();
    daPorta.applyConstraints = async () => {}; // o filtro ajustaria o microfone por aqui; quem ajusta é #ajustar
    this.#abrir(track);
    try {
      const { KrispNoiseFilter, isKrispNoiseFilterSupported } = await import('./krisp.js');
      await comoSafari(() => {
        if (!isKrispNoiseFilterSupported()) throw new Error('sem suporte');
        this.#filtro = KrispNoiseFilter({ quality: 'low' });
        return comPrazo(this.#filtro.init({ kind: 'audio', track: daPorta, audioContext: c, localTrack }), ESPERA_DO_FILTRO_MS);
      });
    } catch (e) {
      this.#semFiltro(e);
    }
    this.#montar();
    this.#ligar();
  }

  async restart({ track }) {
    this.#abrir(track);
    await this.#acordar();
  }

  /** Só aqui o filtro pergunta à LiveKit se pode funcionar. */
  async onPublish(sala) {
    if (!this.#filtro) return;
    try {
      await this.#filtro.onPublish(sala);
      await comPrazo((async () => { while (this.#filtro && !this.filtrando) await new Promise((r) => setTimeout(r, 100)); })(), ESPERA_DO_FILTRO_MS);
      this.#ajustar();
    } catch (e) {
      if (!this.#filtro) return; // já saiu da chamada
      this.#semFiltro(e);
      this.#ligar();
    }
  }

  get filtrando() { return Boolean(this.#filtro?.isEnabled()); }

  async destroy() {
    const filtro = this.#filtro, contexto = this.#contexto;
    this.#filtro = this.#contexto = undefined;
    this.#faixa?.off('muted', this.#parar);
    this.processedTrack?.stop();
    this.processedTrack = undefined;
    await filtro?.destroy().catch(() => {});
    await contexto?.close().catch(() => {});
  }

  async #acordar() {
    if (this.#contexto.state !== 'running') await comPrazo(this.#contexto.resume(), 1_000).catch(() => {});
  }

  #abrir(track) {
    this.#crua = track;
    this.#microfone?.disconnect();
    this.#microfone = new MediaStreamAudioSourceNode(this.#contexto, { mediaStream: new MediaStream([track]) });
    this.#microfone.connect(this.#porta);
    this.#ajustar();
  }

  /** Com o filtro ligado, o do sistema sai, porque um estragaria o som do outro. Nivelar também levanta o que é baixo: sem o filtro, levantaria o ruído. */
  #ajustar() {
    if (this.#nivel) this.#nivel.ratio.value = this.filtrando ? 2.5 : 1;
    this.#crua.applyConstraints({ echoCancellation: true, noiseSuppression: !this.filtrando, autoGainControl: true }).catch(() => {});
  }

  #semFiltro(porque) {
    console.info('voz sem o filtro de ruído:', porque?.message);
    this.#filtro?.destroy().catch(() => {});
    this.#filtro = undefined;
    this.#ajustar();
  }

  #montar() {
    const c = this.#contexto, faixa = (type, frequency, gain, Q) => new BiquadFilterNode(c, { type, frequency, gain, Q });
    this.#nivel = new DynamicsCompressorNode(c, { threshold: -24, knee: 12, ratio: 1, attack: 0.005, release: 0.18 });
    this.#nos = [
      faixa('highpass', 90, 0, 0.7), // ronco da mesa, do ventilador e do vento
      faixa('peaking', 280, -2.5, 0.9), // voz de dentro da caixa
      faixa('peaking', 3_200, 3, 0.8), // consoantes mais claras
      this.#nivel,
      new DynamicsCompressorNode(c, { threshold: -4, knee: 0, ratio: 20, attack: 0.001, release: 0.08 }), // grito não estoura
      new MediaStreamAudioDestinationNode(c, { channelCount: 1 }),
    ];
    this.#nos.reduce((antes, no) => antes.connect(no));
    [this.processedTrack] = this.#nos.at(-1).stream.getAudioTracks();
  }

  #ligar() {
    this.#saida?.disconnect();
    this.#saida = new MediaStreamAudioSourceNode(this.#contexto, { mediaStream: this.#filtro ? new MediaStream([this.#filtro.processedTrack]) : this.#porta.stream });
    this.#saida.connect(this.#nos[0]);
  }
}

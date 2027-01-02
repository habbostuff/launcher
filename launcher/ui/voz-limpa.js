/**
 * Limpa a voz antes de ela sair daqui: tira o ruído (GTCRN, de código aberto, em ruido/), corta o grave abafado, clareia e nivela o volume.
 * Se o filtro não servir neste computador, volta o do próprio sistema e o resto continua.
 * Só abre no primeiro clique do microfone, para com ele desligado e some ao sair da chamada.
 */
const ESPERA_DO_FILTRO_MS = 4_000;

const comPrazo = (promessa, ms) => Promise.race([promessa, new Promise((_, errado) => setTimeout(() => errado(new Error('demorou')), ms))]);

/** O caminho da voz: microfone → filtro → ajustes → chamada. O microfone troca a cada clique; do filtro em diante nada recomeça. */
export class VozLimpa {
  name = 'habbostuff-voz-limpa';
  processedTrack;
  #contexto; #crua; #microfone; #filtro; #nivel; #nos = []; #faixa;
  #parar = () => this.#contexto?.suspend().catch(() => {});

  async init({ track, localTrack }) {
    const c = this.#contexto = new AudioContext({ sampleRate: 48_000 });
    await this.#acordar();
    // Parado, o som não passaria pelos nossos ajustes: melhor a voz como ela é do que nenhuma.
    if (c.state !== 'running') return this.destroy();
    this.#faixa = localTrack;
    localTrack?.on('muted', this.#parar);
    this.#montar();
    this.#abrir(track);
    await comPrazo(this.#filtrar(c), ESPERA_DO_FILTRO_MS).catch((e) => this.#semFiltro(e));
  }

  async restart({ track }) {
    this.#abrir(track);
    await this.#acordar();
  }

  get filtrando() { return Boolean(this.#filtro); }

  async destroy() {
    const contexto = this.#contexto;
    this.#filtro = this.#contexto = undefined;
    this.#faixa?.off('muted', this.#parar);
    this.processedTrack?.stop();
    this.processedTrack = undefined;
    await contexto?.close().catch(() => {});
  }

  async #acordar() {
    if (this.#contexto.state !== 'running') await comPrazo(this.#contexto.resume(), 1_000).catch(() => {});
  }

  #abrir(track) {
    this.#crua = track;
    this.#microfone?.disconnect();
    this.#microfone = new MediaStreamAudioSourceNode(this.#contexto, { mediaStream: new MediaStream([track]) });
    this.#ligar();
  }

  async #filtrar(c) {
    const [wasm] = await Promise.all([fetch('ruido/gtcrn.wasm').then((r) => r.arrayBuffer()), c.audioWorklet.addModule('ruido/filtro.js')]);
    const filtro = new AudioWorkletNode(c, 'sem-ruido', { channelCount: 1, channelCountMode: 'explicit', outputChannelCount: [1], processorOptions: { wasm } });
    filtro.onprocessorerror = () => { if (this.#filtro === filtro) this.#semFiltro(new Error('parou')); };
    await new Promise((certo, errado) => { filtro.port.onmessage = ({ data }) => (data === 'pronto' ? certo() : errado(new Error(data))); });
    if (this.#contexto !== c) return; // já saiu da chamada
    filtro.connect(this.#nos[0]);
    this.#filtro = filtro;
    this.#ligar();
  }

  #semFiltro(porque) {
    console.info('voz sem o filtro de ruído:', porque?.message);
    this.#filtro?.disconnect();
    this.#filtro = undefined;
    if (this.#contexto) this.#ligar();
  }

  /** Com o filtro ligado, o do sistema sai, porque um estragaria o som do outro. Nivelar também levanta o que é baixo: sem o filtro, levantaria o ruído. */
  #ligar() {
    this.#microfone.disconnect();
    this.#microfone.connect(this.#filtro ?? this.#nos[0]);
    this.#nivel.ratio.value = this.#filtro ? 2.5 : 1;
    this.#crua.applyConstraints({ echoCancellation: true, noiseSuppression: !this.#filtro, autoGainControl: true }).catch(() => {});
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
}

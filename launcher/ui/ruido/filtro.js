/** Roda no fio do som, fora da tela: tira o ruído da voz. Enquanto o filtro abre, ou se ele não abrir, a voz passa como ela é. */
import { loadGtcrnModule } from './gtcrn.js';

const PASSO = 768; // quanto o filtro limpa de cada vez: 16 ms

registerProcessor('sem-ruido', class extends AudioWorkletProcessor {
  #gtcrn; #estado; #entra; #sai; #onde = 0;

  constructor({ processorOptions }) {
    super();
    this.#abrir(processorOptions.wasm).then(() => this.port.postMessage('pronto'), (e) => this.port.postMessage(String(e?.message ?? e)));
  }

  async #abrir(wasmBinary) {
    const m = await loadGtcrnModule({ wasmBinary, locateFile: (nome) => nome }), bytes = PASSO * Float32Array.BYTES_PER_ELEMENT;
    const [estado, entra, sai] = [m._gtcrn_create(), m._malloc(bytes), m._malloc(bytes)];
    if (!estado || !entra || !sai) throw new Error('sem memória');
    [this.#estado, this.#entra, this.#sai] = [estado, entra, sai];
    m.HEAPF32.fill(0, sai >> 2, (sai >> 2) + PASSO);
    this.#gtcrn = m;
  }

  process([[voz]], [[limpa]]) {
    if (!voz) return true; // entre um microfone e outro
    const m = this.#gtcrn;
    if (!m) { limpa.set(voz); return true; }
    m.HEAPF32.set(voz, (this.#entra >> 2) + this.#onde);
    this.#onde += voz.length;
    if (this.#onde >= PASSO) {
      m._gtcrn_process_48k(this.#estado, this.#entra, this.#sai);
      this.#onde = 0;
    }
    const de = (this.#sai >> 2) + this.#onde;
    limpa.set(m.HEAPF32.subarray(de, de + limpa.length));
    return true;
  }
});

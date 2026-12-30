/**
 * A sala do "Ouvir junto": o que toca, a fila e os votos. Sem rede e sem temporizador próprio: o site a usa para todos,
 * e o tocador usa a mesma, para uma pessoa só, quando o site está fora do ar.
 */
export interface Musica { id: string; titulo: string; artista: string }
interface Pedido extends Musica { de: string | null }
export interface Acao {
  pedir?: Musica;
  tirar?: boolean;
  /** Voto para pular. Quem vota diz qual música ouvia: um voto atrasado não pula a seguinte. */
  pular?: number;
  /** A primeira pessoa a ouvir a música conta quanto ela dura e em que ponto está. Vale só a primeira vez. */
  ouvi?: { vez: number; dura: number; pos: number };
  /** O YouTube não deixou tocar. */
  falhou?: number;
}
/** O que uma pessoa vê. Nunca diz quem pediu nem quem votou. */
export interface Vista {
  vez: number;
  atual: (Musica & { meu: boolean; pos: number; dura: number }) | null;
  fila: (Musica & { meu: boolean })[];
  tocadas: string[];
  ouvindo: number;
  votos: number;
  precisa: number;
  votei: boolean;
}

export const SEM_REPETIR = 10;
export const MAIOR_FILA = 50;
/** Ninguém disse quanto a música dura: um comercial longo, ou ninguém conseguiu ouvir. */
export const SEM_DURACAO_MS = 60_000;

export class Sala {
  #casa: Musica[];
  #agora: () => number;
  #sorte: () => number;
  #ouvindo = new Set<string>();
  #votos = new Set<string>();
  #falhas = new Set<string>();
  #ruins = new Set<string>();
  #fila: Pedido[] = [];
  #atual: Pedido | null = null;
  #vez = 0;
  #comecou = 0;
  #dura = 0;
  #tocadas: string[] = [];

  constructor(casa: Musica[], agora: () => number = Date.now, sorte: () => number = Math.random) {
    this.#casa = casa; this.#agora = agora; this.#sorte = sorte;
  }

  entrar(eu: string): void { this.#ouvindo.add(eu); this.passar(); }

  sair(eu: string): void {
    for (const lista of [this.#ouvindo, this.#votos, this.#falhas]) lista.delete(eu);
    this.#contar();   // com menos gente, os votos que já existem podem bastar
  }

  /** Quanto falta para a música trocar sozinha. Sem ninguém ouvindo, nada troca. */
  falta(): number | null {
    if (!this.#ouvindo.size || !this.#atual) return null;
    return Math.max(0, this.#comecou + (this.#dura ? this.#dura * 1000 : SEM_DURACAO_MS) - this.#agora());
  }

  /** Troca de música, se já passou da hora. */
  passar(): boolean {
    if (!this.#ouvindo.size || (this.#atual && this.falta()! > 0)) return false;
    this.#proxima();
    return true;
  }

  /** Devolve se a ação mudou alguma coisa. Só age quem está ouvindo. */
  agir(eu: string, a: Acao): boolean {
    if (!this.#ouvindo.has(eu)) return false;
    if (a.pedir) return this.#pedir(eu, a.pedir);
    if (a.tirar) {
      const antes = this.#fila.length;
      this.#fila = this.#fila.filter((p) => p.de !== eu);
      return this.#fila.length < antes;
    }
    if (a.ouvi) {
      const { vez, dura, pos } = a.ouvi;
      if (vez !== this.#vez || this.#dura || !(dura > 0) || !(pos >= 0 && pos <= dura)) return false;
      this.#dura = dura; this.#comecou = this.#agora() - pos * 1000;
      return true;
    }
    if (a.pular !== undefined && a.pular === this.#vez) {
      if (this.#atual?.de === eu) { this.#proxima(); return true; }
      if (this.#votos.has(eu)) return false;
      this.#votos.add(eu); this.#contar();
      return true;
    }
    if (a.falhou !== undefined && a.falhou === this.#vez) { this.#falhas.add(eu); this.#contar(); return true; }
    return false;
  }

  vista(eu: string): Vista {
    const limpa = ({ de, ...m }: Pedido) => ({ ...m, meu: de === eu });
    return {
      vez: this.#vez,
      atual: this.#atual && { ...limpa(this.#atual), pos: (this.#agora() - this.#comecou) / 1000, dura: this.#dura },
      fila: this.#fila.map(limpa), tocadas: this.#tocadas, ouvindo: this.#ouvindo.size,
      votos: this.#votos.size, precisa: this.#metade(), votei: this.#votos.has(eu),
    };
  }

  /** Um pedido por pessoa de cada vez, sem repetir o que tocou há pouco. */
  #pedir(eu: string, { id, titulo, artista }: Musica): boolean {
    if (this.#fila.length >= MAIOR_FILA || this.#fila.some((p) => p.de === eu || p.id === id)) return false;
    if (this.#tocadas.includes(id) || this.#ruins.has(id)) return false;
    this.#fila.push({ id, titulo, artista, de: eu });
    return true;
  }

  /** Mais da metade de quem está ouvindo: 1 de 1, 2 de 2, 2 de 3, 16 de 30. */
  #metade(): number { return Math.floor(this.#ouvindo.size / 2) + 1; }

  #contar(): void {
    if (!this.#ouvindo.size) return;
    if (this.#falhas.size >= this.#metade()) this.#ruins.add(this.#atual!.id);
    else if (this.#votos.size < this.#metade()) return;
    this.#proxima();
  }

  #proxima(): void {
    this.#atual = this.#fila.shift() ?? { ...this.#sortear(), de: null };
    this.#vez++; this.#comecou = this.#agora(); this.#dura = 0;
    this.#votos.clear(); this.#falhas.clear();
    const { id } = this.#atual;
    this.#tocadas = [...this.#tocadas.filter((t) => t !== id), id].slice(-SEM_REPETIR);
  }

  #sortear(): Musica {
    const novas = this.#casa.filter((m) => !this.#tocadas.includes(m.id)), boas = novas.filter((m) => !this.#ruins.has(m.id));
    const livres = boas.length ? boas : novas.length ? novas : this.#casa;
    return livres[Math.floor(this.#sorte() * livres.length)]!;
  }
}

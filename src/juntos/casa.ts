import type { Musica } from './sala.ts';

/** O que toca quando ninguém pediu nada. Só canais oficiais, e só versões que mostram a capa do álbum parada, sem clipe. */
const LISTA: [id: string, titulo: string, artista: string][] = [
  ['2ru92T7Y5z0', 'Blinding Lights', 'The Weeknd'], ['_Iahdahe79s', 'Finesse', 'Bruno Mars'],
  ['KQIe_9JR_ZU', 'Chunky', 'Bruno Mars'], ['MVzy1asw8oQ', 'Moonshine', 'Bruno Mars'],
  ['Bd_V0XgLccE', 'Some que ele vem atrás', 'Anitta e Marília Mendonça'], ['gnIhGFHS2sY', 'ROMEO', 'Anitta'],
  ['6XDaccIppNs', 'Deixa Ela Saber', 'Marília Mendonça'], ['QGUa9F8mCek', 'Cuida Bem Dela', 'Marília Mendonça'],
  ['-MJEQSFZF80', 'O Que Falta Em Você Sou Eu', 'Marília Mendonça'], ['OAOXVmr3-rQ', 'Foi Intenso', 'Zé Neto & Cristiano'],
  ['OUXw_lVsCh4', 'Nossa Preferida Sertaneja', 'Gusttavo Lima'], ['OsfAnsMY21M', 'Levitating', 'Dua Lipa'],
  ['ah4jxqEUekI', 'Shape of You', 'Ed Sheeran'], ['nujn6wbr-e8', 'As It Was', 'Harry Styles'],
  ['d_456Kvj7Nk', 'Flowers', 'Miley Cyrus'], ['zOQ4ld6NsXE', 'Viva La Vida', 'Coldplay'],
  ['FXovf5dsRTw', 'Despacito', 'Luis Fonsi'], ['gcglTcjsYQ0', 'Diamonds', 'Rihanna'],
  ['etHo9ZOGgdY', 'Evidências', 'Chitãozinho & Xororó'], ['Kr4EQDVETuA', 'Billie Jean', 'Michael Jackson'],
];
export const CASA: Musica[] = LISTA.map(([id, titulo, artista]) => ({ id, titulo, artista }));

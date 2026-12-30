// Junta a página do tocador num arquivo só: ela não busca nada além do player do YouTube. Uso: node pagina.mjs saida.html
import { readFileSync, writeFileSync } from 'node:fs';
import { stripTypeScriptTypes } from 'node:module';

const ler = (nome) => readFileSync(new URL(nome, import.meta.url), 'utf8').replaceAll('\r\n', '\n');
// A lista de músicas e as regras da sala são as do site: aqui só perdem os tipos.
const sala = ['../../src/juntos/sala.ts', '../../src/juntos/casa.ts'].map((p) => stripTypeScriptTypes(ler(p)).replace(/^export /gm, '')).join('\n');
const estilo = ler('tocador.css').replace(/url\((fontes\/[^)]+)\)/g, (_, f) => `url(data:font/woff2;base64,${readFileSync(new URL(f, import.meta.url)).toString('base64')})`);
writeFileSync(process.argv[2], ler('tocador.html').replace('/*estilo*/', () => estilo).replace('/*codigo*/', () => `${sala}\n${ler('tocador.js')}`));

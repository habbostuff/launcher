// Põe na página do launcher o filtro de ruído da LiveKit. Ele não é de código aberto: fica fora do repositório e vem do npm a cada montagem.
// Uso: npm ci --prefix launcher/voz && node launcher/voz/montar.mjs
import { copyFileSync } from 'node:fs';

const aqui = new URL('.', import.meta.url);
copyFileSync(new URL('node_modules/@livekit/krisp-noise-filter/dist/index.js', aqui), new URL('../ui/krisp.js', aqui));

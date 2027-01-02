// Atualiza o filtro de ruído da voz em ui/ruido/. Só é preciso rodar ao trocar a versão dele: os arquivos ficam no repositório.
// Uso: npm ci --prefix launcher/voz --ignore-scripts && node launcher/voz/montar.mjs. Mudou a versão ou a licença? Acerte ui/ruido/LICENCA.txt.
import { copyFileSync, readFileSync, writeFileSync } from 'node:fs';

const de = new URL('node_modules/@sapphi-red/gtcrn-wasm/dist/', import.meta.url), para = new URL('../ui/ruido/', import.meta.url);
copyFileSync(new URL('gtcrn.wasm', de), new URL('gtcrn.wasm', para));
writeFileSync(new URL('gtcrn.js', para), readFileSync(new URL('index.js', de), 'utf8').replace(/^\/\/# sourceMappingURL=.*$/m, '').trimEnd() + '\n');

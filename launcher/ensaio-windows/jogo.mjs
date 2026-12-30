// Faz o papel do jogo no canal do launcher: diz a senha, conta o quarto, pede o tocador e anota as respostas.
// Uso: node jogo.mjs <arquivo da porta> <arquivo das respostas>. Cada linha que chegar pela entrada vai para o launcher.
import { appendFileSync, readFileSync } from 'node:fs';
import { connect } from 'node:net';
import { createInterface } from 'node:readline';

const [, , bilhete, respostas] = process.argv, [porta, senha] = readFileSync(bilhete, 'utf8').split(' ');
const fio = connect(Number(porta), '127.0.0.1', () => {
  fio.write(`${senha}\n${JSON.stringify({ tipo: 'sala', dentro: true, sala: 1, quarto: 'Ensaio', dono: null, eu: 'Lua.2', nicks: ['Lua.2', 'Sol'] })}\n`);
  createInterface({ input: process.stdin }).on('line', (l) => fio.write(`${l}\n`)).on('close', () => fio.end());
});
createInterface({ input: fio }).on('line', (l) => appendFileSync(respostas, `${l}\n`));
fio.on('close', () => process.exit(0));

// O servidor de voz do ensaio, numa máquina que só existe durante ele. A chave e o segredo só servem aqui.
// O microfone simulado só dá um bipe curto por segundo: sem min_percentile, o servidor às vezes não conta isso como fala.
// O som passa pelo endereço de rede da máquina: o navegador não procura caminho de som por 127.0.0.1.
// Uso direto: node voz.mjs config <arquivo> | node voz.mjs quem
import { createHmac } from 'node:crypto';
import { writeFileSync } from 'node:fs';
import { networkInterfaces } from 'node:os';

export const VOZ = { endereco: 'ws://127.0.0.1:4330', chave: 'ensaio', segredo: 'so-serve-para-o-ensaio-do-windows-1234' };
const b = (o) => Buffer.from(JSON.stringify(o)).toString('base64url');
export function passe(corpo) {
  const s = Math.floor(Date.now() / 1000), t = `${b({ alg: 'HS256', typ: 'JWT' })}.${b({ iss: VOZ.chave, nbf: s - 10, exp: s + 600, ...corpo })}`;
  return `${t}.${createHmac('sha256', VOZ.segredo).update(t).digest('base64url')}`;
}

const [, , oque, onde] = process.argv;
if (oque === 'config') {
  const ip = Object.values(networkInterfaces()).flat().find((i) => i.family === 'IPv4' && !i.internal).address;
  writeFileSync(onde, `port: 4330\nrtc:\n  tcp_port: 4331\n  udp_port: 4332\n  node_ip: ${ip}\n  use_external_ip: false\nkeys:\n  ${VOZ.chave}: ${VOZ.segredo}\naudio:\n  min_percentile: 5\nlogging:\n  level: info\n`);
} else if (oque === 'quem') {
  const r = await fetch('http://127.0.0.1:4330/twirp/livekit.RoomService/ListParticipants', { method: 'POST', headers: { 'content-type': 'application/json', authorization: `Bearer ${passe({ video: { roomAdmin: true, room: 'habbostuff' } })}` }, body: '{"room":"habbostuff"}' });
  const { participants = [] } = await r.json();
  console.log(participants.map((p) => `${p.identity} ${p.state} ${(p.tracks ?? []).map((f) => `${f.source}${f.muted ? ' mudo' : ' ligado'}`).join(',')}`).join(' + ') || 'ninguem');
}

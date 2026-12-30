// Um HabboStuff de mentira para o ensaio no Windows: uma pessoa liberada e uma música tocando. Anota o que pediram.
import { createServer } from 'node:http';
import { appendFileSync } from 'node:fs';
import { VOZ, passe } from './voz.mjs';

const registro = process.argv[2], comecou = Date.now();
const vista = (vez) => ({
  vez, atual: { id: '2ru92T7Y5z0', titulo: 'Blinding Lights', artista: 'The Weeknd', meu: false, pos: (Date.now() - comecou) / 1000, dura: 260 },
  fila: [], tocadas: [], votos: 0, precisa: 1, votei: false, ouvindo: 1,
});
let ligados = [], banido = false, esperando = [];
const BAN = { id: 7, tipo: 'tudo', ate: null, motivo: 'Ofensa', recado: 'Isto é só um ensaio.', lido: false, titulo: 'Seu acesso foi encerrado',
  volta: 'Não tem data para voltar.', curta: 'Sem data para voltar', nota: 'O Habbo oficial continua normal, mas quem usa o nosso launcher não vê você nos quartos.' };
createServer(async (req, res) => {
  const url = new URL(req.url, 'http://x'), qual = `${req.method} ${url.pathname}`;
  let corpo = ''; for await (const c of req) corpo += c;
  appendFileSync(registro, `${qual}${url.search} ${corpo} avatar=${req.headers['hs-avatar'] ?? ''}\n`);
  const json = (o, status = 200) => res.writeHead(status, { 'content-type': 'application/json' }).end(JSON.stringify(o));
  if (url.pathname.startsWith('/api/juntos') && !req.headers.cookie?.includes('hs_sessao=ensaio')) return json({ erro: 'sem_conta' }, 401);
  switch (qual) {
    case 'GET /api/launcher': return json(banido ? { liberado: false, regra: '7.0', limite: BAN } : { liberado: true, regra: '0.0' });
    // O papel da equipe no admin: o roteiro bane e devolve o acesso por aqui.
    case 'POST /ensaio/ban': banido = true; for (const solta of esperando.splice(0)) solta(); return json({});
    case 'POST /ensaio/solta': banido = false; return json({});
    case 'GET /api/inicio': return json({ figurinhas: [], noticias: [] });
    case 'GET /api/figurinha': return json({ figurinha: null });
    case 'GET /api/voz': return json({ voz: Boolean(process.env.COM_VOZ) });
    case 'POST /api/voz': return json({ endereco: VOZ.endereco, passe: passe({ sub: decodeURIComponent(req.headers['hs-avatar'] ?? 'Lua'), video: { room: 'habbostuff', roomJoin: true, canSubscribe: true, canPublish: true, canPublishSources: ['microphone'], canPublishData: false } }) });
    case 'GET /api/presenca': {
      const responder = () => (res.writableEnded ? null : banido ? json({ erro: 'sem_acesso' }, 403) : json({ versao: 1, pessoas: [], sumidos: [], regra: '0.0' }));
      if (banido || url.searchParams.get('versao') === '0') return responder();
      esperando.push(responder);
      return setTimeout(responder, 25_000);
    }
    case 'POST /api/presenca': return json({});
    case 'GET /api/musicas': return json({ musicas: [{ id: 'dQw4w9WgXcQ', titulo: 'Achada na busca', canal: 'Canal' }] });
    case 'GET /api/juntos':
      ligados.push(res); res.writeHead(200, { 'content-type': 'text/event-stream' });
      return res.write(`data: ${JSON.stringify(vista(1))}\n\n`);
    case 'DELETE /api/juntos': for (const l of ligados) l.end(); ligados = []; return res.writeHead(204).end();
    case 'POST /api/juntos': return json(vista(1));
    default: return json({}, 404);
  }
}).listen(4310, '127.0.0.1');

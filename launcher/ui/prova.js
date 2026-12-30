/**
 * Quem pode jogar: a pessoa prova que o habbo é dela, com um código na missão, e o dono do site libera. A trava de verdade
 * está no site; aqui a tela só mostra em que passo ela está, e o que a equipe decidiu, com os textos que vêm dele.
 */
const { invoke } = window.__TAURI__.core;
const { listen } = window.__TAURI__.event;
const $ = (id) => document.getElementById(id);
const avisar = (texto) => { $('aviso-prova').textContent = texto; };

const ESPERANDO_MS = 15_000;
/** A equipe pode desfazer um ban antes do prazo. */
const BANIDO_MS = 30_000;
const TEXTOS = {
  conferindo: 'Conferindo o seu acesso.',
  sem_prova: 'O HabboStuff está em teste fechado. Confirme que este habbo é seu para pedir acesso.',
  esperando: 'Habbo confirmado. Falta a equipe do HabboStuff liberar o seu acesso. Quando liberar, o Jogar aparece aqui.',
  sem_site: 'O HabboStuff não respondeu, e só ele sabe se o seu acesso foi liberado.',
  atualizar: 'Saiu uma versão nova do launcher. Baixe e instale por cima desta para continuar jogando.',
};
/** O navegador só espera até uns 24 dias de uma vez; os prazos são de até 7. */
const MAIOR_ESPERA_MS = 20 * 86_400_000;
let acesso = 'conferindo', provando = false, vez = 0, relogio, volta, aberto = null, limiteAgora, aoMudar = () => {};
export const podeJogar = () => acesso === 'liberado';
export const acompanharAcesso = (f) => { aoMudar = f; };

function mostrar(novo) {
  acesso = novo;
  clearTimeout(relogio);
  if (novo === 'esperando' || novo === 'sem_site') relogio = setTimeout(conferirAcesso, ESPERANDO_MS);
  if (novo === 'banido') relogio = setTimeout(conferirAcesso, BANIDO_MS);
  $('form-prova').hidden = !provando;
  $('porta').hidden = provando || novo === 'liberado' || novo === 'banido';
  // O texto igual não é escrito de novo: o leitor de tela o repetiria a cada conferida.
  const texto = TEXTOS[novo] ?? '';
  if ($('porta-texto').textContent !== texto) $('porta-texto').textContent = texto;
  $('confirmar').hidden = novo !== 'sem_prova';
  $('baixar').hidden = novo !== 'atualizar';
  $('conferir-acesso').hidden = !['esperando', 'sem_site'].includes(novo);
  aoMudar();
}

const escrever = (id, texto) => { $(id).hidden = !texto; if ($(id).textContent !== texto) $(id).textContent = texto; };
/** O ban toma o lugar do Jogar. O aviso fica embaixo dele até a pessoa ler; depois, o que ela perdeu, até acabar. */
function mostrarDecisao(limite, aviso) {
  const banido = limite?.tipo === 'tudo' ? limite : null, ler = banido ?? aviso, parte = ler ? null : limite;
  limiteAgora = limite;
  aberto = banido ? null : aviso?.id ?? null;
  $('situacao').hidden = !ler;
  if (ler) {
    escrever('situacao-titulo', ler.titulo);
    escrever('situacao-volta', banido ? ler.volta : '');
    escrever('situacao-motivo', `Motivo: ${ler.motivo}`);
    escrever('situacao-recado', ler.recado ?? '');
    escrever('situacao-nota', banido ? ler.nota : ler.volta);
    $('entendi').hidden = Boolean(banido);
  }
  $('sem').hidden = !parte;
  if (parte) { escrever('sem-titulo', parte.titulo); escrever('sem-texto', `${parte.motivo}. ${parte.curta}.`); }
  $('falar').hidden = !banido && !parte;
  // Acabou o prazo: a tela confere sozinha, sem esperar a próxima leitura.
  clearTimeout(volta);
  if (limite?.ate) volta = setTimeout(conferirAcesso, Math.min(MAIOR_ESPERA_MS, Math.max(0, new Date(limite.ate).getTime() - Date.now()) + 1_000));
}

/** Com `sabido`, a tela abre já com a última resposta e confere por trás. Trocou de habbo no meio: vale só a última pergunta. */
export async function conferirAcesso(sabido) {
  const eu = ++vez;
  if (sabido) { provando = false; avisar(''); mostrar(sabido); }
  const { acesso: novo, limite, aviso } = await invoke('acesso').catch(() => ({ acesso: 'sem_site' }));
  if (eu !== vez) return;
  mostrarDecisao(limite, aviso);
  // Quem está com o código na mão não perde a tela.
  if (novo !== 'sem_prova') provando = false;
  mostrar(novo);
}

/** Um pedido por vez: o botão espera a resposta. */
async function com(botao, fazer) {
  botao.disabled = true;
  avisar('');
  try { await fazer(); } catch (motivo) { avisar(String(motivo)); } finally { botao.disabled = false; }
}

$('confirmar').addEventListener('click', () => com($('confirmar'), async () => {
  $('prova').textContent = await invoke('pedir_codigo');
  provando = true;
  mostrar('sem_prova');
  $('conferir').focus({ focusVisible: false });
}));
$('conferir-acesso').addEventListener('click', () => com($('conferir-acesso'), () => conferirAcesso()));
$('baixar').addEventListener('click', () => com($('baixar'), () => invoke('baixar_o_novo')));
$('falar').addEventListener('click', () => com($('falar'), () => invoke('falar_com_a_equipe')));
$('entendi').addEventListener('click', () => { if (aberto !== null) invoke('entendi', { id: aberto }); mostrarDecisao(limiteAgora); });
$('desistir').addEventListener('click', () => { provando = false; avisar(''); mostrar('sem_prova'); });
$('form-prova').addEventListener('submit', (e) => {
  e.preventDefault();
  com($('conferir'), async () => {
    const r = await invoke('conferir_missao');
    if (r.estado === 'certo') return conferirAcesso('conferindo');
    if (r.estado === 'venceu') { provando = false; mostrar('sem_prova'); }
    avisar(r.estado === 'cedo' ? `Espere ${r.espera} segundos e clique de novo.`
      : r.estado === 'venceu' ? 'Este código venceu. Peça outro.'
      : r.missao ? `Ainda não vi o código. A missão está assim: ${r.missao}` : 'Ainda não vi o código na missão. Ela está vazia.');
  });
});
// Mudou o que a pessoa pode, ou a sessão acabou, com o jogo aberto.
await listen('acesso', () => conferirAcesso());

# Instala o HabboStuff num Windows de verdade e confere o launcher, o canal e o tocador, com o jogo em demonstração.
# Uso: pwsh ensaio.ps1 <instalador.exe> <pasta das fotos>. Nada aqui fala com o hotel nem com o site de verdade.
param([string]$Instalador, [string]$Fotos)
$ErrorActionPreference = 'Stop'
$aqui = $PSScriptRoot; New-Item -ItemType Directory -Force $Fotos | Out-Null; $Fotos = (Resolve-Path $Fotos).Path
$dados = "$env:LOCALAPPDATA\br.habbostuff.launcher"; $app = "$env:LOCALAPPDATA\HabboStuff"
# O instalador já sai com o endereço do site de verdade: o ensaio usa o de mentira, deste computador.
$env:HABBOSTUFF_URL = 'http://127.0.0.1:4310'
$script:erros = 0
function Conferir([string]$oque, [bool]$certo, $visto = '') { if ($certo) { "certo   $oque" } else { $script:erros++; "ERRADO  $oque  [$visto]" } }
function Esperar([scriptblock]$ate, [int]$segundos = 15) { $fim = (Get-Date).AddSeconds($segundos); while ((Get-Date) -lt $fim) { if (& $ate) { return $true }; Start-Sleep -Milliseconds 100 }; return $false }

Add-Type -AssemblyName System.Windows.Forms, System.Drawing
Add-Type @'
using System; using System.Collections.Generic; using System.Runtime.InteropServices; using System.Text;
public static class Tela {
  [StructLayout(LayoutKind.Sequential)] public struct Rect { public int L, T, R, B; }
  [StructLayout(LayoutKind.Sequential)] public struct Ponto { public int X, Y; }
  delegate bool Cada(IntPtr h, IntPtr l);
  [DllImport("user32.dll")] static extern bool EnumWindows(Cada c, IntPtr l);
  [DllImport("user32.dll", CharSet = CharSet.Unicode)] static extern int GetWindowTextW(IntPtr h, StringBuilder t, int n);
  [DllImport("user32.dll")] static extern uint GetWindowThreadProcessId(IntPtr h, out uint pid);
  [DllImport("user32.dll")] public static extern bool IsWindowVisible(IntPtr h);
  [DllImport("user32.dll")] static extern bool GetWindowRect(IntPtr h, out Rect r);
  [DllImport("user32.dll")] static extern bool GetClientRect(IntPtr h, out Rect r);
  [DllImport("user32.dll")] static extern bool ClientToScreen(IntPtr h, ref Ponto p);
  [DllImport("user32.dll")] public static extern IntPtr GetForegroundWindow();
  [DllImport("user32.dll")] public static extern bool SetForegroundWindow(IntPtr h);
  [DllImport("user32.dll")] public static extern bool ShowWindow(IntPtr h, int como);
  [DllImport("user32.dll")] public static extern bool SetWindowPos(IntPtr h, IntPtr depois, int x, int y, int l, int a, uint f);
  [DllImport("user32.dll")] static extern bool SetCursorPos(int x, int y);
  [DllImport("user32.dll")] static extern void mouse_event(uint f, uint x, uint y, uint d, IntPtr e);
  [DllImport("user32.dll")] static extern IntPtr GetWindow(IntPtr h, uint qual);
  [DllImport("user32.dll")] public static extern bool SetProcessDPIAware();
  public static IntPtr Achar(string titulo, uint pid) {
    IntPtr achada = IntPtr.Zero; long maior = -1;
    EnumWindows((h, l) => { uint p; GetWindowThreadProcessId(h, out p); var t = new StringBuilder(200); GetWindowTextW(h, t, 200); Rect r; GetWindowRect(h, out r);
      long area = (long)(r.R - r.L) * (r.B - r.T);
      if ((pid == 0 || p == pid) && (string.IsNullOrEmpty(titulo) ? IsWindowVisible(h) && area > 40000 : t.ToString() == titulo) && area > maior) { achada = h; maior = area; } return true; }, IntPtr.Zero);
    return achada;
  }
  public static int[] Onde(IntPtr h) { Rect r; GetWindowRect(h, out r); return new[] { r.L, r.T, r.R - r.L, r.B - r.T }; }
  public static int[] Dentro(IntPtr h) { Rect r; var p = new Ponto(); GetClientRect(h, out r); ClientToScreen(h, ref p); return new[] { p.X, p.Y, r.R, r.B }; }
  public static void Clicar(int x, int y) { SetCursorPos(x, y); System.Threading.Thread.Sleep(60); mouse_event(2, 0, 0, 0, IntPtr.Zero); System.Threading.Thread.Sleep(40); mouse_event(4, 0, 0, 0, IntPtr.Zero); }
  [DllImport("user32.dll")] public static extern bool PostMessageW(IntPtr h, uint m, IntPtr a, IntPtr b);
  /// A primeira está acima da segunda?
  public static bool Acima(IntPtr a, IntPtr b) { for (var h = GetWindow(b, 3); h != IntPtr.Zero; h = GetWindow(h, 3)) if (h == a) return true; return false; }
}
'@
[Tela]::SetProcessDPIAware() | Out-Null
function Foto([string]$nome) {
  $t = [System.Windows.Forms.Screen]::PrimaryScreen.Bounds; $b = New-Object System.Drawing.Bitmap $t.Width, $t.Height; $g = [System.Drawing.Graphics]::FromImage($b)
  $g.CopyFromScreen($t.Location, [System.Drawing.Point]::Empty, $t.Size); $b.Save("$Fotos\$nome.png"); $g.Dispose(); $b.Dispose()
}
function Frente { $h = [Tela]::GetForegroundWindow(); if ($h -eq $script:jogo) { 'jogo' } elseif ($h -eq $script:toc) { 'tocador' } else { "outra $h" } }
function Junto { $j = [Tela]::Dentro($script:jogo); $t = [Tela]::Onde($script:toc); ($t[0] - $j[0]) -eq 3 -and ($t[1] - $j[1]) -eq 3 }
function Lugares { "jogo $([Tela]::Dentro($script:jogo) -join ',') tocador $([Tela]::Onde($script:toc) -join ',') frente $(Frente)" }

Start-Process $Instalador '/S' -Wait
Conferir 'o instalador pôs o launcher e o jogo' ((Test-Path "$app\HabboStuff.exe") -and (Test-Path "$app\jogo\habbostuff-jogo.exe") -and (Test-Path "$app\jogo\LICENSE-Rustbbo.txt")) (Get-ChildItem $app -Recurse -Name)
"instalado: $([math]::Round((Get-ChildItem $app -Recurse | Measure-Object Length -Sum).Sum / 1MB, 1)) MB; instalador: $([math]::Round((Get-Item $Instalador).Length / 1MB, 1)) MB"
if ($env:HABBOSTUFF_SITE) { Conferir 'o launcher sai com o endereço do site' ([IO.File]::ReadAllText("$app\HabboStuff.exe", [Text.Encoding]::Latin1).Contains($env:HABBOSTUFF_SITE)) }
Conferir 'há atalho no menu Iniciar' ([bool](Get-ChildItem "$env:APPDATA\Microsoft\Windows\Start Menu\Programs" -Recurse -Filter 'HabboStuff*.lnk'))

New-Item -ItemType Directory -Force "$dados\jogo" | Out-Null
$agora = [DateTimeOffset]::UtcNow.ToUnixTimeSeconds()
'{"nick":"Lua","volume_da_musica":0}' | Set-Content -NoNewline "$dados\launcher.json"
"{`"nick`":`"Lua`",`"bilhete`":`"ensaio`",`"liberado_em`":$agora}" | Set-Content -NoNewline "$dados\conta.json"
$registro = "$Fotos\site.txt"; $respostas = "$Fotos\canal.txt"; '' | Set-Content $registro; '' | Set-Content $respostas
$site = Start-Process node "`"$aqui\site.mjs`" `"$registro`"" -PassThru -NoNewWindow
$launcher = Start-Process "$app\HabboStuff.exe" -PassThru
Conferir 'o launcher abriu a janela' (Esperar { [Tela]::Achar('HabboStuff', $launcher.Id) -ne [IntPtr]::Zero -and [Tela]::IsWindowVisible([Tela]::Achar('HabboStuff', $launcher.Id)) } 40)
Conferir 'a tela perguntou ao site se pode jogar' (Esperar { Select-String -Quiet 'GET /api/launcher' $registro } 40)
Start-Sleep 2; Foto '1-launcher'

$env:OC_CACHE = "$dados\jogo\cache"; $env:RUST_LOG = 'warn,client=info'
$demo = Start-Process "$app\jogo\habbostuff-jogo.exe" '--demo' -PassThru -WorkingDirectory "$dados\jogo" -RedirectStandardError "$Fotos\jogo.txt"
$abriu = Esperar { $script:jogo = [Tela]::Achar('', $demo.Id); $script:jogo -ne [IntPtr]::Zero } 60
Conferir 'o jogo abriu em demonstração' $abriu $(if ($demo.HasExited) { "saiu com $($demo.ExitCode)" })
if (-not $abriu) { Foto 'sem-jogo'; Get-Content "$Fotos\jogo.txt" -Tail 20; Stop-Process $site, $launcher -ErrorAction Ignore; exit 1 }
$tela = [System.Windows.Forms.Screen]::PrimaryScreen.Bounds
[Tela]::SetWindowPos($script:jogo, [IntPtr]::Zero, 20, 20, $tela.Width - 60, $tela.Height - 100, 0x44) | Out-Null
[Tela]::SetForegroundWindow($script:jogo) | Out-Null; Start-Sleep 12

$bilhete = "$dados\jogo\canal.sock"
Conferir 'o launcher deixou a porta e a senha' ((Get-Content -Raw $bilhete) -match '^\d+ [0-9a-f]{32}$')
$p = New-Object System.Diagnostics.ProcessStartInfo 'node', "`"$aqui\jogo.mjs`" `"$bilhete`" `"$respostas`""; $p.RedirectStandardInput = $true; $p.UseShellExecute = $false
$canal = [System.Diagnostics.Process]::Start($p)
Conferir 'o launcher conta do tocador ao jogo' (Esperar { Select-String -Quiet '"aberto":false' $respostas }) (Get-Content $respostas)
[Tela]::SetForegroundWindow($script:jogo) | Out-Null
$relogio = [Diagnostics.Stopwatch]::StartNew(); $canal.StandardInput.WriteLine('{"tipo":"tocador"}')
$apareceu = Esperar { $script:toc = [Tela]::Achar('Ouvir junto', $launcher.Id); $script:toc -ne [IntPtr]::Zero -and [Tela]::IsWindowVisible($script:toc) } 30
Conferir "o tocador apareceu em $($relogio.ElapsedMilliseconds) ms" $apareceu (Get-Content $respostas)
Start-Sleep 1; Foto '2-tocador'
Conferir 'encostado no canto do jogo' (Junto) (Lugares)
Conferir 'o teclado continua no jogo' ((Frente) -eq 'jogo') (Lugares)
Conferir 'o jogo soube a altura' (Select-String -Quiet '"aberto":true,"altura":[1-9]' $respostas) (Get-Content $respostas)

$antes = [Tela]::Onde($script:toc)
[Tela]::Clicar($antes[0] + 16, $antes[1] + 16)
Conferir 'o clique ligou a música' (Esperar { Select-String -Quiet 'GET /api/juntos' $registro } 8) (Get-Content $registro -Tail 5)
Conferir 'a música vai no nome do avatar que está no jogo' (Select-String -Quiet 'GET /api/juntos  avatar=Lua%2E2' $registro) (Get-Content $registro -Tail 5)
Conferir 'o site soube quem está ouvindo' (Esperar { Select-String -Quiet '"musica":\s*true' $registro } 5) (Get-Content $registro -Tail 5)
Start-Sleep 6; Foto '3-tocando'
$aberto = [Tela]::Onde($script:toc)
Conferir 'cresceu para mostrar o player' ($aberto[3] -gt $antes[3] + 100) (Lugares)
Conferir 'clicar nele não tirou o teclado do jogo' ((Frente) -eq 'jogo') (Lugares)
Conferir 'continua encostado' (Junto) (Lugares)

$piscou = 0
[Tela]::SetWindowPos($script:jogo, [IntPtr]::Zero, 90, 60, 0, 0, 0x15) | Out-Null
Conferir 'acompanha o jogo quando ele anda' (Esperar { Junto } 2) (Lugares)
$j = [Tela]::Onde($script:jogo)
foreach ($n in 1..6) { [Tela]::Clicar($j[0] + 500, $j[1] + 400); foreach ($m in 1..5) { if (-not [Tela]::Acima($script:toc, $script:jogo)) { $piscou++ }; Start-Sleep -Milliseconds 20 } }
Conferir 'clicar no quarto não o cobre' ($piscou -eq 0) "$piscou de 30"

# Onde ficam o "pedir" e o "fechar a busca", na linha logo abaixo do player.
$t = [Tela]::Onde($script:toc); [Tela]::Clicar($t[0] + 159, $t[1] + 247)
Conferir 'abrir a busca pega o teclado' (Esperar { (Frente) -eq 'tocador' } 3) (Lugares)
Start-Sleep -Milliseconds 400; [System.Windows.Forms.SendKeys]::SendWait('anitta'); Start-Sleep -Milliseconds 300; [System.Windows.Forms.SendKeys]::SendWait('{ENTER}')
Conferir 'o que foi digitado chegou à busca' (Esperar { Select-String -Quiet 'GET /api/musicas\?q=anitta' $registro } 5) (Get-Content $registro -Tail 4)
Start-Sleep -Milliseconds 600; Foto '4-busca'
$t = [Tela]::Onde($script:toc); [Tela]::Clicar($t[0] + 195, $t[1] + 247)
Conferir 'fechar a busca devolve o teclado ao jogo' (Esperar { (Frente) -eq 'jogo' } 3) (Lugares)
Start-Sleep -Milliseconds 500
$bloco = Start-Process notepad -PassThru; $script:nota = [IntPtr]::Zero
Conferir 'o bloco de notas abriu na frente' (Esperar { $script:nota = [Tela]::GetForegroundWindow(); $script:nota -ne [IntPtr]::Zero -and $script:nota -ne $script:jogo -and $script:nota -ne $script:toc } 10) (Lugares)
[Tela]::SetWindowPos($script:nota, [IntPtr]::Zero, 60, 40, 500, 400, 0x44) | Out-Null; Start-Sleep 1; Foto '5-coberto'
Conferir 'outra janela por cima cobre o tocador também' ([Tela]::Acima($script:nota, $script:toc) -and [Tela]::Acima($script:toc, $script:jogo)) (Lugares)
[Tela]::ShowWindow($script:nota, 0) | Out-Null; [Tela]::SetForegroundWindow($script:jogo) | Out-Null; Start-Sleep 1
[Tela]::ShowWindow($script:jogo, 6) | Out-Null
Conferir 'some com o jogo minimizado' (Esperar { -not [Tela]::IsWindowVisible($script:toc) } 3)
Conferir 'e a música para' (Esperar { Select-String -Quiet 'DELETE /api/juntos' $registro } 5)
[Tela]::ShowWindow($script:jogo, 9) | Out-Null; [Tela]::SetForegroundWindow($script:jogo) | Out-Null
Conferir 'volta junto com ele' (Esperar { [Tela]::IsWindowVisible($script:toc) } 4)
Conferir 'e a música também' (Esperar { @(Select-String 'GET /api/juntos' $registro).Count -ge 2 } 5)

$todos = Get-CimInstance Win32_Process; $deles = @($launcher.Id); do { $n = $deles.Count; $deles = @($deles + ($todos | Where-Object { $_.ParentProcessId -in $deles }).ProcessId | Select-Object -Unique) } while ($deles.Count -gt $n)
$usa = { param($ids) [math]::Round((Get-Process -Id $ids -ErrorAction Ignore | Measure-Object PrivateMemorySize64 -Sum).Sum / 1MB) }
"memória com a música: launcher e tocador $(& $usa $deles) MB em $($deles.Count) processos; jogo $(& $usa $demo.Id) MB"
$canal.StandardInput.WriteLine('{"tipo":"tocador"}')
Conferir 'o segundo clique fecha o tocador' (Esperar { [Tela]::Achar('Ouvir junto', $launcher.Id) -eq [IntPtr]::Zero } 5)
Start-Sleep 3; "memória sem o tocador: launcher $(& $usa $deles) MB"
Conferir 'o launcher mede o jogo' (Test-Path "$dados\medicao-rust.csv") (Get-ChildItem $dados -Name)
$canal.StandardInput.WriteLine('{"tipo":"tocador"}'); Esperar { [Tela]::Achar('Ouvir junto', $launcher.Id) -ne [IntPtr]::Zero } 10 | Out-Null; Start-Sleep 1
[Tela]::PostMessageW([Tela]::Achar('HabboStuff', $launcher.Id), 0x10, [IntPtr]::Zero, [IntPtr]::Zero) | Out-Null
Conferir 'fechar o launcher fecha tudo' (Esperar { $launcher.HasExited } 8) $(if ([Tela]::Achar('Ouvir junto', $launcher.Id) -ne [IntPtr]::Zero) { 'o tocador ficou' })
Conferir 'e o jogo continua aberto' (-not $demo.HasExited)
Stop-Process -Id $demo.Id, $bloco.Id, $canal.Id, $launcher.Id -Force -ErrorAction Ignore

# Agora sem ninguém no papel do jogo: é ele mesmo quem se liga ao launcher, como na casa das pessoas.
Remove-Item $bilhete -ErrorAction Ignore; '' | Set-Content $registro
$launcher = Start-Process "$app\HabboStuff.exe" -PassThru
Conferir 'o launcher abre de novo e deixa outra porta' (Esperar { Test-Path $bilhete } 30)
$env:HABBOSTUFF_CANAL = $bilhete
$demo = Start-Process "$app\jogo\habbostuff-jogo.exe" '--demo' -PassThru -WorkingDirectory "$dados\jogo" -RedirectStandardError "$Fotos\jogo-ligado.txt"
Conferir 'o jogo se liga ao launcher e diz com que avatar está' (Esperar { (Select-String -Quiet 'avatar=Demo' $registro) } 60) (Get-Content $registro -Tail 6)
$script:jogo = [Tela]::Achar('', $demo.Id)
[Tela]::SetWindowPos($script:jogo, [IntPtr]::Zero, 0, 0, $tela.Width, $tela.Height - 48, 0x44) | Out-Null
[Tela]::SetForegroundWindow($script:jogo) | Out-Null; Start-Sleep 4; Foto '6-jogo-ligado'
[Tela]::PostMessageW($script:jogo, 0x10, [IntPtr]::Zero, [IntPtr]::Zero) | Out-Null
Conferir 'o jogo fecha normalmente' (Esperar { $demo.HasExited } 10)
Conferir 'e o site fica sabendo que a pessoa saiu' (Esperar { Select-String -Quiet '"mostrar":\s*false' $registro } 10) (Get-Content $registro -Tail 6)
Conferir 'o launcher continua aberto' (-not $launcher.HasExited)

# A equipe bane a pessoa com o jogo aberto: ele mostra o motivo, conta 20 segundos e fecha sozinho.
$ensaio = { param($oque) Invoke-RestMethod -Method Post "http://127.0.0.1:4310/ensaio/$oque" | Out-Null }
'' | Set-Content $registro
$demo = Start-Process "$app\jogo\habbostuff-jogo.exe" '--demo' -PassThru -WorkingDirectory "$dados\jogo" -RedirectStandardError "$Fotos\jogo-ban.txt"
Conferir 'o jogo abre outra vez' (Esperar { Select-String -Quiet 'avatar=Demo' $registro } 60) (Get-Content $registro -Tail 6)
$script:jogo = [Tela]::Achar('', $demo.Id)
[Tela]::SetWindowPos($script:jogo, [IntPtr]::Zero, 0, 0, $tela.Width, $tela.Height - 48, 0x44) | Out-Null
[Tela]::SetForegroundWindow($script:jogo) | Out-Null; Start-Sleep 4
& $ensaio 'ban'; $relogio = [Diagnostics.Stopwatch]::StartNew(); Start-Sleep 3; Foto '7-ban'
$fechou = Esperar { $demo.HasExited } 30; $levou = [math]::Round($relogio.Elapsed.TotalSeconds, 1)
Conferir "banida, o jogo fecha sozinho ($levou s)" ($fechou -and $levou -gt 15 -and $levou -lt 24.5) $levou
Conferir 'e o launcher continua aberto, com o motivo' (-not $launcher.HasExited)
[Tela]::SetForegroundWindow([Tela]::Achar('HabboStuff', $launcher.Id)) | Out-Null; Start-Sleep 1; Foto '8-launcher-ban'

# O mesmo com um jogo travado, que não escuta ninguém: passados 25 segundos, quem o fecha é o launcher.
Stop-Process -Id $launcher.Id -Force -ErrorAction Ignore; Start-Sleep 1; & $ensaio 'solta'
"{`"nick`":`"Lua`",`"bilhete`":`"ensaio`",`"liberado_em`":$agora}" | Set-Content -NoNewline "$dados\conta.json"
Remove-Item $bilhete -ErrorAction Ignore; Remove-Item Env:HABBOSTUFF_CANAL; '' | Set-Content $registro
$launcher = Start-Process "$app\HabboStuff.exe" -PassThru
Conferir 'com o acesso devolvido, o launcher abre' (Esperar { (Test-Path $bilhete) -and (Select-String -Quiet 'GET /api/launcher' $registro) } 40)
$demo = Start-Process "$app\jogo\habbostuff-jogo.exe" '--demo' -PassThru -WorkingDirectory "$dados\jogo" -RedirectStandardError "$Fotos\jogo-travado.txt"
$canal = [System.Diagnostics.Process]::Start($p)
Conferir 'o site sabe que ela está jogando' (Esperar { Select-String -Quiet 'GET /api/presenca.*avatar=Lua%2E2' $registro } 20) (Get-Content $registro -Tail 6)
Start-Sleep 4; & $ensaio 'ban'; $relogio.Restart()
$fechou = Esperar { $demo.HasExited } 40; $levou = [math]::Round($relogio.Elapsed.TotalSeconds, 1)
Conferir "o launcher fecha o jogo travado ($levou s)" ($fechou -and $levou -gt 20) $levou
Stop-Process -Id $demo.Id, $canal.Id, $site.Id, $launcher.Id -Force -ErrorAction Ignore
"$script:erros erro(s)"; exit [math]::Min($script:erros, 1)

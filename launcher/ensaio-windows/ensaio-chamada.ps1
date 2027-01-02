# Entra na chamada, liga o microfone e sai, com o launcher de verdade, um servidor de voz só deste computador e um microfone simulado.
# Uso: pwsh ensaio-chamada.ps1 <instalador.exe> <livekit-server.exe> <pasta dos registros>
param([string]$Instalador, [string]$Servidor, [string]$Fotos)
$ErrorActionPreference = 'Stop'
$aqui = $PSScriptRoot; New-Item -ItemType Directory -Force $Fotos | Out-Null; $Fotos = (Resolve-Path $Fotos).Path
$dados = "$env:LOCALAPPDATA\br.habbostuff.launcher"; $app = "$env:LOCALAPPDATA\HabboStuff"; $script:erros = 0
function Conferir([string]$oque, [bool]$certo, $visto = '') { if ($certo) { "certo   $oque" } else { $script:erros++; "ERRADO  $oque  [$visto]" } }
function Esperar([scriptblock]$ate, [int]$segundos = 15) { $fim = (Get-Date).AddSeconds($segundos); while ((Get-Date) -lt $fim) { if (& $ate) { return $true }; Start-Sleep -Milliseconds 250 }; return $false }
function Quem { node "$aqui\voz.mjs" quem }

# O instalador já sai com o endereço do site de verdade: o ensaio usa o de mentira, deste computador.
$env:HABBOSTUFF_URL = 'http://127.0.0.1:4310'
Start-Process $Instalador '/S' -Wait
New-Item -ItemType Directory -Force "$dados\jogo" | Out-Null
'{"nick":"Lua","volume_da_musica":0}' | Set-Content -NoNewline "$dados\launcher.json"
"{`"nick`":`"Lua`",`"bilhete`":`"ensaio`",`"liberado_em`":$([DateTimeOffset]::UtcNow.ToUnixTimeSeconds())}" | Set-Content -NoNewline "$dados\conta.json"
$registro = "$Fotos\site-chamada.txt"; $respostas = "$Fotos\canal-chamada.txt"; '' | Set-Content $registro; '' | Set-Content $respostas
node "$aqui\voz.mjs" config "$Fotos\voz.yaml"
$voz = Start-Process $Servidor "--config `"$Fotos\voz.yaml`"" -PassThru -RedirectStandardError "$Fotos\voz.txt" -RedirectStandardOutput "$Fotos\voz-saida.txt"
$env:COM_VOZ = '1'; $site = Start-Process node "`"$aqui\site.mjs`" `"$registro`"" -PassThru -NoNewWindow
Conferir 'o servidor de voz abriu' (Esperar { (Quem) -eq 'ninguem' } 20) (Get-Content "$Fotos\voz.txt" -Tail 5 -ErrorAction Ignore)
# O navegador embutido ignora a variável de ambiente quando o programa roda como administrador, como nesta máquina. O registro vale sempre.
$politica = 'HKLM:\Software\Policies\Microsoft\Edge\WebView2\AdditionalBrowserArguments'
New-Item -Force $politica | Out-Null; Set-ItemProperty $politica 'HabboStuff.exe' '--use-fake-device-for-media-stream --remote-debugging-port=9333'
$launcher = Start-Process "$app\HabboStuff.exe" -PassThru
$bilhete = "$dados\jogo\canal.sock"
Conferir 'o launcher abriu' (Esperar { (Test-Path $bilhete) -and (Select-String -Quiet 'GET /api/launcher' $registro) } 40)
Start-Sleep 2
$p = New-Object System.Diagnostics.ProcessStartInfo 'node', "`"$aqui\jogo.mjs`" `"$bilhete`" `"$respostas`""; $p.RedirectStandardInput = $true; $p.UseShellExecute = $false
$canal = [System.Diagnostics.Process]::Start($p)
Conferir 'o jogo fica sabendo que há chamada' (Esperar { Select-String -Quiet '"tipo":"chamada"' $respostas } 20) (Get-Content $respostas)
$relogio = [Diagnostics.Stopwatch]::StartNew(); $canal.StandardInput.WriteLine('{"tipo":"chamada","faz":"entrar"}')
Conferir 'entrou na chamada, com o avatar do jogo' (Esperar { (Quem) -match '^Lua\.2 ACTIVE' } 45) "$(Quem) | $(Get-Content $respostas -Tail 3)"
"levou $($relogio.ElapsedMilliseconds) ms"
powershell -NoProfile -Command "Add-Type -AssemblyName System.Speech; `$f = New-Object System.Speech.Synthesis.SpeechSynthesizer; `$f.SetOutputToWaveFile('$Fotos\fala.wav'); `$f.Speak('Hello everyone, I just joined the room and I can hear you very well. Who wants to play a match with me tonight?'); `$f.Dispose()"
$filtro = node "$aqui\filtro.mjs" 9333 "$Fotos\fala.wav" 2>&1 | Out-String
Conferir 'o filtro de ruído abre no launcher instalado e limpa' ($LASTEXITCODE -eq 0) $filtro; $filtro
$canal.StandardInput.WriteLine('{"tipo":"chamada","faz":"microfone","ligado":true}')
Conferir 'o microfone ligou e o som chega ao servidor' (Esperar { (Quem) -match 'MICROPHONE ligado' } 20) "$(Quem) | $(Get-Content $respostas -Tail 3)"
Conferir 'o jogo vê quem está falando' (Esperar { Select-String -Quiet '"tipo":"falando","nicks":\["Lua.2"\]' $respostas } 15) (Get-Content $respostas -Tail 4)
$canal.StandardInput.WriteLine('{"tipo":"chamada","faz":"microfone","ligado":false}')
Conferir 'o microfone desligou' (Esperar { (Quem) -notmatch 'ligado' } 10) (Quem)
$canal.StandardInput.WriteLine('{"tipo":"chamada","faz":"sair"}')
Conferir 'saiu da chamada' (Esperar { (Quem) -eq 'ninguem' } 15) (Quem)
'--- o que o launcher disse ao jogo'; Get-Content $respostas | Select-Object -Last 14
Stop-Process -Id $canal.Id, $launcher.Id, $site.Id, $voz.Id -Force -ErrorAction Ignore
"$script:erros erro(s)"; exit [math]::Min($script:erros, 1)

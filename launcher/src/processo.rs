//! O processo do jogo visto de fora: se está aberto, quanto gasta e como terminou.

pub use sistema::{abrir_no_navegador, encerrar, explicar_saida, medir, procurar};

pub struct Medida {
    /// Quando ele abriu, em segundos.
    pub desde: u64,
    pub mb: u64,
    pub cpu_s: u64,
}

#[cfg(target_os = "macos")]
mod sistema {
    use std::os::unix::process::ExitStatusExt;
    use std::process::{Command, ExitStatus};

    use super::Medida;
    use crate::rust;

    pub fn abrir_no_navegador(url: &str) -> Result<(), String> {
        let r = Command::new("/usr/bin/open").arg(url).status().map_err(|e| e.to_string())?;
        if r.success() { Ok(()) } else { Err("Não consegui abrir o navegador.".into()) }
    }

    /// Fechar pelo menu ou pelo Monitor de Atividade é normal; estes sinais são queda.
    pub fn explicar_saida(saida: ExitStatus) -> Option<String> {
        let queda = matches!(saida.signal(), Some(libc::SIGSEGV | libc::SIGABRT | libc::SIGBUS | libc::SIGILL | libc::SIGTRAP | libc::SIGFPE));
        queda.then(|| "O Habbo caiu sozinho. O Mac guardou o motivo no relatório de falhas.".into())
    }

    /// Só o número do processo: a linha de comando do jogo nunca é lida.
    pub fn procurar() -> Option<u32> {
        let r = Command::new("/usr/bin/pgrep").args(["-x", rust::NOME]).output().ok()?;
        String::from_utf8_lossy(&r.stdout).lines().next()?.trim().parse().ok()
    }

    pub fn encerrar(pid: u32) {
        if let Ok(pid) = i32::try_from(pid) {
            // SAFETY: só manda um sinal; se o processo já se foi, não acontece nada.
            unsafe { libc::kill(pid, libc::SIGTERM) };
        }
    }

    /// O mesmo número de memória que o Monitor de Atividade mostra.
    pub fn medir(pid: u32) -> Option<Medida> {
        let pid = i32::try_from(pid).ok()?;
        // SAFETY: as duas estruturas são só números, valem zeradas, e o tamanho passado é o delas.
        unsafe {
            let mut uso: libc::rusage_info_v4 = std::mem::zeroed();
            if libc::proc_pid_rusage(pid, libc::RUSAGE_INFO_V4, (&raw mut uso).cast()) != 0 {
                return None;
            }
            let mut info: libc::proc_bsdinfo = std::mem::zeroed();
            let tamanho = std::mem::size_of::<libc::proc_bsdinfo>() as i32;
            if libc::proc_pidinfo(pid, libc::PROC_PIDTBSDINFO, 0, (&raw mut info).cast(), tamanho) != tamanho {
                return None;
            }
            // No Apple Silicon o relógio do processador conta em pedaços de 125/3 de nanossegundo.
            #[allow(deprecated)]
            let (num, den) = {
                let mut base = libc::mach_timebase_info { numer: 0, denom: 0 };
                libc::mach_timebase_info(&raw mut base);
                (u128::from(base.numer.max(1)), u128::from(base.denom.max(1)))
            };
            let ticks = u128::from(uso.ri_user_time) + u128::from(uso.ri_system_time);
            Some(Medida { desde: info.pbi_start_tvsec, mb: uso.ri_phys_footprint / (1024 * 1024), cpu_s: (ticks * num / den / 1_000_000_000) as u64 })
        }
    }

    #[cfg(test)]
    mod testes {
        use super::*;

        #[test]
        fn so_queda_de_verdade_vira_aviso() {
            let sinal = |n: i32| explicar_saida(ExitStatus::from_raw(n));
            assert!(sinal(libc::SIGSEGV).is_some() && sinal(libc::SIGABRT).is_some());
            assert!(sinal(0).is_none() && sinal(libc::SIGTERM).is_none() && sinal(libc::SIGKILL).is_none());
            assert!(explicar_saida(ExitStatus::from_raw(1 << 8)).is_none());
        }
    }
}

#[cfg(windows)]
mod sistema {
    use std::process::ExitStatus;
    use std::ptr::null;

    use windows_sys::Win32::Foundation::{CloseHandle, FILETIME, HANDLE, INVALID_HANDLE_VALUE};
    use windows_sys::Win32::System::Diagnostics::ToolHelp::{CreateToolhelp32Snapshot, PROCESSENTRY32W, Process32FirstW, Process32NextW, TH32CS_SNAPPROCESS};
    use windows_sys::Win32::System::ProcessStatus::{K32GetProcessMemoryInfo, PROCESS_MEMORY_COUNTERS, PROCESS_MEMORY_COUNTERS_EX};
    use windows_sys::Win32::System::Threading::{GetProcessTimes, OpenProcess, PROCESS_QUERY_LIMITED_INFORMATION, PROCESS_TERMINATE, PROCESS_VM_READ, TerminateProcess};
    use windows_sys::Win32::UI::Shell::ShellExecuteW;
    use windows_sys::Win32::UI::WindowsAndMessaging::SW_SHOWNORMAL;

    use super::Medida;
    use crate::rust;

    /// O Windows conta o tempo em pedaços de 100 ns, desde 1601.
    const POR_SEGUNDO: u64 = 10_000_000;
    const DE_1601_A_1970: u64 = 11_644_473_600;
    /// Acima disto o código de saída é o motivo de uma queda. Fechar com Ctrl+C também cai aqui, e é normal.
    const QUEDA: u32 = 0xC000_0000;
    const CTRL_C: u32 = 0xC000_013A;

    struct Aberto(HANDLE);

    impl Drop for Aberto {
        fn drop(&mut self) {
            // SAFETY: é nosso e só fecha aqui.
            unsafe { CloseHandle(self.0) };
        }
    }

    fn largo(texto: &str) -> Vec<u16> {
        texto.encode_utf16().chain([0]).collect()
    }

    pub fn abrir_no_navegador(url: &str) -> Result<(), String> {
        let (acao, url) = (largo("open"), largo(url));
        // SAFETY: os dois textos terminam em zero e vivem até a volta.
        let r = unsafe { ShellExecuteW(std::ptr::null_mut(), acao.as_ptr(), url.as_ptr(), null(), null(), SW_SHOWNORMAL) };
        if r as isize > 32 { Ok(()) } else { Err("Não consegui abrir o navegador.".into()) }
    }

    pub fn explicar_saida(saida: ExitStatus) -> Option<String> {
        let codigo = saida.code()? as u32;
        (codigo >= QUEDA && codigo != CTRL_C).then(|| format!("O Habbo caiu sozinho (código {codigo:X}). Toque em Jogar para abrir de novo."))
    }

    /// Só o número do processo: a linha de comando do jogo nunca é lida.
    pub fn procurar() -> Option<u32> {
        // SAFETY: a estrutura é só números, vale zerada, e diz o próprio tamanho.
        unsafe {
            let foto = CreateToolhelp32Snapshot(TH32CS_SNAPPROCESS, 0);
            if foto == INVALID_HANDLE_VALUE {
                return None;
            }
            let foto = Aberto(foto);
            let mut um: PROCESSENTRY32W = std::mem::zeroed();
            um.dwSize = size_of::<PROCESSENTRY32W>() as u32;
            let mut ha = Process32FirstW(foto.0, &raw mut um) != 0;
            while ha {
                let nome = um.szExeFile.split(|c| *c == 0).next().unwrap_or_default();
                if String::from_utf16_lossy(nome).eq_ignore_ascii_case(rust::PROGRAMA) {
                    return Some(um.th32ProcessID);
                }
                ha = Process32NextW(foto.0, &raw mut um) != 0;
            }
            None
        }
    }

    pub fn encerrar(pid: u32) {
        // SAFETY: o processo é o do jogo, e quem o abre aqui também o fecha.
        unsafe {
            let jogo = OpenProcess(PROCESS_TERMINATE, 0, pid);
            if !jogo.is_null() {
                TerminateProcess(Aberto(jogo).0, 0);
            }
        }
    }

    fn em_numero(t: FILETIME) -> u64 {
        u64::from(t.dwHighDateTime) << 32 | u64::from(t.dwLowDateTime)
    }

    /// A memória que é só dele, sem o que divide com outros programas.
    pub fn medir(pid: u32) -> Option<Medida> {
        // SAFETY: as estruturas são só números, valem zeradas, e o tamanho passado é o delas.
        unsafe {
            let jogo = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION | PROCESS_VM_READ, 0, pid);
            if jogo.is_null() {
                return None;
            }
            let jogo = Aberto(jogo);
            let [mut abriu, mut fechou, mut sistema, mut dele]: [FILETIME; 4] = std::mem::zeroed();
            if GetProcessTimes(jogo.0, &raw mut abriu, &raw mut fechou, &raw mut sistema, &raw mut dele) == 0 {
                return None;
            }
            let mut memoria: PROCESS_MEMORY_COUNTERS_EX = std::mem::zeroed();
            let tamanho = size_of::<PROCESS_MEMORY_COUNTERS_EX>() as u32;
            if K32GetProcessMemoryInfo(jogo.0, (&raw mut memoria).cast::<PROCESS_MEMORY_COUNTERS>(), tamanho) == 0 {
                return None;
            }
            Some(Medida {
                desde: (em_numero(abriu) / POR_SEGUNDO).saturating_sub(DE_1601_A_1970),
                mb: memoria.PrivateUsage as u64 / (1024 * 1024),
                cpu_s: (em_numero(sistema) + em_numero(dele)) / POR_SEGUNDO,
            })
        }
    }

    #[cfg(test)]
    mod testes {
        use std::os::windows::process::ExitStatusExt;

        use super::*;

        #[test]
        fn so_queda_de_verdade_vira_aviso() {
            let saiu = |n: u32| explicar_saida(ExitStatus::from_raw(n));
            assert!(saiu(0xC000_0005).is_some() && saiu(0xC000_0409).is_some());
            assert!(saiu(0).is_none() && saiu(1).is_none() && saiu(CTRL_C).is_none());
        }
    }
}

#[cfg(test)]
mod testes {
    use std::process::{Command, Stdio};
    use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

    use super::*;

    #[test]
    fn encerra_quem_nao_fecha_sozinho_sem_parecer_queda() {
        let (programa, espera) = if cfg!(windows) { ("ping", &["-n", "30", "127.0.0.1"][..]) } else { ("/bin/sleep", &["30"][..]) };
        let comeco = Instant::now();
        let mut parado = Command::new(programa).args(espera).stdout(Stdio::null()).spawn().expect("abre");
        encerrar(parado.id());
        let saida = parado.wait().expect("termina");
        assert!(comeco.elapsed() < Duration::from_secs(15), "ninguém o encerrou");
        assert!(explicar_saida(saida).is_none());
    }

    #[test]
    fn mede_um_processo_de_verdade() {
        let gasto = (0..30_000_000u64).fold(0u64, |a, b| a.wrapping_mul(31) ^ std::hint::black_box(b));
        assert_ne!(gasto, 1);
        let m = medir(std::process::id()).expect("mede a si mesmo");
        let agora = SystemTime::now().duration_since(UNIX_EPOCH).expect("relógio").as_secs();
        assert!(m.mb >= 1 && m.mb < 2_000, "{} MB", m.mb);
        assert!(m.desde <= agora && agora - m.desde < 600, "começou em {}", m.desde);
        assert!(m.cpu_s < 600, "{} s de processador", m.cpu_s);
        assert!(medir(9_999_999).is_none());
    }
}

//! Download por HTTPS com o WinHTTP do próprio Windows (sem bibliotecas extras).
use keylocker::update;
use std::ptr::{null, null_mut};
use windows_sys::Win32::Networking::WinHttp::*;

fn wide(text: &str) -> Vec<u16> {
    text.encode_utf16().chain([0]).collect()
}

struct Handle(*mut std::ffi::c_void);

impl Drop for Handle {
    fn drop(&mut self) {
        if !self.0.is_null() {
            unsafe { WinHttpCloseHandle(self.0) };
        }
    }
}

fn get(url: &str, limit: usize) -> Result<Vec<u8>, String> {
    let rest = url.strip_prefix("https://").ok_or("endereço sem HTTPS")?;
    let (host, path) = rest.split_once('/').ok_or("endereço inválido")?;
    let (host, path) = (wide(host), wide(&format!("/{path}")));
    unsafe {
        let agent = wide(&format!("KeyLocker/{}", update::VERSION));
        let session = Handle(WinHttpOpen(agent.as_ptr(), 4, null(), null(), 0));
        if session.0.is_null() {
            return Err("sem acesso à internet".into());
        }
        let connect = Handle(WinHttpConnect(session.0, host.as_ptr(), 443, 0));
        let request = Handle(WinHttpOpenRequest(connect.0, wide("GET").as_ptr(), path.as_ptr(), null(),
                                                null(), null_mut(), 0x0080_0000));
        if connect.0.is_null() || request.0.is_null() {
            return Err("não consegui abrir a conexão".into());
        }
        if WinHttpSendRequest(request.0, null(), 0, null(), 0, 0, 0) == 0
            || WinHttpReceiveResponse(request.0, null_mut()) == 0
        {
            return Err("sem resposta do GitHub (internet ou firewall?)".into());
        }
        let (mut status, mut size) = (0u32, 4u32);
        WinHttpQueryHeaders(request.0, 19 | 0x2000_0000, null(), (&raw mut status).cast(), &mut size, null_mut());
        if status != 200 {
            return Err(format!("o GitHub respondeu {status}"));
        }
        let mut data = Vec::new();
        let mut chunk = vec![0u8; 64 * 1024];
        loop {
            let mut got = 0u32;
            if WinHttpReadData(request.0, chunk.as_mut_ptr().cast(), chunk.len() as u32, &mut got) == 0 {
                return Err("a conexão caiu durante o download".into());
            }
            if got == 0 {
                return Ok(data);
            }
            data.extend_from_slice(&chunk[..got as usize]);
            if data.len() > limit {
                return Err("arquivo grande demais".into());
            }
        }
    }
}

/// `Some((versão, endereço))` se há uma versão mais nova publicada.
pub fn latest() -> Result<Option<(String, String)>, String> {
    let body = get(&update::api_url(), 1 << 20)?;
    let json = String::from_utf8_lossy(&body);
    Ok(update::parse_release(&json).filter(|(v, _)| update::newer(update::VERSION, v)))
}

/// Baixa o executável novo para `target`, conferindo endereço e formato.
pub fn download(url: &str, target: &std::path::Path) -> Result<(), String> {
    if !update::trusted(url) {
        return Err("endereço não confiável".into());
    }
    let bytes = get(url, 40 << 20)?;
    if bytes.len() < 500_000 || &bytes[..2] != b"MZ" {
        return Err("o arquivo baixado não é um programa válido".into());
    }
    std::fs::write(target, bytes).map_err(|e| format!("não consegui salvar: {e}"))
}

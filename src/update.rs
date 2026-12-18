//! Regras da atualização automática (sem rede): versões e leitura da resposta do GitHub.

pub const OWNER: &str = "AllfaKlui";
pub const REPO: &str = "KeyLocker";
pub const VERSION: &str = env!("CARGO_PKG_VERSION");

pub fn api_url() -> String {
    format!("https://api.github.com/repos/{OWNER}/{REPO}/releases/latest")
}

/// Só aceita arquivos que o próprio repositório publicou.
pub fn trusted(url: &str) -> bool {
    url.starts_with(&format!("https://github.com/{OWNER}/{REPO}/releases/download/"))
}

fn numbers(v: &str) -> Option<[u32; 3]> {
    let mut it = v.trim().trim_start_matches(['v', 'V']).split('.');
    let mut out = [0; 3];
    for slot in &mut out {
        *slot = it.next()?.split(['-', '+']).next()?.parse().ok()?;
    }
    Some(out)
}

pub fn newer(current: &str, latest: &str) -> bool {
    matches!((numbers(current), numbers(latest)), (Some(c), Some(l)) if l > c)
}

/// Valor de um campo de texto do JSON (`"campo": "valor"`).
fn field<'a>(json: &'a str, key: &str, from: usize) -> Option<(&'a str, usize)> {
    let at = from + json[from..].find(&format!("\"{key}\""))? + key.len() + 2;
    let rest = json[at..].trim_start().strip_prefix(':')?.trim_start().strip_prefix('"')?;
    let end = rest.find('"')?;
    Some((&rest[..end], json.len() - rest.len() + end))
}

/// (versão, endereço do .exe) da última publicação, se tiver um executável confiável.
pub fn parse_release(json: &str) -> Option<(String, String)> {
    let (tag, _) = field(json, "tag_name", 0)?;
    let mut from = 0;
    while let Some((url, end)) = field(json, "browser_download_url", from) {
        if url.to_ascii_lowercase().ends_with(".exe") && trusted(url) {
            return Some((tag.trim_start_matches(['v', 'V']).to_string(), url.to_string()));
        }
        from = end;
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn compares_versions() {
        assert!(newer("0.5.0", "v0.6.0"));
        assert!(newer("0.5.9", "0.5.10"));
        assert!(!newer("0.6.0", "v0.6.0"));
        assert!(!newer("0.6.0", "0.5.9"));
        assert!(!newer("0.6.0", "lixo"));
    }

    #[test]
    fn reads_release() {
        let base = format!("https://github.com/{OWNER}/{REPO}/releases/download/v0.7.0");
        let json = format!(
            r#"{{"tag_name": "v0.7.0", "assets": [
              {{"browser_download_url": "{base}/notas.txt"}},
              {{"browser_download_url": "https://outro.site/virus.exe"}},
              {{"browser_download_url": "{base}/keylocker.exe"}}]}}"#
        );
        assert_eq!(parse_release(&json), Some(("0.7.0".into(), format!("{base}/keylocker.exe"))));
        assert_eq!(parse_release(r#"{"tag_name":"v0.7.0","assets":[]}"#), None);
        assert_eq!(parse_release("nada"), None);
    }
}

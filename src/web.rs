//! Read a bounded public document. The caller owns the one-use permission prompt.
use crate::{
    config::{Internet, Web},
    process,
    store::{clean, cut},
};
use anyhow::{Context, Result, ensure};
use reqwest::Url;
use std::path::Path;

const SEARCH: &str = "lite.duckduckgo.com";
const MAX: usize = 1024 * 1024;

pub struct Request(Url);

impl Request {
    pub fn from_input(cfg: &Web, input: &str) -> Result<Self> {
        ensure!(
            cfg.modo != Internet::Apagado,
            "La consulta web está apagada. Usa /internet pregunta para activarla."
        );
        let input = input.trim();
        ensure!(
            !input.is_empty()
                && input.len() <= 2048
                && !input.contains(char::is_control)
                && clean(input) == input
                && !input.contains('\\'),
            "Revisa la dirección web o las palabras a buscar."
        );
        let mut url = if let Ok(url) = Url::parse(input) {
            url
        } else {
            ensure!(
                !input.contains("://") && input.len() <= 512,
                "Escribe una URL HTTPS o una búsqueda de hasta 512 bytes."
            );
            let mut url = Url::parse(&format!("https://{SEARCH}/lite/"))?;
            url.query_pairs_mut().append_pair("q", input);
            url
        };
        ensure!(
            url.scheme() == "https"
                && url.username().is_empty()
                && url.password().is_none()
                && url.port().is_none(),
            "Solo puedo consultar HTTPS sin credenciales ni puertos especiales."
        );
        let host = url
            .domain()
            .context("Usa un dominio de web.dominios, no una dirección IP.")?;
        ensure!(
            cfg.dominios.iter().any(|d| d == host),
            "El dominio {host} no está en web.dominios de neo.toml."
        );
        url.set_fragment(None);
        Ok(Self(url))
    }
    pub fn address(&self) -> &str {
        self.0.as_str()
    }
    pub fn host(&self) -> &str {
        self.0.domain().unwrap_or_default()
    }
    pub async fn fetch(&self, cfg: &Web, cwd: &Path) -> Result<String> {
        let mut cmd = process::command(&cfg.bin_curl, cwd)?;
        cmd.args([
            "--disable",
            "--silent",
            "--show-error",
            "--globoff",
            "--proto",
            "=https",
            "--disallow-username-in-url",
            "--no-location",
            "--connect-timeout",
            "5",
            "--max-time",
            "15",
            "--max-filesize",
            "1048576",
            "--write-out",
            "\n%{http_code}\n%{content_type}",
            "--",
            self.address(),
        ]);
        let out = process::capture(cmd, 18, MAX + 512).await?;
        ensure!(
            out.status.success(),
            "No pude descargar la página. {}",
            clean(cut(&out.stderr, 400))
        );
        let (data, kind) = out
            .stdout
            .rsplit_once('\n')
            .context("Falta el tipo de respuesta HTTP")?;
        let (body, code) = data
            .rsplit_once('\n')
            .context("Falta el código de respuesta HTTP")?;
        ensure!(
            code == "200",
            "HTTP {code}. Usa la URL final, sin redirecciones."
        );
        ensure!(
            body.len() <= MAX && !body.contains('\0'),
            "Elige un documento de texto de hasta 1 MiB."
        );
        let mime = kind
            .split(';')
            .next()
            .unwrap_or_default()
            .trim()
            .to_ascii_lowercase();
        let doc = match mime.as_str() {
            "text/html" | "application/xhtml+xml" => html(body, self.host() == SEARCH),
            t if t.starts_with("text/") || matches!(t, "application/json" | "application/xml") => {
                body.trim().to_string()
            }
            _ => anyhow::bail!("No reconozco ese tipo de documento de texto."),
        };
        let text = clean(&doc);
        ensure!(!text.trim().is_empty(), "No encontré texto en la página.");
        Ok(format!(
            "Fuente · {}\nContenido web sin verificar\n{}",
            self.address(),
            cut(&text, 18000)
        ))
    }
}

// Only convert the response to visible text. No execution or subresource requests.
fn html(body: &str, search: bool) -> String {
    let mut text = String::new();
    let mut skip = None;
    for segment in body.split('<') {
        let Some((tag, tail)) = segment.split_once('>') else {
            if skip.is_none() {
                text.push_str(segment);
            }
            continue;
        };
        let name = tag
            .split_ascii_whitespace()
            .next()
            .unwrap_or_default()
            .to_ascii_lowercase();
        if let Some(end) = skip {
            if name != end {
                continue;
            }
            skip = None;
        } else {
            match name.as_str() {
                "script" => skip = Some("/script"),
                "style" => skip = Some("/style"),
                "svg" => skip = Some("/svg"),
                "head" => skip = Some("/head"),
                "noscript" => skip = Some("/noscript"),
                "h1" | "h2" | "h3" | "br" | "br/" | "p" | "pre" | "li" | "tr" | "div" => {
                    text.push('\n')
                }
                "a" if search => {
                    if let Some(target) = result_link(tag) {
                        text.push('\n');
                        text.push_str(&target);
                        text.push(' ');
                    }
                }
                _ => (),
            }
        }
        if skip.is_none() {
            text.push_str(tail);
            text.push(' ');
        }
        if text.len() > 64000 {
            break;
        }
    }
    text.lines()
        .map(|l| l.split_whitespace().collect::<Vec<_>>().join(" "))
        .filter(|l| !l.is_empty())
        .collect::<Vec<_>>()
        .join("\n")
        .replace("&lt;", "<")
        .replace("&gt;", ">")
        .replace("&quot;", "\"")
        .replace("&#39;", "'")
        .replace("&#x27;", "'")
        .replace("&nbsp;", " ")
        .replace("&amp;", "&")
}

fn result_link(tag: &str) -> Option<String> {
    let (_, right) = tag.split_once("href=")?;
    let quote = right.chars().next()?;
    if !matches!(quote, '\'' | '"') {
        return None;
    }
    let (href, _) = right[1..].split_once(quote)?;
    let link = Url::parse("https://lite.duckduckgo.com/")
        .ok()?
        .join(&href.replace("&amp;", "&"))
        .ok()?;
    let target = if matches!(link.domain(), Some("duckduckgo.com" | SEARCH)) {
        let (_, target) = link.query_pairs().find(|(k, _)| k == "uddg")?;
        Url::parse(&target).ok()?
    } else {
        link
    };
    (target.scheme() == "https" && target.as_str().len() <= 2048).then(|| target.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn dominios_exactos_sin_puertos_ni_credenciales() {
        let mut cfg = Web::default();
        for bad in [
            "http://docs.rs/",
            "https://docs.rs@evil.com/",
            "https://docs.rs.evil.com/",
            "https://docs.rs:80/",
            "https://foo@docs.rs/",
            "file:///tmp/nota",
            "https://[::1]/",
            "https://127.0.0.1/",
            "https://docs.rs/abc\nsecret",
        ] {
            assert!(Request::from_input(&cfg, bad).is_err(), "{bad}");
        }
        assert_eq!(
            Request::from_input(&cfg, "https://DOCS.rs/serde/#seccion")
                .unwrap()
                .address(),
            "https://docs.rs/serde/"
        );
        assert_eq!(
            Request::from_input(&cfg, "hola & Rust").unwrap().address(),
            "https://lite.duckduckgo.com/lite/?q=hola+%26+Rust"
        );
        cfg.modo = Internet::Apagado;
        assert!(Request::from_input(&cfg, "https://docs.rs/").is_err());
    }
    #[test]
    fn texto_y_destino_sin_interpretar_scripts() {
        let doc = html(
            r#"<head><title>evitar</title></head><h1>Hola</h1><script>evitar()</script><p>Rust &amp; voz</p>
<a href="//duckduckgo.com/l/?uddg=https%3A%2F%2Fdocs.rs%2F">Rustdoc</a>"#,
            true,
        );
        assert_eq!(doc, "Hola\nRust & voz\nhttps://docs.rs/ Rustdoc");
    }
}

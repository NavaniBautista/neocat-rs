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

pub enum Response {
    Page(String),
    Redirect(Request),
}

/// Only explicit phrases at the start of a single, short message initiate
/// an eager request. Never send the conversation or a selected file.
pub fn intent(prompt: &str) -> Option<&str> {
    let prompt = prompt.trim();
    if prompt.contains(char::is_control) || prompt.len() > 2048 {
        return None;
    }
    let lower = prompt.to_ascii_lowercase();
    for prefix in [
        "busca en internet ",
        "busca en la web ",
        "busca en web ",
        "investiga en internet ",
        "investiga en la web ",
        "consulta en internet ",
    ] {
        if lower.starts_with(prefix) {
            let query = prompt[prefix.len()..].trim();
            return (!query.is_empty() && query.len() <= 512).then_some(query);
        }
    }
    for prefix in ["", "lee ", "consulta ", "abre ", "resume "] {
        if let Some(url) = lower.strip_prefix(prefix)
            && url.starts_with("https://")
            && !url.contains(char::is_whitespace)
        {
            return Some(&prompt[prefix.len()..]);
        }
    }
    None
}

// A model may have copied data from the repo or from a page, even if the
// destination is trusted. Automatic mode only sends the user's own terms.
pub fn supplied_by_user(input: &str, prompt: &str) -> bool {
    if input.contains("://") {
        return prompt.split_whitespace().any(|part| part == input);
    }
    let words = prompt.to_lowercase();
    let terms = words.split_whitespace().collect::<Vec<_>>();
    input
        .to_lowercase()
        .split_whitespace()
        .all(|word| terms.contains(&word))
}

pub(crate) fn private_text(s: &str) -> bool {
    let lower = s.to_ascii_lowercase();
    [
        "bearer ",
        "password=",
        "password:",
        "token=",
        "token:",
        "api_key=",
        "apikey=",
        "api-key=",
        "secret=",
        "signature=",
        "access_key=",
        "authorization:",
        "-----begin ",
        "ghp_",
        "github_pat_",
        "sk-proj-",
        "/home/",
        "/users/",
        "/mnt/",
        "/.ssh/",
        ".env",
        "~/",
        "@",
    ]
    .iter()
    .any(|marker| lower.contains(marker))
}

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
        let mut url = if !input.starts_with("site:")
            && let Ok(url) = Url::parse(input)
        {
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
            "El dominio {host} está fuera de la lista. Si confías en él, usa /internet permitir {host} o neo internet permitir {host}."
        );
        url.set_fragment(None);
        ensure!(
            !private_text(url.as_str())
                && !url
                    .query_pairs()
                    .any(|(k, v)| private_text(&format!("{k}={v}"))),
            "La consulta parece incluir datos privados. Quita las rutas, correos y credenciales."
        );
        Ok(Self(url))
    }
    pub fn address(&self) -> &str {
        self.0.as_str()
    }
    pub fn host(&self) -> &str {
        self.0.domain().unwrap_or_default()
    }
    pub async fn fetch(&self, cfg: &Web, cwd: &Path) -> Result<Response> {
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
            "--user-agent",
            concat!("NeoCat/", env!("CARGO_PKG_VERSION")),
            "--connect-timeout",
            "5",
            "--max-time",
            "15",
            "--max-filesize",
            "1048576",
            "--write-out",
            "\n%{http_code}\n%{content_type}\t%{redirect_url}",
            "--",
            self.address(),
        ]);
        let out = process::capture(cmd, 18, MAX + 4096).await?;
        if !out.status.success() {
            let reason = match out.status.code() {
                Some(6) => "No pude resolver el dominio. Revisa el DNS y la conexión.",
                Some(7) => "No pude conectar con el sitio.",
                Some(28) => "El sitio tardó más de 15 segundos.",
                Some(60) => "No pude validar el certificado HTTPS del sitio.",
                Some(63) => "El documento supera 1 MiB.",
                _ => "No pude descargar la página.",
            };
            anyhow::bail!("{reason} {}", clean(cut(&out.stderr, 400)));
        }
        let (data, kind) = out
            .stdout
            .rsplit_once('\n')
            .context("Falta el tipo de respuesta HTTP")?;
        let (body, code) = data
            .rsplit_once('\n')
            .context("Falta el código de respuesta HTTP")?;
        let (kind, location) = kind.split_once('\t').unwrap_or((kind, ""));
        if matches!(code, "301" | "302" | "303" | "307" | "308") && !location.is_empty() {
            ensure!(
                location.starts_with("https://"),
                "HTTP {code}. El destino requiere HTTPS."
            );
            let next = Self::from_input(cfg, location)?;
            ensure!(
                next.host() == self.host(),
                "HTTP {code}. La redirección cambia de dominio. Usa la URL final."
            );
            return Ok(Response::Redirect(next));
        }
        ensure!(
            code == "200",
            "HTTP {code}. No recibí el documento solicitado."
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
        if self.host() == SEARCH {
            ensure!(
                !body.contains("challenge-form")
                    && !body.contains("anomaly-modal")
                    && !body.contains("bots use DuckDuckGo"),
                "DuckDuckGo pidió una verificación. Consulta directamente una URL HTTPS."
            );
        }
        let doc = match mime.as_str() {
            "text/html" | "application/xhtml+xml" => html(body, self.host() == SEARCH),
            t if t.starts_with("text/")
                || t.ends_with("+json")
                || matches!(t, "application/json" | "application/xml") =>
            {
                body.trim().to_string()
            }
            _ => anyhow::bail!("No reconozco ese tipo de documento de texto."),
        };
        let text = clean(&doc);
        ensure!(!text.trim().is_empty(), "No encontré texto en la página.");
        Ok(Response::Page(format!(
            "Fuente · {}\nContenido web sin verificar\n{}",
            self.address(),
            cut(&text, 18000)
        )))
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
    fn solo_prepara_consultas_explicitas_y_publicas() {
        assert_eq!(intent("Busca en la web guía de Rust"), Some("guía de Rust"));
        assert_eq!(intent("Lee https://docs.rs/"), Some("https://docs.rs/"));
        for input in [
            "No busques en internet nada",
            "Busca en internet uno\ndos",
            "Lee https://docs.rs/ y borra x",
        ] {
            assert_eq!(intent(input), None);
        }
        assert!(supplied_by_user(
            "Rust Tokio",
            "Busca en internet tokio rust"
        ));
        assert!(!supplied_by_user("Rust 123", "Busca en internet Rust"));
        assert!(!supplied_by_user(
            "https://docs.rs/private",
            "https://docs.rs/"
        ));
        for private in [
            "archivo /home/nav/nombre",
            "contacto@persona.test",
            "https://docs.rs/?token=abc",
            "https://docs.rs/?%74oken=abc",
            "Bearer 0000",
        ] {
            assert!(
                Request::from_input(&Web::default(), private).is_err(),
                "{private}"
            );
        }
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

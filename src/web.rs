//! Read a bounded public document. The caller applies the folder's web policy.
use crate::{
    config::{Internet, Web},
    process,
    store::{clean, cut},
};
use anyhow::{Context, Result, ensure};
use reqwest::Url;
use std::path::Path;

const SEARCH: &str = "lite.duckduckgo.com";
const REPOSITORIES: &str = "https://api.github.com/search/repositories";
const MAX: usize = 1024 * 1024;

pub struct Request(Url);

pub enum Response {
    Page(String),
    Redirect(Request),
    GitHubLimit(Option<u64>),
}

fn github_wait(remaining: &str, after: &str, reset: &str, now: u64) -> Option<u64> {
    let delay = if after.is_empty() {
        None
    } else {
        Some(after.parse::<u64>().ok()?.max(1))
    };
    if remaining == "0" {
        let until = reset
            .parse::<u64>()
            .ok()?
            .saturating_sub(now)
            .saturating_add(1);
        Some(until.max(delay.unwrap_or_default()))
    } else {
        delay
    }
}

/// Only explicit phrases at the start of a single, short message initiate
/// an eager request. Never send the conversation or a selected file.
pub fn intent(prompt: &str) -> Option<String> {
    let prompt = prompt.trim();
    if prompt.contains(char::is_control) || prompt.len() > 2048 {
        return None;
    }
    let lower = prompt.to_ascii_lowercase();
    if lower.starts_with("busca en github ") {
        let query = prompt["busca en github ".len()..].trim();
        return (!query.is_empty() && query.len() <= 256).then(|| format!("github: {query}"));
    }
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
            return (!query.is_empty() && query.len() <= 512).then(|| query.to_owned());
        }
    }
    for prefix in ["", "lee ", "consulta ", "abre ", "resume "] {
        if let Some(url) = lower.strip_prefix(prefix)
            && url.starts_with("https://")
            && !url.contains(char::is_whitespace)
        {
            return Some(prompt[prefix.len()..].to_owned());
        }
    }
    None
}

/// Only the explicitly selected direct mode recognizes these extra forms.
/// Do not turn an ordinary mention of "internet" into a network request.
pub(crate) fn direct_intent(prompt: &str) -> Option<String> {
    if let Some(input) = intent(prompt) {
        return Some(input);
    }
    let prompt = prompt.trim();
    if prompt.contains(char::is_control) || prompt.len() > 2048 {
        return None;
    }
    let lower = prompt.to_ascii_lowercase();
    for verb in ["busca ", "buscar ", "búscame ", "buscame ", "investiga "] {
        let Some(rest) = lower.strip_prefix(verb) else {
            continue;
        };
        for place in ["en internet", "en la web", "en web", "en inernet"] {
            let terms = if let Some(after) = rest.strip_prefix(place)
                && after.starts_with([' ', ':'])
            {
                &prompt[verb.len() + place.len() + 1..]
            } else if let Some(before) = rest.strip_suffix(place)
                && before.ends_with(' ')
            {
                &prompt[verb.len()..prompt.len() - place.len()]
            } else {
                continue;
            };
            let terms = terms.trim();
            return (!terms.is_empty() && terms.len() <= 512).then(|| terms.to_owned());
        }
    }
    None
}

// Automatic mode asks about additions to the user's terms. A model may
// have copied data from the repo or a page, even for a trusted destination.
pub fn supplied_by_user(input: &str, prompt: &str) -> bool {
    if intent(prompt).as_deref() == Some(input) {
        return true;
    }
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
        "passwd=",
        "pwd=",
        "clave=",
        "token=",
        "token:",
        "api_key=",
        "apikey=",
        "api-key=",
        "?key=",
        "&key=",
        "cookie=",
        "sessionid=",
        "secret=",
        "signature=",
        "access_key=",
        "authorization:",
        "-----begin ",
        "ghp_",
        "gho_",
        "ghs_",
        "ghu_",
        "ghr_",
        "github_pat_",
        "sk-proj-",
        "/home/",
        "/users/",
        "/mnt/",
        "/etc/",
        "/root/",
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
        let mut url = if input.to_ascii_lowercase().starts_with("github:") {
            let query = input["github:".len()..].trim();
            ensure!(
                !query.is_empty() && query.len() <= 256 && !query.contains("://"),
                "Escribe las palabras para buscar repositorios, por ejemplo github: tokio rust."
            );
            let mut url = Url::parse(REPOSITORIES)?;
            url.query_pairs_mut()
                .append_pair("q", query)
                .append_pair("per_page", "5");
            url
        } else if !input.starts_with("site:")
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
        let decoded = percent_encoding::percent_decode_str(url.as_str())
            .decode_utf8()
            .context("La dirección web contiene caracteres inválidos.")?;
        ensure!(
            !private_text(url.as_str())
                && !private_text(&decoded)
                && !decoded.contains(char::is_control)
                && !decoded.contains('\\')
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
        let github = self.host() == "api.github.com";
        let metadata = if github {
            "\n%{http_code}\n%{content_type}\t%{redirect_url}\t%header{x-ratelimit-remaining}\t%header{retry-after}\t%header{x-ratelimit-reset}"
        } else {
            "\n%{http_code}\n%{content_type}\t%{redirect_url}"
        };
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
            metadata,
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
        let mut metadata = kind.split('\t');
        let kind = metadata.next().unwrap_or_default();
        let location = metadata.next().unwrap_or_default();
        if github && matches!(code, "403" | "429") {
            let remaining = metadata.next().unwrap_or_default();
            let after = metadata.next().unwrap_or_default();
            let reset = metadata.next().unwrap_or_default();
            if code == "429"
                || remaining == "0"
                || !after.is_empty()
                || body.to_ascii_lowercase().contains("rate limit")
            {
                return Ok(Response::GitHubLimit(github_wait(
                    remaining,
                    after,
                    reset,
                    crate::store::seconds(),
                )));
            }
            anyhow::bail!("GitHub denegó el acceso (HTTP 403). Revisa que el recurso sea público.");
        }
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
        if self.host() == SEARCH
            && (matches!(code, "202" | "403" | "429")
                || body.contains("challenge-form")
                || body.contains("anomaly-modal")
                || body.contains("bots use DuckDuckGo"))
        {
            anyhow::bail!(
                "DuckDuckGo no aceptó la búsqueda (HTTP {code}). Prueba una URL HTTPS o busca repositorios con /web github: y las palabras clave."
            );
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
        let doc = match mime.as_str() {
            "text/html" | "application/xhtml+xml" => html(body, self.host() == SEARCH),
            "application/json"
                if self.host() == "api.github.com" && self.0.path() == "/search/repositories" =>
            {
                repositories(body)?
            }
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

fn repositories(body: &str) -> Result<String> {
    let data: serde_json::Value = serde_json::from_str(body)?;
    let items = data["items"]
        .as_array()
        .context("Faltan los resultados de GitHub")?;
    if items.is_empty() {
        return Ok("GitHub no encontró repositorios con esas palabras.".into());
    }
    let mut result = Vec::new();
    for item in items.iter().take(5) {
        let Some(link) = item["html_url"]
            .as_str()
            .filter(|u| u.starts_with("https://github.com/"))
        else {
            continue;
        };
        let description = item["description"].as_str().unwrap_or_default();
        result.push(format!("{link}\n{}", cut(description, 500)));
    }
    ensure!(
        !result.is_empty(),
        "GitHub no devolvió enlaces a repositorios."
    );
    Ok(result.join("\n\n"))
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
    fn respeta_la_espera_indicada_por_github() {
        assert_eq!(github_wait("0", "", "130", 100), Some(31));
        assert_eq!(github_wait("0", "45", "130", 100), Some(45));
        assert_eq!(github_wait("0", "12", "130", 100), Some(31));
        assert_eq!(github_wait("1", "7", "", 100), Some(7));
        assert_eq!(github_wait("0", "", "invalid", 100), None);
        assert_eq!(github_wait("", "", "", 100), None);
    }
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
    fn la_web_directa_reconoce_peticiones_y_no_menciones_o_negaciones() {
        for text in [
            "Busca en internet música clásica",
            "Búscame música clásica en internet",
            "Buscar en internet: música clásica",
            "Busca en inernet música clásica",
            "Investiga en la web música clásica",
        ] {
            assert_eq!(direct_intent(text).as_deref(), Some("música clásica"));
        }
        for text in [
            "Cuando busco en internet me pide permiso",
            "Busca en internet",
            "No busques en internet música clásica",
            "Busca algo en internet y pega mi archivo",
            "Busca en inernet uno\ndos",
            "Busca en internetprivada algo",
            "/revisar Busca en internet Rust",
            "Busca en el proyecto",
        ] {
            assert_eq!(direct_intent(text), None, "{text}");
        }
        assert!(direct_intent(&format!("Busca {} en internet", "á".repeat(257))).is_none());
        assert_eq!(intent("Búscame música clásica en internet"), None);
    }

    #[test]
    fn solo_prepara_consultas_explicitas_y_publicas() {
        assert_eq!(
            intent("Busca en la web guía de Rust").as_deref(),
            Some("guía de Rust")
        );
        assert_eq!(
            intent("Lee https://docs.rs/").as_deref(),
            Some("https://docs.rs/")
        );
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
            "https://docs.rs/?%6bey=abc",
            "https://docs.rs/%2Fhome%2Fnav",
            "https://docs.rs/a%40b.example",
            "https://docs.rs/x%5cusers%5cneo",
            "https://docs.rs/home%0d%0a",
            "github: gho_12345",
            "github: /etc/passwd",
            "Bearer 0000",
        ] {
            assert!(
                Request::from_input(&Web::default(), private).is_err(),
                "{private}"
            );
        }
    }
    #[test]
    fn busqueda_de_repositorios_solo_envia_los_terminos_solicitados() {
        let prompt = "Busca en GitHub engram language:Go";
        let terms = intent(prompt).unwrap();
        assert_eq!(terms, "github: engram language:Go");
        assert!(supplied_by_user(&terms, prompt));
        assert!(!supplied_by_user("github: dato", prompt));
        let request = Request::from_input(&Web::default(), &terms).unwrap();
        assert_eq!(
            request.address(),
            "https://api.github.com/search/repositories?q=engram+language%3AGo&per_page=5"
        );
        let reply = repositories(
            r#"{"items":[
            {"html_url":"https://github.com/ejemplo/uno","description":"Hola"},
            {"html_url":"https://github.com.falso.example/ejemplo/dos","description":"Falso"}
        ]}"#,
        )
        .unwrap();
        assert_eq!(reply, "https://github.com/ejemplo/uno\nHola");
        assert!(repositories("{}").is_err());
        assert!(Request::from_input(&Web::default(), "github:").is_err());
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

//! Size a copy of the conversation. Never edit the journal or mix histories
//! belonging to different providers. Only the user's current request is pinned.
use super::{Config, Motor, PromptFile, Value, capture, chatml, cut, expand, json, llama_command};
use crate::store::Journal;
use anyhow::{Context, Result, ensure};
use std::path::Path;

pub const MAX_REQUEST_BYTES: usize = 512 * 1024;
const TEMPLATE_MARGIN: u32 = 1024;
const CLOUD_TURNS: usize = 6;

fn input_budget(cfg: &Config) -> usize {
    let m = &cfg.modelo;
    m.window()
        .saturating_sub(m.output_limit() + TEMPLATE_MARGIN) as usize
}

pub fn context_report(cfg: &Config, journal: &Journal) -> String {
    let m = &cfg.modelo;
    let remote = m.motor.remote();
    let name = if remote {
        cfg.model_name()
    } else {
        m.display_name()
    };
    let turns = journal
        .history
        .iter()
        .filter(|t| t.remote == remote)
        .count();
    if let Some(reason) = m.blocked() {
        return format!(
            "Modelo · {name}\n{reason}\n\nTurnos guardados en esta conversación · {turns}"
        );
    }
    let history = if remote {
        format!(
            "Se muestran para autorización hasta {CLOUD_TURNS} turnos remotos recientes. La memoria local queda aparte."
        )
    } else {
        "Neo incluye los turnos recientes que caben completos y guarda el historial por carpeta."
            .into()
    };
    let mut report = format!(
        "Modelo · {}\nContexto configurado · {} tokens\nEntrada máxima · {} tokens\nRespuesta máxima · {} tokens\nMargen de formato · {TEMPLATE_MARGIN} tokens\nAcciones por turno · {}\nTurnos guardados en esta conversación · {turns}",
        name,
        m.window(),
        input_budget(cfg),
        m.output_limit(),
        m.step_limit()
    );
    if !remote {
        report.push_str(if m.pensar {
            "\nRazonamiento · máximo"
        } else {
            "\nRazonamiento · rápido"
        });
    }
    if matches!(m.motor, Motor::Auto | Motor::Gguf) {
        let memory = if m.ahorrar_memoria || m.cpu_only() || m.hybrid() {
            "activo"
        } else {
            "apagado"
        };
        let threads = match m.gguf_threads() {
            1 => "1 hilo".to_owned(),
            n => format!("hasta {n} hilos"),
        };
        report.push_str(&format!(
            "\nGGUF local · ahorro de memoria {memory} · {threads} de CPU"
        ));
    }
    report.push_str(&format!(
        "\n\nLa entrada incluye instrucciones, conversación y herramientas. {history}"
    ));
    if m.hybrid() {
        report.push_str("\nGPU + RAM · Auto busca CUDA al enviar. Si no la detecta, usa CPU con hasta 8192 tokens y dos hilos. Sin servidor ni nube.");
    } else if m.cpu_only() {
        report.push_str("\nModo CPU · GGUF directo sin GPU ni servidor. Los pesos completos pueden ocupar mucha RAM.");
    } else if m.motor == Motor::Auto {
        report.push_str(
            "\nNeo intenta conectarse al servidor local. Si no hay conexión, abre el GGUF.",
        );
    }
    if !m.cpu_only() && !m.hybrid() && m.motor != Motor::Gguf {
        report.push_str("\nEl servidor aplica sus propios límites.");
    }
    report
}

pub(crate) fn add_history(cfg: &Config, journal: &Journal, out: &mut Vec<Value>) {
    let remote = cfg.modelo.motor.remote();
    // Bound the working set before allocating any strings. Actual packing
    // happens after adding user input, memory, tool schemas and web results.
    let mut remaining = cfg.modelo.window() as usize * 8;
    let mut turns = Vec::new();
    for turn in journal.history.iter().rev().filter(|t| t.remote == remote) {
        if remote {
            if turns.len() == CLOUD_TURNS {
                break;
            }
            // Enlarging the local context must not increase disclosure.
            turns.push((cut(&turn.user, 1500), cut(&turn.reply, 1800)));
        } else {
            let size = turn.user.len() + turn.reply.len() + 64;
            if size > remaining {
                break;
            }
            remaining -= size;
            turns.push((turn.user.as_str(), turn.reply.as_str()));
        }
    }
    for (user, reply) in turns.into_iter().rev() {
        out.push(json!({"role":"user", "content":user}));
        out.push(json!({"role":"assistant", "content":reply}));
    }
}

async fn count_tokens(cfg: &Config, state: &Path, input: &str) -> Result<usize> {
    let model = &cfg.modelo;
    if !model.motor.remote()
        && let Some(program) = &model.tokenizador
        && expand(&model.pesos).is_file()
    {
        // Use the configured local vocabulary. Passing a private file keeps
        // conversation text out of process listings even on a long prompt.
        let mut cmd = llama_command(model, program, state, true)?;
        let input = PromptFile::new(state, input)?;
        cmd.args([
            "--offline",
            "--log-disable",
            "--no-escape",
            "--ids",
            "--show-count",
            "-m",
        ])
        .arg(expand(&model.pesos))
        .arg("-f")
        .arg(&input.0);
        let result = capture(cmd, 30, 16 * 1024 * 1024).await?;
        ensure!(
            result.status.success(),
            "No pude contar los tokens con modelo.tokenizador."
        );
        return result
            .stdout
            .lines()
            .rev()
            .find_map(|s| {
                s.strip_prefix("Total number of tokens: ")?
                    .trim()
                    .parse::<usize>()
                    .ok()
            })
            .filter(|n| *n > 0)
            .context("El tokenizador local no informó el total de tokens.");
    }
    // A different server may use a different vocabulary. Use a conservative
    // estimate for prose/code and count non-ASCII characters separately.
    let ascii = input.bytes().filter(u8::is_ascii).count();
    Ok(ascii.div_ceil(3) + input.len() - ascii)
}

fn input_text(cfg: &Config, messages: &[Value], tools: &[Value]) -> Result<String> {
    let motor = cfg.modelo.modo_local.route(cfg.modelo.motor)?;
    if matches!(motor, Motor::Nvidia | Motor::Servidor) {
        return Ok(serde_json::to_string(&(messages, tools))?);
    }
    let mut text = chatml(messages, tools, cfg.modelo.pensar);
    if motor == Motor::Auto && !tools.is_empty() {
        // Auto may go to the server or fall back to the standalone model.
        // Allow for the server's JSON tool schema in addition to ChatML.
        text.push_str(&serde_json::to_string(tools)?);
    }
    Ok(text)
}

/// Keep whole exchanges in order. Do not drop an assistant tool call and
/// leave its result orphaned. After history is exhausted, shorten old tool
/// output while preserving the call, the most recent result and any errors.
fn shrink(messages: &mut Vec<Value>, excess_bytes: usize) -> bool {
    let current = messages
        .iter()
        .rposition(|m| m["role"] == "user")
        .unwrap_or(0);
    if current > 1 {
        let mut removed = 0;
        let mut end = 1;
        while end + 1 < current && removed < excess_bytes {
            removed += messages[end..end + 2]
                .iter()
                .map(|m| m["content"].as_str().map_or(0, str::len) + 32)
                .sum::<usize>();
            end += 2;
        }
        if end > 1 {
            messages.drain(1..end);
            return true;
        }
    }
    // A server can group several calls in one assistant message. Earlier
    // results in the same group can be abbreviated without losing any IDs.
    let Some(last) = messages.iter().rposition(|m| m["role"] == "tool") else {
        return false;
    };
    if last <= current + 1 {
        return false;
    }
    let mut saved = 0;
    for msg in &mut messages[current + 1..last] {
        if msg["role"] != "tool" {
            continue;
        }
        let Some(s) = msg["content"]
            .as_str()
            .filter(|s| s.len() > 1024 && !s.starts_with("Error de herramienta:"))
        else {
            continue;
        };
        let short = format!(
            "{}\n[… resultado anterior abreviado …]\n{}",
            cut(s, 384),
            &s[s.ceil_char_boundary(s.len() - 384)..]
        );
        saved += s.len() - short.len();
        msg["content"] = Value::String(short);
        if saved >= excess_bytes {
            break;
        }
    }
    saved > 0
}

pub(crate) async fn fit_context(
    cfg: &Config,
    state: &Path,
    messages: &mut Vec<Value>,
    tools: &[Value],
) -> Result<bool> {
    let limit = input_budget(cfg);
    let mut changed = false;
    loop {
        let input = input_text(cfg, messages, tools)?;
        // Byte-fallback tokenizers need at most one token per input byte.
        // Most turns therefore never require a second process.
        if input.len() <= limit {
            break;
        }
        let tokens = count_tokens(cfg, state, &input).await?;
        if tokens <= limit {
            break;
        }
        let excess = (tokens - limit)
            .saturating_mul(input.len())
            .div_ceil(tokens);
        ensure!(
            shrink(messages, excess),
            "La petición actual y las herramientas necesitan unos {tokens} tokens. Quedan {limit} para la entrada. Reduce la petición o ajusta modelo.max_tokens."
        );
        changed = true;
    }
    Ok(changed)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::store::Turn;

    fn turn(label: &str, remote: bool) -> Turn {
        Turn {
            user: format!("{label} {}", "ñ".repeat(1000)),
            reply: format!("{} {label}", "x".repeat(2000)),
            time: 0,
            activity: Vec::new(),
            remote,
        }
    }

    #[cfg(target_os = "linux")]
    #[tokio::test]
    #[ignore = "Usa el vocabulario de Qwen3.6 y llama-tokenize locales, sin generar texto"]
    async fn limite_exacto_con_el_tokenizador_de_qwen() {
        let mut cfg = Config::default();
        cfg.modelo.motor = Motor::Gguf;
        cfg.modelo.contexto = 131072;
        cfg.modelo.max_tokens = 32768;
        cfg.modelo.tokenizador = Some(cfg.modelo.binario.with_file_name("llama-tokenize"));
        assert!(expand(&cfg.modelo.pesos).is_file());
        let dir = std::env::temp_dir().join(format!("neo-tokens-{}", crate::store::unique()));
        crate::store::private_dir(&dir).unwrap();

        let mut messages = vec![json!({"role":"system", "content":"Instrucciones"})];
        for i in 0..90 {
            messages.push(json!({"role":"user", "content":format!("Pregunta {i}")}));
            messages.push(json!({"role":"assistant", "content":format!("Respuesta {i}")}));
        }
        messages.push(json!({"role":"user", "content":"Petición actual"}));
        let text = input_text(&cfg, &messages, &[]).unwrap();
        let base = count_tokens(&cfg, &dir, &text).await.unwrap();
        let limit = input_budget(&cfg);
        let prompt = format!("Petición actual{}", " dato".repeat(limit - base));
        messages.last_mut().unwrap()["content"] = json!(prompt);
        let text = input_text(&cfg, &messages, &[]).unwrap();
        assert_eq!(count_tokens(&cfg, &dir, &text).await.unwrap(), 97280);
        assert!(!fit_context(&cfg, &dir, &mut messages, &[]).await.unwrap());

        messages.last_mut().unwrap()["content"] = json!(format!("{prompt} dato"));
        let original = messages.clone();
        let text = input_text(&cfg, &messages, &[]).unwrap();
        assert_eq!(count_tokens(&cfg, &dir, &text).await.unwrap(), 97281);
        assert!(fit_context(&cfg, &dir, &mut messages, &[]).await.unwrap());
        assert_eq!(messages[0], original[0]);
        assert_eq!(messages[1..], original[3..]);
        std::fs::remove_dir(dir).unwrap();
    }

    #[test]
    fn conserva_turnos_locales_completos_y_limita_lo_que_sale_a_la_nube() {
        let mut cfg = Config::default();
        cfg.modelo.contexto = 131072;
        let mut j = Journal::default();
        for i in 1..=20 {
            j.history.push(turn(&format!("WSL-{i}"), false));
            j.history.push(turn(&format!("NUBE-{i}"), true));
        }
        let mut local = Vec::new();
        add_history(&cfg, &j, &mut local);
        assert_eq!(local.len(), 40);
        assert_eq!(local[0]["content"], j.history[0].user);
        assert_eq!(local[39]["content"], j.history[38].reply);
        assert!(!serde_json::to_string(&local).unwrap().contains("NUBE"));
        cfg.modelo.motor = Motor::Nvidia;
        let mut remote = Vec::new();
        add_history(&cfg, &j, &mut remote);
        assert_eq!(remote.len(), 12);
        assert!(
            remote[0]["content"]
                .as_str()
                .unwrap()
                .starts_with("NUBE-15 ")
        );
        assert!(
            remote
                .iter()
                .all(|m| m["content"].as_str().unwrap().len() <= 1800)
        );
        assert!(!serde_json::to_string(&remote).unwrap().contains("WSL"));
        assert!(context_report(&cfg, &j).contains("20\n"));
    }

    #[tokio::test]
    async fn ajustar_conserva_instrucciones_pregunta_y_ultimo_intercambio() {
        let mut cfg = Config::default();
        cfg.modelo.contexto = 8192;
        cfg.modelo.max_tokens = 2048;
        let mut messages = vec![
            json!({"role":"system","content":"Instrucciones"}),
            json!({"role":"user","content":"Inicio"}),
            json!({"role":"assistant","content":"x".repeat(30000)}),
            json!({"role":"user","content":"Penúltima"}),
            json!({"role":"assistant","content":"Completa"}),
            json!({"role":"user","content":"Tarea actual"}),
            json!({"role":"assistant","tool_calls":[{"id":"a","function":{"name":"leer","arguments":"{}"}}]}),
            json!({"role":"tool","tool_call_id":"a","content":"Resultado"}),
        ];
        let old = messages.clone();
        let dir = Path::new(".");
        assert!(fit_context(&cfg, dir, &mut messages, &[]).await.unwrap());
        assert_eq!(messages[0], old[0]);
        assert_eq!(messages[1..], old[3..]);
        assert!(!fit_context(&cfg, dir, &mut messages, &[]).await.unwrap());
        messages[3]["content"] = json!("á".repeat(12000));
        assert!(fit_context(&cfg, dir, &mut messages, &[]).await.is_err());
        assert_eq!(messages[1]["content"], "á".repeat(12000));
    }

    #[tokio::test]
    async fn resultados_paralelos_conservan_identificadores_error_y_ultimo_resultado() {
        let mut cfg = Config::default();
        cfg.modelo.motor = Motor::Servidor;
        cfg.modelo.contexto = 8192;
        cfg.modelo.max_tokens = 2048;
        let mut messages = vec![
            json!({"role":"system","content":"Reglas"}),
            json!({"role":"user","content":"Tarea actual"}),
            json!({"role":"assistant","tool_calls":[
                {"id":"a","function":{"name":"leer","arguments":"{}"}},
                {"id":"b","function":{"name":"leer","arguments":"{}"}},
                {"id":"c","function":{"name":"leer","arguments":"{}"}}
            ]}),
            json!({"role":"tool","tool_call_id":"a","content":"datos".repeat(6000)}),
            json!({"role":"tool","tool_call_id":"b","content":format!("Error de herramienta: {}", "x".repeat(1100))}),
            json!({"role":"tool","tool_call_id":"c","content":"respuesta".repeat(200)}),
        ];
        let old = messages.clone();
        assert!(
            fit_context(&cfg, Path::new("."), &mut messages, &[])
                .await
                .unwrap()
        );
        assert_eq!(messages[..3], old[..3]);
        assert_eq!(messages[3]["tool_call_id"], "a");
        assert!(
            messages[3]["content"]
                .as_str()
                .unwrap()
                .contains("abreviado")
        );
        assert_eq!(messages[4..], old[4..]);
    }

    #[tokio::test]
    async fn abrevia_solo_resultados_antiguos_sin_romper_llamadas_ni_unicode() {
        let mut cfg = Config::default();
        cfg.modelo.contexto = 8192;
        cfg.modelo.max_tokens = 2048;
        let mut messages = vec![
            json!({"role":"system","content":"Reglas"}),
            json!({"role":"user","content":"Texto actual"}),
            json!({"role":"assistant","tool_calls":[{"id":"abc","function":{"name":"leer","arguments":"{}"}}]}),
            json!({"role":"tool","tool_call_id":"abc","content":format!("INICIO{}FIN","🍎".repeat(7000))}),
            json!({"role":"assistant","tool_calls":[{"id":"xyz","function":{"name":"leer","arguments":"{}"}}]}),
            json!({"role":"tool","tool_call_id":"xyz","content":"Último resultado completo"}),
        ];
        let old = messages.clone();
        assert!(
            fit_context(&cfg, Path::new("."), &mut messages, &[])
                .await
                .unwrap()
        );
        assert_eq!(messages[..3], old[..3]);
        assert_eq!(messages[4..], old[4..]);
        assert_eq!(messages[3]["tool_call_id"], "abc");
        let reduced = messages[3]["content"].as_str().unwrap();
        assert!(
            reduced.starts_with("INICIO")
                && reduced.contains("abreviado")
                && reduced.ends_with("FIN")
        );
    }
}

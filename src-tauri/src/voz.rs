//! Voz live pelo provedor de IA configurado nas Configurações
//! (correção de Samuel, 2026-12-13: o projeto não depende do
//! FreeLLMAPI — é só uma predefinição entre outras).
//!
//! Superfície OpenAI-compatível no endereço configurado, com
//! `POST /audio/transcriptions` (multipart `file` + `model`, JSON
//! com `text`) e `POST /audio/speech` (JSON `model`/`input`/`voice`,
//! áudio binário). Modelos editáveis; vazio/"auto" deixa o provedor
//! escolher quando ele o suporta. A chave vive no cofre do SO.
//!
//! O cliente vive no Rust para a chave nunca entrar na interface.

use std::time::Duration;

use base64::{Engine as _, engine::general_purpose::STANDARD as BASE64};
use reqwest::{Client, header};
use serde_json::{Value, json};
use tauri::State;
use zeroize::Zeroizing;

use crate::{
    commands::AppState,
    error::{AppError, AppResult},
    models::{AppSettings, AudioVoz, EstadoVoz, TranscricaoVoz},
};

const MAX_AUDIO_BYTES: usize = 10 * 1024 * 1024;
const MAX_RESPOSTA_BYTES: usize = 20 * 1024 * 1024;
const MAX_TEXTO_CHARS: usize = 4000;

fn erro(mensagem: String) -> AppError {
    AppError::Message(mensagem)
}

fn cliente() -> AppResult<Client> {
    Client::builder()
        .connect_timeout(Duration::from_secs(5))
        .timeout(Duration::from_secs(90))
        .user_agent("Assistente-Pessoal voz-live")
        .build()
        .map_err(|_| erro("Não foi possível preparar a ligação de voz.".into()))
}

fn base_limpa(base_url: &str) -> AppResult<String> {
    let base = base_url.trim().trim_end_matches('/');
    if !(base.starts_with("http://") || base.starts_with("https://")) || base.len() > 512 {
        return Err(erro(format!(
            "Endereço do provedor inválido. Corrige-o nas Configurações, em Provedor de IA."
        )));
    }
    Ok(base.to_owned())
}

fn chave(state: &AppState) -> Option<Zeroizing<String>> {
    state
        .manager
        .credentials
        .voz_secret()
        .or_else(|| {
            std::env::var("ASSISTENTE_PROVEDOR_API_KEY")
                .or_else(|_| std::env::var("FREELLMAPI_API_KEY"))
                .ok()
                .filter(|valor| !valor.trim().is_empty())
                .map(Zeroizing::new)
        })
}

fn exigir_chave(chave: &Option<Zeroizing<String>>) -> AppResult<&str> {
    chave.as_deref().map(String::as_str).ok_or_else(|| {
        erro(
            "Falta a chave do provedor. Guarda-a nas Configurações, em Provedor de IA."
                .into(),
        )
    })
}

async fn ler_limitado(resposta: &mut reqwest::Response, maximo: usize) -> AppResult<Vec<u8>> {
    let mut corpo = Vec::new();
    while let Some(parte) = resposta
        .chunk()
        .await
        .map_err(|_| erro("A resposta do provedor foi interrompida.".into()))?
    {
        if corpo.len().saturating_add(parte.len()) > maximo {
            return Err(erro("A resposta do provedor é demasiado grande.".into()));
        }
        corpo.extend_from_slice(&parte);
    }
    Ok(corpo)
}

fn erro_http(estado: u16, corpo: &[u8], acao: &str) -> AppError {
    let _ = corpo;
    let dica = match estado {
        401 | 403 => " Confirma a chave nas Configurações, em Provedor de IA.",
        404 => " Confirma o endereço e os modelos nas Configurações, em Provedor de IA.",
        429 => " Limite gratuito atingido por agora — espera um pouco e tenta outra vez.",
        _ => "",
    };
    erro(format!(
        "O provedor recusou {acao} (HTTP {estado}).{dica}"
    ))
}

fn erro_ligacao(base: &str, error: &reqwest::Error) -> AppError {
    if error.is_connect() || error.is_timeout() {
        erro(format!(
            "Não consegui falar com o provedor em {base}. Confirma o endereço nas Configurações e tenta outra vez."
        ))
    } else {
        erro(format!("Falha de rede ao falar com o provedor em {base}."))
    }
}

/// Transcreve áudio (STT). `audio` é o ficheiro gravado no microfone.
pub async fn transcrever(
    base_url: &str,
    modelo: &str,
    chave: &str,
    audio: &[u8],
    mime: &str,
) -> AppResult<String> {
    if audio.is_empty() {
        return Err(erro("Não ouvi nada — tenta falar outra vez.".into()));
    }
    if audio.len() > MAX_AUDIO_BYTES {
        return Err(erro("A gravação é demasiado longa.".into()));
    }
    let base = base_limpa(base_url)?;
    let extensao = if mime.contains("wav") {
        "wav"
    } else if mime.contains("mp4") || mime.contains("m4a") {
        "m4a"
    } else if mime.contains("ogg") {
        "ogg"
    } else {
        "webm"
    };
    // Multipart montado à mão: o reqwest desta app não traz a feature
    // multipart e não vale uma dependência nova só para isto.
    let fronteira = format!("assistente-voz-{}", uuid::Uuid::new_v4());
    let mut corpo = Vec::new();
    let mut parte = |texto: &str| corpo.extend_from_slice(texto.as_bytes());
    parte(&format!(
        "--{fronteira}\r\nContent-Disposition: form-data; name=\"model\"\r\n\r\n{modelo}\r\n"
    ));
    parte(&format!(
        "--{fronteira}\r\nContent-Disposition: form-data; name=\"language\"\r\n\r\npt\r\n"
    ));
    parte(&format!(
        "--{fronteira}\r\nContent-Disposition: form-data; name=\"file\"; filename=\"fala.{extensao}\"\r\nContent-Type: {mime}\r\n\r\n"
    ));
    corpo.extend_from_slice(audio);
    corpo.extend_from_slice(format!("\r\n--{fronteira}--\r\n").as_bytes());

    let mut resposta = cliente()?
        .post(format!("{base}/audio/transcriptions"))
        .bearer_auth(chave)
        .header(
            header::CONTENT_TYPE,
            format!("multipart/form-data; boundary={fronteira}"),
        )
        .body(corpo)
        .send()
        .await
        .map_err(|error| erro_ligacao(&base, &error))?;
    let estado = resposta.status().as_u16();
    let corpo = ler_limitado(&mut resposta, MAX_RESPOSTA_BYTES).await?;
    if !(200..300).contains(&estado) {
        return Err(erro_http(estado, &corpo, "a transcrição da fala"));
    }
    let json: Value = serde_json::from_slice(&corpo)
        .map_err(|_| erro("O provedor devolveu uma transcrição ilegível.".into()))?;
    let texto = json
        .get("text")
        .and_then(Value::as_str)
        .unwrap_or_default()
        .trim()
        .to_owned();
    if texto.is_empty() {
        return Err(erro("Não percebi o que disseste — tenta outra vez.".into()));
    }
    Ok(texto)
}

/// Sintetiza voz (TTS). Devolve os bytes de áudio e o tipo MIME.
pub async fn sintetizar(
    base_url: &str,
    modelo: &str,
    voz: &str,
    chave: &str,
    texto: &str,
) -> AppResult<(Vec<u8>, String)> {
    let texto: String = texto.chars().take(MAX_TEXTO_CHARS).collect();
    if texto.trim().is_empty() {
        return Err(erro("Não há texto para ler em voz alta.".into()));
    }
    let base = base_limpa(base_url)?;
    let pedido = json!({
        "model": modelo,
        "input": texto,
        "voice": voz,
        "response_format": "wav",
    });
    let mut resposta = cliente()?
        .post(format!("{base}/audio/speech"))
        .bearer_auth(chave)
        .header(header::CONTENT_TYPE, "application/json")
        .body(pedido.to_string())
        .send()
        .await
        .map_err(|error| erro_ligacao(&base, &error))?;
    let estado = resposta.status().as_u16();
    let mime = resposta
        .headers()
        .get(header::CONTENT_TYPE)
        .and_then(|valor| valor.to_str().ok())
        .unwrap_or("audio/wav")
        .to_owned();
    let corpo = ler_limitado(&mut resposta, MAX_RESPOSTA_BYTES).await?;
    if !(200..300).contains(&estado) {
        return Err(erro_http(estado, &corpo, "a leitura em voz alta"));
    }
    if corpo.is_empty() {
        return Err(erro("O provedor devolveu áudio vazio.".into()));
    }
    let mime = if mime.starts_with("audio/") {
        mime
    } else {
        "audio/wav".into()
    };
    Ok((corpo, mime))
}

/// Confirma se o provedor responde em `/models`.
pub async fn acessivel(base_url: &str, chave: Option<&str>) -> bool {
    let Ok(base) = base_limpa(base_url) else {
        return false;
    };
    let Ok(client) = cliente() else {
        return false;
    };
    let mut pedido = client
        .get(format!("{base}/models"))
        .timeout(Duration::from_secs(4));
    if let Some(chave) = chave {
        pedido = pedido.bearer_auth(chave);
    }
    matches!(pedido.send().await, Ok(resposta) if resposta.status().is_success())
}

fn estado_de(settings: &AppSettings, tem_chave: bool, acessivel: bool) -> EstadoVoz {
    let mensagem = if !acessivel {
        format!(
            "O provedor não responde em {}.",
            settings.voz_base_url
        )
    } else if !tem_chave {
        "Provedor a responder, mas falta a chave.".into()
    } else {
        "Provedor a responder e chave guardada.".into()
    };
    EstadoVoz {
        base_url: settings.voz_base_url.clone(),
        modelo_stt: settings.voz_modelo_stt.clone(),
        modelo_tts: settings.voz_modelo_tts.clone(),
        voz: settings.voz_nome.clone(),
        tem_chave,
        acessivel,
        mensagem,
    }
}

#[tauri::command]
pub async fn estado_voz(state: State<'_, AppState>) -> AppResult<EstadoVoz> {
    let settings = state.manager.config.settings();
    let chave = chave(&state);
    let acessivel = acessivel(&settings.voz_base_url, chave.as_deref().map(String::as_str)).await;
    Ok(estado_de(&settings, chave.is_some(), acessivel))
}

#[tauri::command]
pub fn definir_chave_voz(chave: String, state: State<'_, AppState>) -> AppResult<()> {
    state.manager.credentials.set_voz_secret(chave)
}

#[tauri::command]
pub fn apagar_chave_voz(state: State<'_, AppState>) -> AppResult<()> {
    state.manager.credentials.delete_voz_secret()
}

#[tauri::command]
pub async fn transcrever_audio(
    audio_base64: String,
    mime: String,
    state: State<'_, AppState>,
) -> AppResult<TranscricaoVoz> {
    let settings = state.manager.config.settings();
    let chave = chave(&state);
    let chave = exigir_chave(&chave)?;
    let audio = BASE64
        .decode(audio_base64.as_bytes())
        .map_err(|_| erro("A gravação chegou ilegível à app.".into()))?;
    let texto = transcrever(
        &settings.voz_base_url,
        &settings.voz_modelo_stt,
        chave,
        &audio,
        &mime,
    )
    .await?;
    Ok(TranscricaoVoz { texto })
}

#[tauri::command]
pub async fn sintetizar_voz(texto: String, state: State<'_, AppState>) -> AppResult<AudioVoz> {
    let settings = state.manager.config.settings();
    let chave = chave(&state);
    let chave = exigir_chave(&chave)?;
    let (audio, mime) = sintetizar(
        &settings.voz_base_url,
        &settings.voz_modelo_tts,
        &settings.voz_nome,
        chave,
        &texto,
    )
    .await?;
    Ok(AudioVoz {
        audio_base64: BASE64.encode(audio),
        mime,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::{Read, Write};
    use std::net::TcpListener;

    /// Servidor falso mínimo: responde uma vez com o corpo dado e
    /// devolve o pedido recebido, para provar o fluxo sem credenciais.
    fn servidor_falso(resposta: Vec<u8>) -> (String, std::thread::JoinHandle<String>) {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let endereco = listener.local_addr().unwrap();
        let handle = std::thread::spawn(move || {
            let (mut stream, _) = listener.accept().unwrap();
            let mut pedido = Vec::new();
            let mut buffer = [0u8; 4096];
            // Lê cabeçalhos e corpo até ter o Content-Length completo.
            loop {
                let lidos = stream.read(&mut buffer).unwrap();
                if lidos == 0 {
                    break;
                }
                pedido.extend_from_slice(&buffer[..lidos]);
                let texto = String::from_utf8_lossy(&pedido);
                if let Some(fim) = texto.find("\r\n\r\n") {
                    let cabecalhos = &texto[..fim];
                    let tamanho: usize = cabecalhos
                        .lines()
                        .find_map(|linha| {
                            linha
                                .to_ascii_lowercase()
                                .strip_prefix("content-length:")
                                .and_then(|valor| valor.trim().parse().ok())
                        })
                        .unwrap_or(0);
                    if pedido.len() >= fim + 4 + tamanho {
                        break;
                    }
                }
            }
            stream.write_all(&resposta).unwrap();
            String::from_utf8_lossy(&pedido).into_owned()
        });
        (format!("http://{endereco}/v1"), handle)
    }

    fn resposta_http(tipo: &str, corpo: &[u8]) -> Vec<u8> {
        let mut resposta = format!(
            "HTTP/1.1 200 OK\r\nContent-Type: {tipo}\r\nContent-Length: {}\r\nConnection: close\r\n\r\n",
            corpo.len()
        )
        .into_bytes();
        resposta.extend_from_slice(corpo);
        resposta
    }

    #[tokio::test]
    async fn transcreve_contra_servidor_falso() {
        let (base, handle) = servidor_falso(resposta_http(
            "application/json",
            br#"{"text":"Ola, assistente"}"#,
        ));
        let texto = transcrever(&base, "auto", "chave-teste", b"audio-falso", "audio/webm")
            .await
            .unwrap();
        assert_eq!(texto, "Ola, assistente");
        let pedido = handle.join().unwrap();
        assert!(pedido.contains("POST /v1/audio/transcriptions"));
        assert!(pedido.to_ascii_lowercase().contains("authorization: bearer chave-teste"));
        assert!(pedido.contains("name=\"model\""));
        assert!(pedido.contains("filename=\"fala.webm\""));
        assert!(pedido.contains("audio-falso"));
    }

    #[tokio::test]
    async fn sintetiza_contra_servidor_falso() {
        let (base, handle) = servidor_falso(resposta_http("audio/wav", b"RIFF-falso"));
        let (audio, mime) = sintetizar(
            &base,
            "gemini-2.5-flash-preview-tts",
            "Kore",
            "chave-teste",
            "Olá, Samuel.",
        )
        .await
        .unwrap();
        assert_eq!(audio, b"RIFF-falso");
        assert_eq!(mime, "audio/wav");
        let pedido = handle.join().unwrap();
        assert!(pedido.contains("POST /v1/audio/speech"));
        assert!(pedido.contains("gemini-2.5-flash-preview-tts"));
        assert!(pedido.contains("\"voice\":\"Kore\""));
    }

    #[tokio::test]
    async fn sem_servidor_erro_claro() {
        // Porta fechada: erro tem de dizer o que fazer, não falhar mudo.
        let resultado = transcrever(
            "http://127.0.0.1:9/v1",
            "auto",
            "chave",
            b"audio",
            "audio/webm",
        )
        .await;
        let mensagem = format!("{:?}", resultado.unwrap_err());
        assert!(mensagem.contains("provedor"), "{mensagem}");
    }

    #[test]
    fn base_invalida_recusada() {
        assert!(base_limpa("localhost:3001").is_err());
        assert_eq!(
            base_limpa("http://localhost:3001/v1/").unwrap(),
            "http://localhost:3001/v1"
        );
    }

    #[test]
    fn sem_chave_erro_claro() {
        let mensagem = format!("{:?}", exigir_chave(&None).unwrap_err());
        assert!(mensagem.contains("chave do provedor"), "{mensagem}");
    }
}

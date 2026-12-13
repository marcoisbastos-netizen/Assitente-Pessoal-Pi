//! Feed de notícias e conteúdos (correção de Samuel, 2026-12-13).
//!
//! - Notícias: GNews (https://gnews.io/api/v4), plano gratuito com
//!   chave: 100 pedidos/dia, até 10 artigos por pedido, atraso de
//!   12 horas, conteúdo cortado. A chave vai no parâmetro `apikey`
//!   (exigência da API) e nunca é registada em logs.
//! - YouTube: Data API v3, pesquisa pública com chave no cabeçalho
//!   `x-goog-api-key` (fora do URL). Inscrições/alertas precisam de
//!   OAuth 2.0 — próximo passo, não inventado aqui.
//! - As chaves vivem no cofre do SO (ou variáveis de ambiente
//!   GNEWS_API_KEY / YOUTUBE_API_KEY). Sem chave ou sem rede, erro
//!   claro em português — nunca uma lista vazia muda.
//! - O Pi resume a pedido pelo chat; o agendamento diário/semanal é
//!   preferência guardada nas definições (mecanismo no plano).

use std::time::Duration;

use serde_json::Value;
use tauri::State;

use crate::commands::AppState;
use crate::credentials::CredentialStore;
use crate::error::{AppError, AppResult};
use crate::models::{EstadoFeed, NoticiaFeed, VideoYoutube};

const LIMITE_RESPOSTA: usize = 2 * 1024 * 1024;

fn chave(credentials: &CredentialStore, servico: &str) -> Option<String> {
    if let Some(secret) = credentials.feed_secret(servico) {
        let valor = secret.trim().to_owned();
        if !valor.is_empty() {
            return Some(valor);
        }
    }
    let variavel = match servico {
        "gnews" => "GNEWS_API_KEY",
        "youtube" => "YOUTUBE_API_KEY",
        _ => return None,
    };
    std::env::var(variavel).ok().filter(|valor| !valor.trim().is_empty())
}

fn cliente() -> AppResult<reqwest::Client> {
    reqwest::Client::builder()
        .connect_timeout(Duration::from_secs(5))
        .timeout(Duration::from_secs(30))
        .build()
        .map_err(|_| AppError::Message("Não foi possível preparar a ligação ao Feed".into()))
}

async fn ler_json(resposta: reqwest::Response, servico: &str) -> AppResult<Value> {
    let estado = resposta.status();
    let mut corpo = Vec::new();
    let mut resposta = resposta;
    while let Some(parte) = resposta
        .chunk()
        .await
        .map_err(|_| AppError::Message(format!("A ligação ao {servico} caiu a meio")))?
    {
        corpo.extend_from_slice(&parte);
        if corpo.len() > LIMITE_RESPOSTA {
            return Err(AppError::Message(format!("Resposta do {servico} demasiado grande")));
        }
    }
    if estado == reqwest::StatusCode::TOO_MANY_REQUESTS {
        return Err(AppError::Message(format!(
            "Limite gratuito do {servico} atingido por hoje. Tenta amanhã."
        )));
    }
    if estado == reqwest::StatusCode::UNAUTHORIZED || estado == reqwest::StatusCode::FORBIDDEN {
        return Err(AppError::Message(format!(
            "O {servico} recusou a chave. Confirma a chave nas Configurações."
        )));
    }
    if !estado.is_success() {
        return Err(AppError::Message(format!(
            "O {servico} respondeu com erro ({}).",
            estado.as_u16()
        )));
    }
    serde_json::from_slice(&corpo)
        .map_err(|_| AppError::Message(format!("Resposta do {servico} ilegível")))
}

fn texto(valor: &Value, campo: &str) -> String {
    valor.get(campo).and_then(Value::as_str).unwrap_or_default().trim().to_owned()
}

fn analisar_noticias(json: &Value) -> Vec<NoticiaFeed> {
    json.get("articles")
        .and_then(Value::as_array)
        .map(|artigos| {
            artigos
                .iter()
                .filter_map(|artigo| {
                    let titulo = texto(artigo, "title");
                    let url = texto(artigo, "url");
                    if titulo.is_empty() || url.is_empty() {
                        return None;
                    }
                    Some(NoticiaFeed {
                        titulo,
                        descricao: texto(artigo, "description"),
                        url,
                        fonte: artigo
                            .get("source")
                            .map(|fonte| texto(fonte, "name"))
                            .unwrap_or_default(),
                        publicado_em: texto(artigo, "publishedAt"),
                        imagem: artigo
                            .get("image")
                            .and_then(Value::as_str)
                            .map(str::to_owned)
                            .filter(|imagem| imagem.starts_with("http")),
                    })
                })
                .collect()
        })
        .unwrap_or_default()
}

fn analisar_videos(json: &Value) -> Vec<VideoYoutube> {
    json.get("items")
        .and_then(Value::as_array)
        .map(|itens| {
            itens
                .iter()
                .filter_map(|item| {
                    let video_id = item.get("id").map(|id| texto(id, "videoId"))?;
                    let snippet = item.get("snippet")?;
                    let titulo = texto(snippet, "title");
                    if video_id.is_empty() || titulo.is_empty() {
                        return None;
                    }
                    Some(VideoYoutube {
                        titulo,
                        canal: texto(snippet, "channelTitle"),
                        url: format!("https://www.youtube.com/watch?v={video_id}"),
                        publicado_em: texto(snippet, "publishedAt"),
                        miniatura: snippet
                            .get("thumbnails")
                            .and_then(|miniaturas| miniaturas.get("medium"))
                            .map(|media| texto(media, "url"))
                            .filter(|url| url.starts_with("http")),
                        descricao: texto(snippet, "description"),
                    })
                })
                .collect()
        })
        .unwrap_or_default()
}

async fn noticias_com(
    base_url: &str,
    chave_api: &str,
    nicho: &str,
) -> AppResult<Vec<NoticiaFeed>> {
    let resposta = cliente()?
        .get(format!("{}/search", base_url.trim_end_matches('/')))
        .query(&[
            ("q", nicho),
            ("lang", "pt"),
            ("max", "10"),
            ("apikey", chave_api),
        ])
        .send()
        .await
        .map_err(|_| {
            AppError::Message(
                "Sem ligação às notícias (GNews). Confirma a internet e tenta outra vez.".into(),
            )
        })?;
    Ok(analisar_noticias(&ler_json(resposta, "GNews").await?))
}

async fn youtube_com(
    base_url: &str,
    chave_api: &str,
    termo: &str,
) -> AppResult<Vec<VideoYoutube>> {
    let resposta = cliente()?
        .get(format!("{}/search", base_url.trim_end_matches('/')))
        .header("x-goog-api-key", chave_api)
        .query(&[
            ("part", "snippet"),
            ("q", termo),
            ("type", "video"),
            ("maxResults", "10"),
        ])
        .send()
        .await
        .map_err(|_| {
            AppError::Message(
                "Sem ligação ao YouTube. Confirma a internet e tenta outra vez.".into(),
            )
        })?;
    Ok(analisar_videos(&ler_json(resposta, "YouTube").await?))
}

#[tauri::command]
pub fn estado_feed(state: State<'_, AppState>) -> EstadoFeed {
    let settings = state.manager.config.settings();
    let tem_gnews = chave(&state.manager.credentials, "gnews").is_some();
    let tem_youtube = chave(&state.manager.credentials, "youtube").is_some();
    let mensagem = match (tem_gnews, tem_youtube) {
        (true, true) => "Notícias e YouTube ligados.".to_owned(),
        (true, false) => "Notícias ligadas. Falta a chave gratuita do YouTube.".to_owned(),
        (false, true) => "YouTube ligado. Falta a chave gratuita das notícias (GNews).".to_owned(),
        (false, false) => {
            "Faltam as chaves gratuitas do GNews e do YouTube — cria-as e guarda-as nas Configurações."
                .to_owned()
        }
    };
    EstadoFeed {
        tem_chave_gnews: tem_gnews,
        tem_chave_youtube: tem_youtube,
        nichos: settings.feed_nichos,
        resumo_agendado: settings.feed_resumo_agendado,
        mensagem,
    }
}

#[tauri::command]
pub fn definir_chave_feed(
    servico: String,
    chave_api: String,
    state: State<'_, AppState>,
) -> AppResult<()> {
    state.manager.credentials.set_feed_secret(&servico, chave_api)
}

#[tauri::command]
pub fn apagar_chave_feed(
    servico: String,
    state: State<'_, AppState>,
) -> AppResult<()> {
    state.manager.credentials.delete_feed_secret(&servico)
}

#[tauri::command]
pub async fn buscar_noticias(
    nicho: String,
    state: State<'_, AppState>,
) -> AppResult<Vec<NoticiaFeed>> {
    let nicho = nicho.trim();
    if nicho.is_empty() {
        return Err(AppError::Message("Escolhe um nicho para ver notícias".into()));
    }
    let Some(chave_api) = chave(&state.manager.credentials, "gnews") else {
        return Err(AppError::Message(
            "Ainda não há chave das notícias. Cria uma gratuita em gnews.io e guarda-a nas Configurações."
                .into(),
        ));
    };
    let base_url = state.manager.config.settings().feed_gnews_base_url;
    noticias_com(&base_url, &chave_api, nicho).await
}

#[tauri::command]
pub async fn pesquisar_youtube(
    termo: String,
    state: State<'_, AppState>,
) -> AppResult<Vec<VideoYoutube>> {
    let termo = termo.trim();
    if termo.is_empty() {
        return Err(AppError::Message("Escreve o que queres procurar no YouTube".into()));
    }
    let Some(chave_api) = chave(&state.manager.credentials, "youtube") else {
        return Err(AppError::Message(
            "Ainda não há chave do YouTube. Cria uma gratuita na Google Cloud (YouTube Data API v3) e guarda-a nas Configurações."
                .into(),
        ));
    };
    let base_url = state.manager.config.settings().feed_youtube_base_url;
    youtube_com(&base_url, &chave_api, termo).await
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::{Read, Write};
    use std::net::TcpListener;

    /// Servidor falso local: responde uma vez e devolve o pedido.
    fn servidor_falso(corpo: &'static str) -> (String, std::thread::JoinHandle<String>) {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let endereco = listener.local_addr().unwrap();
        let tarefa = std::thread::spawn(move || {
            let (mut fluxo, _) = listener.accept().unwrap();
            let mut pedido = Vec::new();
            let mut buffer = [0u8; 4096];
            loop {
                let lidos = fluxo.read(&mut buffer).unwrap();
                if lidos == 0 {
                    break;
                }
                pedido.extend_from_slice(&buffer[..lidos]);
                if pedido.windows(4).any(|janela| janela == b"\r\n\r\n") {
                    break;
                }
            }
            let resposta = format!(
                "HTTP/1.1 200 OK\r\ncontent-type: application/json\r\ncontent-length: {}\r\nconnection: close\r\n\r\n{}",
                corpo.len(),
                corpo
            );
            fluxo.write_all(resposta.as_bytes()).unwrap();
            String::from_utf8_lossy(&pedido).into_owned()
        });
        (format!("http://{endereco}"), tarefa)
    }

    #[tokio::test]
    async fn noticias_do_gnews_com_servidor_falso() {
        let (base, tarefa) = servidor_falso(
            r#"{"totalArticles":1,"articles":[{"title":"Angola vence","description":"Resumo","url":"https://exemplo.ao/1","image":"https://exemplo.ao/i.jpg","publishedAt":"2026-12-13T08:00:00Z","source":{"name":"Jornal Exemplo"}}]}"#,
        );
        let noticias = noticias_com(&base, "chave-teste", "futebol").await.unwrap();
        let pedido = tarefa.join().unwrap();
        assert!(pedido.contains("/search?"), "{pedido}");
        assert!(pedido.contains("q=futebol"));
        assert!(pedido.contains("lang=pt"));
        assert_eq!(noticias.len(), 1);
        assert_eq!(noticias[0].titulo, "Angola vence");
        assert_eq!(noticias[0].fonte, "Jornal Exemplo");
    }

    #[tokio::test]
    async fn youtube_com_servidor_falso_e_chave_no_cabecalho() {
        let (base, tarefa) = servidor_falso(
            r#"{"items":[{"id":{"videoId":"abc123"},"snippet":{"title":"ESP32 do zero","channelTitle":"Canal Exemplo","publishedAt":"2026-12-12T10:00:00Z","description":"Aula","thumbnails":{"medium":{"url":"https://i.ytimg.com/vi/abc123/mqdefault.jpg"}}}}]}"#,
        );
        let videos = youtube_com(&base, "chave-teste", "esp32").await.unwrap();
        let pedido = tarefa.join().unwrap();
        assert!(pedido.contains("part=snippet"));
        assert!(pedido.contains("type=video"));
        assert!(pedido.to_lowercase().contains("x-goog-api-key: chave-teste"));
        assert!(!pedido.contains("key=chave-teste"), "chave fora do URL");
        assert_eq!(videos.len(), 1);
        assert_eq!(videos[0].url, "https://www.youtube.com/watch?v=abc123");
        assert_eq!(videos[0].canal, "Canal Exemplo");
    }

    #[tokio::test]
    async fn sem_servidor_erro_claro() {
        let erro = noticias_com("http://127.0.0.1:9", "chave", "futebol")
            .await
            .unwrap_err()
            .to_string();
        assert!(erro.contains("Sem ligação"), "{erro}");
    }

    #[test]
    fn respostas_vazias_nao_inventam() {
        assert!(analisar_noticias(&serde_json::json!({"articles": []})).is_empty());
        assert!(analisar_videos(&serde_json::json!({"items": []})).is_empty());
        assert!(analisar_noticias(&serde_json::json!({})).is_empty());
    }
}

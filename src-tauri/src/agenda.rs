//! Passo 4f — Calendário próprio no SQLite.
//!
//! O calendário do Windows está bloqueado numa app não empacotada
//! (exige a capacidade `appointmentsSystem` — ver PESQUISA-APIS-SO.md
//! 1.2), por isso o calendário vive no SQLite dentro da app, na
//! tabela `eventos` do passo 2 (`sqlite/schema.sql`). A app é a fonte
//! de verdade: sem servidor, sem porta, sem o Calendário do Windows.
//! A sincronização com o Google Calendar fica para depois.
//!
//! A base é `~/.assistente-pessoal/assistente.db` (no Windows:
//! `C:\Users\<utilizador>\.assistente-pessoal\assistente.db`) — o
//! mesmo ficheiro que a extensão `pi-vida` lê. Ao abrir, a app cria
//! a pasta e as tabelas se ainda não existirem (o esquema é o do
//! `schema.sql`, v1), por isso o calendário funciona na primeira
//! abertura, sem migração manual.
//!
//! - Criar/ler/editar/apagar: `criar_evento`, `listar_eventos`,
//!   `eventos_do_dia`, `eventos_da_semana`, `editar_evento`,
//!   `apagar_evento`.
//! - As datas são texto ISO, como no esquema (`"2026-12-10 09:00"`
//!   ou `"2026-12-10T09:00:00Z"`). O início é obrigatório; o fim,
//!   o local e as notas podem faltar. O fim nunca pode ser antes do
//!   início. O tipo é `aula`, `estudo_biblico`, `pessoal` ou
//!   `outro` (o CHECK do esquema rejeita o resto).
//! - Apagar é irreversível: o frontend pede sempre confirmação
//!   antes de chamar `apagar_evento` (DEFINICAO.md 1.15 — apagar
//!   precisa sempre de confirmação).
//! - O Pi lê os eventos pela extensão `pi-vida` (ferramenta
//!   `o_que_tenho_hoje`) e cria-os pela ferramenta `criar_evento`
//!   da mesma extensão — sempre sobre este ficheiro, sem servidor.
//!
//! A lógica vive em funções `*_em` que recebem a ligação, para os
//! testes usarem uma base em memória; os comandos Tauri são só a
//! camada fina que abre a base do utilizador.

use std::path::PathBuf;

use chrono::{NaiveDate, NaiveDateTime};
use rusqlite::{params, Connection, OptionalExtension};

use crate::error::{AppError, AppResult};
use crate::ficheiros::pasta_base;
use crate::ficheiros::resolver_no_ambito;
use crate::models::{
    Evento, Ideia, IdeiaPromovida, ItemBiblioteca, Lembrete, NovaTarefa, NovoEvento, NovoObjetivo,
    Objetivo, Tarefa,
};

/// Tipos de evento permitidos (os mesmos do CHECK do esquema).
const TIPOS_EVENTO: &[&str] = &["aula", "estudo_biblico", "pessoal", "outro"];
/// Número máximo de eventos devolvidos sem intervalo: chega para uma
/// agenda, e impede uma leitura sem limites.
const MAX_EVENTOS_SEM_INTERVALO: usize = 500;
/// Título mais comprido do que isto é quase de certeza um engano.
const MAX_TITULO_CARACTERES: usize = 500;

/// O esquema do passo 2 (`sqlite/schema.sql`, v1), aplicado na
/// abertura para a base existir logo na primeira corrida da app.
const ESQUEMA: &str = "
PRAGMA foreign_keys = ON;
CREATE TABLE IF NOT EXISTS tarefas (
  id TEXT PRIMARY KEY,
  titulo TEXT NOT NULL,
  quando TEXT,
  notas TEXT,
  feita INTEGER NOT NULL DEFAULT 0 CHECK (feita IN (0, 1)),
  avisado INTEGER NOT NULL DEFAULT 0 CHECK (avisado IN (0, 1)),
  avisado_em TEXT,
  criada_em TEXT NOT NULL DEFAULT (strftime('%Y-%m-%dT%H:%M:%SZ', 'now')),
  atualizada_em TEXT NOT NULL DEFAULT (strftime('%Y-%m-%dT%H:%M:%SZ', 'now'))
);
CREATE INDEX IF NOT EXISTS idx_tarefas_pendentes ON tarefas (feita, quando);
CREATE INDEX IF NOT EXISTS idx_tarefas_quando ON tarefas (quando);
CREATE TABLE IF NOT EXISTS lembretes (
  id TEXT PRIMARY KEY,
  titulo TEXT NOT NULL,
  quando TEXT NOT NULL,
  repeticao TEXT NOT NULL DEFAULT 'nunca'
             CHECK (repeticao IN ('nunca', 'diaria', 'semanal')),
  ativo INTEGER NOT NULL DEFAULT 1 CHECK (ativo IN (0, 1)),
  tarefa_id TEXT REFERENCES tarefas (id) ON DELETE SET NULL,
  criado_em TEXT NOT NULL DEFAULT (strftime('%Y-%m-%dT%H:%M:%SZ', 'now'))
);
CREATE INDEX IF NOT EXISTS idx_lembretes_quando ON lembretes (ativo, quando);
CREATE TABLE IF NOT EXISTS eventos (
  id TEXT PRIMARY KEY,
  titulo TEXT NOT NULL,
  inicio TEXT NOT NULL,
  fim TEXT,
  local TEXT,
  notas TEXT,
  tipo TEXT NOT NULL DEFAULT 'outro'
       CHECK (tipo IN ('aula', 'estudo_biblico', 'pessoal', 'outro')),
  criado_em TEXT NOT NULL DEFAULT (strftime('%Y-%m-%dT%H:%M:%SZ', 'now'))
);
CREATE INDEX IF NOT EXISTS idx_eventos_inicio ON eventos (inicio);

CREATE TABLE IF NOT EXISTS objetivos (
  id TEXT PRIMARY KEY,
  titulo TEXT NOT NULL,
  descricao TEXT,
  progresso INTEGER NOT NULL DEFAULT 0 CHECK (progresso BETWEEN 0 AND 100),
  concluido INTEGER NOT NULL DEFAULT 0 CHECK (concluido IN (0, 1)),
  criado_em TEXT NOT NULL DEFAULT (strftime('%Y-%m-%dT%H:%M:%SZ', 'now')),
  atualizado_em TEXT NOT NULL DEFAULT (strftime('%Y-%m-%dT%H:%M:%SZ', 'now'))
);
CREATE TABLE IF NOT EXISTS ideias (
  id TEXT PRIMARY KEY,
  texto TEXT NOT NULL,
  criada_em TEXT NOT NULL DEFAULT (strftime('%Y-%m-%dT%H:%M:%SZ', 'now'))
);
CREATE TABLE IF NOT EXISTS instalacoes_biblioteca (
    item_id TEXT PRIMARY KEY,
    nome TEXT NOT NULL,
    estado TEXT NOT NULL CHECK (estado IN ('a_instalar', 'instalada', 'falhou')),
    atualizado_em TEXT NOT NULL
);
CREATE TABLE IF NOT EXISTS biblioteca (
  id TEXT PRIMARY KEY,
  caminho TEXT NOT NULL UNIQUE,
  nome TEXT NOT NULL,
  tipo TEXT NOT NULL DEFAULT 'outro',
  aberto_em TEXT NOT NULL DEFAULT (strftime('%Y-%m-%dT%H:%M:%SZ', 'now'))
);
CREATE TABLE IF NOT EXISTS estado (
  chave TEXT PRIMARY KEY,
  valor TEXT NOT NULL,
  atualizado_em TEXT NOT NULL DEFAULT (strftime('%Y-%m-%dT%H:%M:%SZ', 'now'))
);
";

fn erro(mensagem: &str) -> AppError {
    AppError::Message(mensagem.to_string())
}

fn erro_bd(erro: rusqlite::Error) -> AppError {
    AppError::Message(format!("Erro na base de dados: {erro}"))
}

/// Caminho da base: `~/.assistente-pessoal/assistente.db`.
fn caminho_base_dados() -> AppResult<PathBuf> {
    Ok(pasta_base()?
        .join(".assistente-pessoal")
        .join("assistente.db"))
}

/// Abre a base do utilizador (cria a pasta e as tabelas se preciso).
pub(crate) fn abrir_base() -> AppResult<Connection> {
    let caminho = caminho_base_dados()?;
    if let Some(pasta) = caminho.parent() {
        std::fs::create_dir_all(pasta)
            .map_err(|_| erro("Não foi possível criar a pasta dos dados"))?;
    }
    let ligacao = Connection::open(&caminho).map_err(erro_bd)?;
    ligacao
        .execute_batch(ESQUEMA)
        .map_err(|_| erro("Não foi possível criar as tabelas da agenda"))?;
    Ok(ligacao)
}

/// Lê uma data/hora ISO nos formatos que o esquema aceita. Devolve
/// `None` quando o texto não é uma data válida.
fn parse_data_hora(texto: &str) -> Option<NaiveDateTime> {
    let texto = texto.trim();
    for formato in [
        "%Y-%m-%dT%H:%M:%SZ",
        "%Y-%m-%dT%H:%M:%S",
        "%Y-%m-%d %H:%M:%S",
        "%Y-%m-%d %H:%M",
        "%Y-%m-%dT%H:%M",
    ] {
        if let Ok(data_hora) = NaiveDateTime::parse_from_str(texto, formato) {
            return Some(data_hora);
        }
    }
    // Só a data, sem hora: meia-noite.
    NaiveDate::parse_from_str(texto, "%Y-%m-%d")
        .ok()
        .map(|data| data.and_hms_opt(0, 0, 0).expect("meia-noite válida"))
}

/// Valida os dados de um evento novo ou editado e devolve o título
/// limpo, o início, o fim e o tipo normalizados.
fn validar(
    entrada: &NovoEvento,
) -> AppResult<(String, NaiveDateTime, Option<NaiveDateTime>, String)> {
    let titulo = entrada.titulo.trim().to_string();
    if titulo.is_empty() {
        return Err(erro("O evento precisa de um título"));
    }
    if titulo.chars().count() > MAX_TITULO_CARACTERES {
        return Err(erro("O título do evento é demasiado comprido"));
    }
    let inicio = parse_data_hora(&entrada.inicio)
        .ok_or_else(|| erro("O início não é uma data válida (ex.: 2026-12-10 09:00)"))?;
    let fim = match entrada.fim.as_deref() {
        None => None,
        Some(fim) if fim.trim().is_empty() => None,
        Some(fim) => Some(
            parse_data_hora(fim)
                .ok_or_else(|| erro("O fim não é uma data válida (ex.: 2026-12-10 10:00)"))?,
        ),
    };
    if let Some(fim) = fim {
        if fim < inicio {
            return Err(erro("O fim não pode ser antes do início"));
        }
    }
    let tipo = entrada
        .tipo
        .as_deref()
        .map(str::trim)
        .filter(|tipo| !tipo.is_empty())
        .unwrap_or("outro");
    if !TIPOS_EVENTO.contains(&tipo) {
        return Err(erro(
            "O tipo tem de ser aula, estudo_biblico, pessoal ou outro",
        ));
    }
    Ok((titulo, inicio, fim, tipo.to_string()))
}

fn ler_evento(linha: &rusqlite::Row<'_>) -> rusqlite::Result<Evento> {
    Ok(Evento {
        id: linha.get(0)?,
        titulo: linha.get(1)?,
        inicio: linha.get(2)?,
        fim: linha.get(3)?,
        local: linha.get(4)?,
        notas: linha.get(5)?,
        tipo: linha.get(6)?,
        criado_em: linha.get(7)?,
    })
}

const COLUNAS: &str = "id, titulo, inicio, fim, local, notas, tipo, criado_em";

fn criar_evento_em(ligacao: &Connection, entrada: &NovoEvento) -> AppResult<Evento> {
    let (titulo, _inicio, _fim, tipo) = validar(entrada)?;
    let id = uuid::Uuid::new_v4().to_string();
    let agora = chrono::Utc::now().format("%Y-%m-%dT%H:%M:%SZ").to_string();
    let inicio = entrada.inicio.trim();
    let fim = entrada.fim.as_deref().map(str::trim).filter(|f| !f.is_empty());
    let local = entrada.local.as_deref().map(str::trim).filter(|l| !l.is_empty());
    let notas = entrada.notas.as_deref().map(str::trim).filter(|n| !n.is_empty());
    ligacao
        .execute(
            "INSERT INTO eventos (id, titulo, inicio, fim, local, notas, tipo, criado_em)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8)",
            params![id, titulo, inicio, fim, local, notas, tipo, agora],
        )
        .map_err(erro_bd)?;
    Ok(Evento {
        id,
        titulo,
        inicio: inicio.to_string(),
        fim: fim.map(str::to_string),
        local: local.map(str::to_string),
        notas: notas.map(str::to_string),
        tipo,
        criado_em: agora,
    })
}

fn listar_eventos_em(
    ligacao: &Connection,
    inicio: Option<&str>,
    fim: Option<&str>,
) -> AppResult<Vec<Evento>> {
    let mut sql = format!("SELECT {COLUNAS} FROM eventos");
    let mut condicoes: Vec<&str> = Vec::new();
    if inicio.is_some() {
        // Eventos que ainda não acabaram quando o intervalo começa.
        condicoes.push("(fim IS NULL OR date(fim) >= date(?))");
    }
    if fim.is_some() {
        // Eventos que já começaram quando o intervalo acaba.
        condicoes.push("date(inicio) <= date(?)");
    }
    if !condicoes.is_empty() {
        sql.push_str(" WHERE ");
        sql.push_str(&condicoes.join(" AND "));
    }
    sql.push_str(" ORDER BY inicio ASC");
    if inicio.is_none() && fim.is_none() {
        sql.push_str(&format!(" LIMIT {MAX_EVENTOS_SEM_INTERVALO}"));
    }
    let mut stmt = ligacao.prepare(&sql).map_err(erro_bd)?;
    let mut parametros: Vec<&str> = Vec::new();
    if let Some(inicio) = inicio {
        parametros.push(inicio);
    }
    if let Some(fim) = fim {
        parametros.push(fim);
    }
    let linhas = stmt
        .query_map(rusqlite::params_from_iter(parametros), ler_evento)
        .map_err(erro_bd)?;
    let mut eventos = Vec::new();
    for linha in linhas {
        eventos.push(linha.map_err(erro_bd)?);
    }
    Ok(eventos)
}

fn eventos_do_dia_em(ligacao: &Connection, data: &str) -> AppResult<Vec<Evento>> {
    let data = data.trim();
    NaiveDate::parse_from_str(data, "%Y-%m-%d")
        .map_err(|_| erro("A data tem de ser AAAA-MM-DD (ex.: 2026-12-10)"))?;
    let mut stmt = ligacao
        .prepare(&format!(
            "SELECT {COLUNAS} FROM eventos
             WHERE date(inicio) <= date(?1)
               AND (fim IS NULL OR date(fim) >= date(?1))
             ORDER BY inicio ASC"
        ))
        .map_err(erro_bd)?;
    let linhas = stmt
        .query_map(params![data], ler_evento)
        .map_err(erro_bd)?;
    let mut eventos = Vec::new();
    for linha in linhas {
        eventos.push(linha.map_err(erro_bd)?);
    }
    Ok(eventos)
}

fn eventos_da_semana_em(ligacao: &Connection, inicio_semana: &str) -> AppResult<Vec<Evento>> {
    let inicio = NaiveDate::parse_from_str(inicio_semana.trim(), "%Y-%m-%d")
        .map_err(|_| erro("A data tem de ser AAAA-MM-DD (ex.: 2026-12-10)"))?;
    let fim = inicio + chrono::Duration::days(6);
    let inicio_texto = inicio.format("%Y-%m-%d").to_string();
    let fim_texto = fim.format("%Y-%m-%d").to_string();
    let mut stmt = ligacao
        .prepare(&format!(
            "SELECT {COLUNAS} FROM eventos
             WHERE date(inicio) <= date(?2)
               AND (fim IS NULL OR date(fim) >= date(?1))
             ORDER BY inicio ASC"
        ))
        .map_err(erro_bd)?;
    let linhas = stmt
        .query_map(params![inicio_texto, fim_texto], ler_evento)
        .map_err(erro_bd)?;
    let mut eventos = Vec::new();
    for linha in linhas {
        eventos.push(linha.map_err(erro_bd)?);
    }
    Ok(eventos)
}

fn editar_evento_em(ligacao: &Connection, id: &str, entrada: &NovoEvento) -> AppResult<Evento> {
    let (titulo, _inicio, _fim, tipo) = validar(entrada)?;
    let inicio = entrada.inicio.trim();
    let fim = entrada.fim.as_deref().map(str::trim).filter(|f| !f.is_empty());
    let local = entrada.local.as_deref().map(str::trim).filter(|l| !l.is_empty());
    let notas = entrada.notas.as_deref().map(str::trim).filter(|n| !n.is_empty());
    let alterados = ligacao
        .execute(
            "UPDATE eventos
             SET titulo = ?2, inicio = ?3, fim = ?4, local = ?5, notas = ?6, tipo = ?7
             WHERE id = ?1",
            params![id, titulo, inicio, fim, local, notas, tipo],
        )
        .map_err(erro_bd)?;
    if alterados == 0 {
        return Err(erro("Evento não encontrado"));
    }
    let evento = ligacao
        .query_row(
            &format!("SELECT {COLUNAS} FROM eventos WHERE id = ?1"),
            params![id],
            ler_evento,
        )
        .optional()
        .map_err(erro_bd)?
        .ok_or_else(|| erro("Evento não encontrado"))?;
    Ok(evento)
}

fn apagar_evento_em(ligacao: &Connection, id: &str) -> AppResult<()> {
    let apagados = ligacao
        .execute("DELETE FROM eventos WHERE id = ?1", params![id])
        .map_err(erro_bd)?;
    if apagados == 0 {
        return Err(erro("Evento não encontrado"));
    }
    Ok(())
}

/// Lista eventos, por ordem de início. Com `inicio` e `fim` (datas
/// ISO), devolve os que se cruzam com esse intervalo; sem intervalo,
/// os próximos 500.
#[tauri::command]
pub fn listar_eventos(inicio: Option<String>, fim: Option<String>) -> AppResult<Vec<Evento>> {
    let ligacao = abrir_base()?;
    listar_eventos_em(&ligacao, inicio.as_deref(), fim.as_deref())
}

/// Eventos de um dia (AAAA-MM-DD), incluindo os que começaram antes e
/// ainda não acabaram — é a vista "Hoje" da agenda.
#[tauri::command]
pub fn eventos_do_dia(data: String) -> AppResult<Vec<Evento>> {
    let ligacao = abrir_base()?;
    eventos_do_dia_em(&ligacao, &data)
}

/// Eventos de uma semana, a começar no dia dado (AAAA-MM-DD) — 7 dias,
/// incluindo os que começaram antes e ainda não acabaram.
#[tauri::command]
pub fn eventos_da_semana(inicio_semana: String) -> AppResult<Vec<Evento>> {
    let ligacao = abrir_base()?;
    eventos_da_semana_em(&ligacao, &inicio_semana)
}

/// Cria um evento e devolve-o, com o id gerado pela app.
#[tauri::command]
pub fn criar_evento(entrada: NovoEvento) -> AppResult<Evento> {
    let ligacao = abrir_base()?;
    criar_evento_em(&ligacao, &entrada)
}

/// Edita um evento existente e devolve-o atualizado.
#[tauri::command]
pub fn editar_evento(id: String, entrada: NovoEvento) -> AppResult<Evento> {
    let ligacao = abrir_base()?;
    editar_evento_em(&ligacao, &id, &entrada)
}

/// Apaga um evento. Irreversível — o frontend pede sempre confirmação
/// antes de chamar (DEFINICAO.md 1.15).
#[tauri::command]
pub fn apagar_evento(id: String) -> AppResult<()> {
    let ligacao = abrir_base()?;
    apagar_evento_em(&ligacao, &id)
}


// ------------------------------------------------------------------
// Tarefas (integração v6, 2026-12-13): a tabela `tarefas` do mesmo
// SQLite, para o painel Tarefas da interface v6. Apagar é
// irreversível — o frontend pede sempre confirmação (1.15).
// ------------------------------------------------------------------

fn ler_tarefa(linha: &rusqlite::Row<'_>) -> rusqlite::Result<Tarefa> {
    Ok(Tarefa {
        id: linha.get(0)?,
        titulo: linha.get(1)?,
        quando: linha.get(2)?,
        notas: linha.get(3)?,
        feita: linha.get::<_, i64>(4)? != 0,
        criada_em: linha.get(5)?,
    })
}

const COLUNAS_TAREFA: &str = "id, titulo, quando, notas, feita, criada_em";

fn listar_tarefas_em(ligacao: &Connection) -> AppResult<Vec<Tarefa>> {
    let mut stmt = ligacao
        .prepare(&format!(
            "SELECT {COLUNAS_TAREFA} FROM tarefas
             ORDER BY feita ASC, quando IS NULL ASC, quando ASC, criada_em ASC
             LIMIT 500"
        ))
        .map_err(erro_bd)?;
    let linhas = stmt.query_map([], ler_tarefa).map_err(erro_bd)?;
    let mut tarefas = Vec::new();
    for linha in linhas {
        tarefas.push(linha.map_err(erro_bd)?);
    }
    Ok(tarefas)
}

fn criar_tarefa_em(ligacao: &Connection, entrada: &NovaTarefa) -> AppResult<Tarefa> {
    let titulo = entrada.titulo.trim().to_string();
    if titulo.is_empty() {
        return Err(erro("A tarefa precisa de um título"));
    }
    if titulo.chars().count() > MAX_TITULO_CARACTERES {
        return Err(erro("O título da tarefa é demasiado comprido"));
    }
    let quando = entrada
        .quando
        .as_deref()
        .map(str::trim)
        .filter(|q| !q.is_empty());
    if let Some(quando) = quando {
        parse_data_hora(quando)
            .ok_or_else(|| erro("O quando não é uma data válida (ex.: 2026-12-13 15:00)"))?;
    }
    let notas = entrada
        .notas
        .as_deref()
        .map(str::trim)
        .filter(|n| !n.is_empty());
    let id = uuid::Uuid::new_v4().to_string();
    let agora = chrono::Utc::now().format("%Y-%m-%dT%H:%M:%SZ").to_string();
    ligacao
        .execute(
            "INSERT INTO tarefas (id, titulo, quando, notas, feita, criada_em, atualizada_em)
             VALUES (?1, ?2, ?3, ?4, 0, ?5, ?5)",
            params![id, titulo, quando, notas, agora],
        )
        .map_err(erro_bd)?;
    Ok(Tarefa {
        id,
        titulo,
        quando: quando.map(str::to_string),
        notas: notas.map(str::to_string),
        feita: false,
        criada_em: agora,
    })
}

fn definir_tarefa_feita_em(ligacao: &Connection, id: &str, feita: bool) -> AppResult<Tarefa> {
    let agora = chrono::Utc::now().format("%Y-%m-%dT%H:%M:%SZ").to_string();
    let alterados = ligacao
        .execute(
            "UPDATE tarefas SET feita = ?2, atualizada_em = ?3 WHERE id = ?1",
            params![id, i64::from(feita), agora],
        )
        .map_err(erro_bd)?;
    if alterados == 0 {
        return Err(erro("Tarefa não encontrada"));
    }
    ligacao
        .query_row(
            &format!("SELECT {COLUNAS_TAREFA} FROM tarefas WHERE id = ?1"),
            params![id],
            ler_tarefa,
        )
        .optional()
        .map_err(erro_bd)?
        .ok_or_else(|| erro("Tarefa não encontrada"))
}

fn apagar_tarefa_em(ligacao: &Connection, id: &str) -> AppResult<()> {
    let apagados = ligacao
        .execute("DELETE FROM tarefas WHERE id = ?1", params![id])
        .map_err(erro_bd)?;
    if apagados == 0 {
        return Err(erro("Tarefa não encontrada"));
    }
    Ok(())
}

/// Lista as tarefas: por fazer primeiro (com hora antes das sem
/// hora), feitas no fim.
#[tauri::command]
pub fn listar_tarefas() -> AppResult<Vec<Tarefa>> {
    let ligacao = abrir_base()?;
    listar_tarefas_em(&ligacao)
}

/// Cria uma tarefa e devolve-a, com o id gerado pela app.
#[tauri::command]
pub fn criar_tarefa(entrada: NovaTarefa) -> AppResult<Tarefa> {
    let ligacao = abrir_base()?;
    criar_tarefa_em(&ligacao, &entrada)
}

/// Marca uma tarefa como feita (ou volta a por fazer).
#[tauri::command]
pub fn definir_tarefa_feita(id: String, feita: bool) -> AppResult<Tarefa> {
    let ligacao = abrir_base()?;
    definir_tarefa_feita_em(&ligacao, &id, feita)
}

/// Apaga uma tarefa. Irreversível — o frontend pede sempre
/// confirmação antes de chamar (DEFINICAO.md 1.15).
#[tauri::command]
pub fn apagar_tarefa(id: String) -> AppResult<()> {
    let ligacao = abrir_base()?;
    apagar_tarefa_em(&ligacao, &id)
}


// ------------------------------------------------------------------
// Secções v6 (2026-12-13): Objetivos, Ideias, Biblioteca e
// lembretes para o Feed — tabelas do mesmo SQLite, dados reais
// locais. Apagar pede sempre confirmação no frontend (1.15);
// remover da Biblioteca nunca apaga o ficheiro.
// ------------------------------------------------------------------

fn agora_iso() -> String {
    chrono::Utc::now().format("%Y-%m-%dT%H:%M:%SZ").to_string()
}

fn texto_obrigatorio(texto: &str, mensagem: &str) -> AppResult<String> {
    let limpo = texto.trim().to_string();
    if limpo.is_empty() {
        return Err(erro(mensagem));
    }
    if limpo.chars().count() > 2000 {
        return Err(erro("O texto é demasiado comprido"));
    }
    Ok(limpo)
}

fn ler_objetivo(linha: &rusqlite::Row<'_>) -> rusqlite::Result<Objetivo> {
    Ok(Objetivo {
        id: linha.get(0)?,
        titulo: linha.get(1)?,
        descricao: linha.get(2)?,
        progresso: linha.get(3)?,
        concluido: linha.get::<_, i64>(4)? != 0,
        criado_em: linha.get(5)?,
    })
}

const COLUNAS_OBJETIVO: &str = "id, titulo, descricao, progresso, concluido, criado_em";

fn listar_objetivos_em(ligacao: &Connection) -> AppResult<Vec<Objetivo>> {
    let mut stmt = ligacao
        .prepare(&format!(
            "SELECT {COLUNAS_OBJETIVO} FROM objetivos
             ORDER BY concluido ASC, criado_em ASC LIMIT 500"
        ))
        .map_err(erro_bd)?;
    let linhas = stmt.query_map([], ler_objetivo).map_err(erro_bd)?;
    let mut objetivos = Vec::new();
    for linha in linhas {
        objetivos.push(linha.map_err(erro_bd)?);
    }
    Ok(objetivos)
}

fn criar_objetivo_em(ligacao: &Connection, entrada: &NovoObjetivo) -> AppResult<Objetivo> {
    let titulo = texto_obrigatorio(&entrada.titulo, "O objetivo precisa de um título")?;
    let descricao = entrada
        .descricao
        .as_deref()
        .map(str::trim)
        .filter(|d| !d.is_empty());
    let id = uuid::Uuid::new_v4().to_string();
    let agora = agora_iso();
    ligacao
        .execute(
            "INSERT INTO objetivos (id, titulo, descricao, progresso, concluido, criado_em, atualizado_em)
             VALUES (?1, ?2, ?3, 0, 0, ?4, ?4)",
            params![id, titulo, descricao, agora],
        )
        .map_err(erro_bd)?;
    Ok(Objetivo {
        id,
        titulo,
        descricao: descricao.map(str::to_string),
        progresso: 0,
        concluido: false,
        criado_em: agora,
    })
}

fn definir_progresso_objetivo_em(
    ligacao: &Connection,
    id: &str,
    progresso: i64,
) -> AppResult<Objetivo> {
    if !(0..=100).contains(&progresso) {
        return Err(erro("O progresso vai de 0 a 100"));
    }
    let alterados = ligacao
        .execute(
            "UPDATE objetivos SET progresso = ?2, concluido = ?3, atualizado_em = ?4 WHERE id = ?1",
            params![id, progresso, i64::from(progresso >= 100), agora_iso()],
        )
        .map_err(erro_bd)?;
    if alterados == 0 {
        return Err(erro("Objetivo não encontrado"));
    }
    ligacao
        .query_row(
            &format!("SELECT {COLUNAS_OBJETIVO} FROM objetivos WHERE id = ?1"),
            params![id],
            ler_objetivo,
        )
        .optional()
        .map_err(erro_bd)?
        .ok_or_else(|| erro("Objetivo não encontrado"))
}

fn apagar_objetivo_em(ligacao: &Connection, id: &str) -> AppResult<()> {
    if ligacao
        .execute("DELETE FROM objetivos WHERE id = ?1", params![id])
        .map_err(erro_bd)?
        == 0
    {
        return Err(erro("Objetivo não encontrado"));
    }
    Ok(())
}

#[tauri::command]
pub fn listar_objetivos() -> AppResult<Vec<Objetivo>> {
    listar_objetivos_em(&abrir_base()?)
}

#[tauri::command]
pub fn criar_objetivo(entrada: NovoObjetivo) -> AppResult<Objetivo> {
    criar_objetivo_em(&abrir_base()?, &entrada)
}

/// Marca o progresso (0-100); a 100 o objetivo fica concluído.
#[tauri::command]
pub fn definir_progresso_objetivo(id: String, progresso: i64) -> AppResult<Objetivo> {
    definir_progresso_objetivo_em(&abrir_base()?, &id, progresso)
}

/// Apaga um objetivo. Irreversível — confirmação no frontend (1.15).
#[tauri::command]
pub fn apagar_objetivo(id: String) -> AppResult<()> {
    apagar_objetivo_em(&abrir_base()?, &id)
}

fn ler_ideia(linha: &rusqlite::Row<'_>) -> rusqlite::Result<Ideia> {
    Ok(Ideia {
        id: linha.get(0)?,
        texto: linha.get(1)?,
        criada_em: linha.get(2)?,
    })
}

fn listar_ideias_em(ligacao: &Connection) -> AppResult<Vec<Ideia>> {
    let mut stmt = ligacao
        .prepare("SELECT id, texto, criada_em FROM ideias ORDER BY criada_em DESC LIMIT 500")
        .map_err(erro_bd)?;
    let linhas = stmt.query_map([], ler_ideia).map_err(erro_bd)?;
    let mut ideias = Vec::new();
    for linha in linhas {
        ideias.push(linha.map_err(erro_bd)?);
    }
    Ok(ideias)
}

fn criar_ideia_em(ligacao: &Connection, texto: &str) -> AppResult<Ideia> {
    let texto = texto_obrigatorio(texto, "A ideia não pode estar vazia")?;
    let id = uuid::Uuid::new_v4().to_string();
    let agora = agora_iso();
    ligacao
        .execute(
            "INSERT INTO ideias (id, texto, criada_em) VALUES (?1, ?2, ?3)",
            params![id, texto, agora],
        )
        .map_err(erro_bd)?;
    Ok(Ideia { id, texto, criada_em: agora })
}

fn apagar_ideia_em(ligacao: &Connection, id: &str) -> AppResult<()> {
    if ligacao
        .execute("DELETE FROM ideias WHERE id = ?1", params![id])
        .map_err(erro_bd)?
        == 0
    {
        return Err(erro("Ideia não encontrada"));
    }
    Ok(())
}

fn promover_ideia_em(ligacao: &Connection, id: &str, destino: &str) -> AppResult<IdeiaPromovida> {
    if destino != "objetivo" && destino != "tarefa" {
        return Err(erro("O destino tem de ser objetivo ou tarefa"));
    }
    let ideia = ligacao
        .query_row(
            "SELECT id, texto, criada_em FROM ideias WHERE id = ?1",
            params![id],
            ler_ideia,
        )
        .optional()
        .map_err(erro_bd)?
        .ok_or_else(|| erro("Ideia não encontrada"))?;
    // Título curto para o destino; o texto inteiro fica na descrição/notas.
    let titulo: String = ideia.texto.chars().take(120).collect();
    if destino == "objetivo" {
        criar_objetivo_em(
            ligacao,
            &NovoObjetivo { titulo: titulo.clone(), descricao: Some(ideia.texto.clone()) },
        )?;
    } else {
        criar_tarefa_em(
            ligacao,
            &NovaTarefa { titulo: titulo.clone(), quando: None, notas: Some(ideia.texto.clone()) },
        )?;
    }
    apagar_ideia_em(ligacao, id)?;
    Ok(IdeiaPromovida { destino: destino.to_string(), titulo })
}

#[tauri::command]
pub fn listar_ideias() -> AppResult<Vec<Ideia>> {
    listar_ideias_em(&abrir_base()?)
}

#[tauri::command]
pub fn criar_ideia(texto: String) -> AppResult<Ideia> {
    criar_ideia_em(&abrir_base()?, &texto)
}

/// Apaga uma ideia. Irreversível — confirmação no frontend (1.15).
#[tauri::command]
pub fn apagar_ideia(id: String) -> AppResult<()> {
    apagar_ideia_em(&abrir_base()?, &id)
}

/// Promove uma ideia a objetivo ou tarefa e retira-a das ideias.
#[tauri::command]
pub fn promover_ideia(id: String, destino: String) -> AppResult<IdeiaPromovida> {
    promover_ideia_em(&abrir_base()?, &id, &destino)
}

fn tipo_biblioteca(nome: &str) -> &'static str {
    let extensao = nome.rsplit('.').next().unwrap_or("").to_lowercase();
    match extensao.as_str() {
        "pdf" => "pdf",
        "docx" | "doc" | "odt" | "rtf" | "xlsx" | "xls" | "ods" | "pptx" | "ppt" | "odp" => {
            "office"
        }
        "txt" | "md" => "nota",
        "mp3" | "wav" | "ogg" | "m4a" | "flac" => "audio",
        "mp4" | "webm" | "mkv" | "mov" | "avi" => "video",
        _ => "outro",
    }
}

fn ler_item_biblioteca(linha: &rusqlite::Row<'_>) -> rusqlite::Result<ItemBiblioteca> {
    let caminho: String = linha.get(1)?;
    Ok(ItemBiblioteca {
        id: linha.get(0)?,
        existe: std::path::Path::new(&caminho).is_file(),
        caminho,
        nome: linha.get(2)?,
        tipo: linha.get(3)?,
        aberto_em: linha.get(4)?,
    })
}

fn listar_biblioteca_em(ligacao: &Connection) -> AppResult<Vec<ItemBiblioteca>> {
    let mut stmt = ligacao
        .prepare(
            "SELECT id, caminho, nome, tipo, aberto_em FROM biblioteca
             ORDER BY aberto_em DESC LIMIT 500",
        )
        .map_err(erro_bd)?;
    let linhas = stmt.query_map([], ler_item_biblioteca).map_err(erro_bd)?;
    let mut itens = Vec::new();
    for linha in linhas {
        itens.push(linha.map_err(erro_bd)?);
    }
    Ok(itens)
}

fn registar_biblioteca_em(ligacao: &Connection, caminho: &str) -> AppResult<ItemBiblioteca> {
    // Só ficheiros dentro da pasta do utilizador, como o explorador.
    let resolvido = resolver_no_ambito(Some(caminho))?;
    if !resolvido.is_file() {
        return Err(erro("Esse ficheiro já não existe"));
    }
    let caminho_texto = resolvido.to_string_lossy().to_string();
    let nome = resolvido
        .file_name()
        .map(|n| n.to_string_lossy().to_string())
        .unwrap_or_else(|| caminho_texto.clone());
    let agora = agora_iso();
    ligacao
        .execute(
            "INSERT INTO biblioteca (id, caminho, nome, tipo, aberto_em)
             VALUES (?1, ?2, ?3, ?4, ?5)
             ON CONFLICT(caminho) DO UPDATE SET aberto_em = ?5, nome = ?3, tipo = ?4",
            params![
                uuid::Uuid::new_v4().to_string(),
                caminho_texto,
                nome,
                tipo_biblioteca(&nome),
                agora
            ],
        )
        .map_err(erro_bd)?;
    ligacao
        .query_row(
            "SELECT id, caminho, nome, tipo, aberto_em FROM biblioteca WHERE caminho = ?1",
            params![caminho_texto],
            ler_item_biblioteca,
        )
        .optional()
        .map_err(erro_bd)?
        .ok_or_else(|| erro("Não foi possível guardar na biblioteca"))
}

fn remover_biblioteca_em(ligacao: &Connection, id: &str) -> AppResult<()> {
    // Só sai da lista — o ficheiro do utilizador nunca é apagado aqui.
    if ligacao
        .execute("DELETE FROM biblioteca WHERE id = ?1", params![id])
        .map_err(erro_bd)?
        == 0
    {
        return Err(erro("Item não encontrado na biblioteca"));
    }
    Ok(())
}

#[tauri::command]
pub fn listar_biblioteca() -> AppResult<Vec<ItemBiblioteca>> {
    listar_biblioteca_em(&abrir_base()?)
}

/// Regista um ficheiro aberto na Biblioteca (ou atualiza a hora).
#[tauri::command]
pub fn registar_biblioteca(caminho: String) -> AppResult<ItemBiblioteca> {
    registar_biblioteca_em(&abrir_base()?, &caminho)
}

/// Tira um item da Biblioteca, sem apagar o ficheiro.
#[tauri::command]
pub fn remover_biblioteca(id: String) -> AppResult<()> {
    remover_biblioteca_em(&abrir_base()?, &id)
}

fn listar_lembretes_em(ligacao: &Connection) -> AppResult<Vec<Lembrete>> {
    let mut stmt = ligacao
        .prepare(
            "SELECT id, titulo, quando, repeticao FROM lembretes
             WHERE ativo = 1 ORDER BY quando ASC LIMIT 100",
        )
        .map_err(erro_bd)?;
    let linhas = stmt
        .query_map([], |linha| {
            Ok(Lembrete {
                id: linha.get(0)?,
                titulo: linha.get(1)?,
                quando: linha.get(2)?,
                repeticao: linha.get(3)?,
            })
        })
        .map_err(erro_bd)?;
    let mut lembretes = Vec::new();
    for linha in linhas {
        lembretes.push(linha.map_err(erro_bd)?);
    }
    Ok(lembretes)
}

/// Lembretes ativos, para o resumo do Feed.
#[tauri::command]
pub fn listar_lembretes() -> AppResult<Vec<Lembrete>> {
    listar_lembretes_em(&abrir_base()?)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::models::NovoEvento;

    fn ligacao_teste() -> Connection {
        let ligacao = Connection::open_in_memory().expect("base em memória");
        ligacao.execute_batch(ESQUEMA).expect("esquema");
        ligacao
    }

    fn novo(titulo: &str, inicio: &str) -> NovoEvento {
        NovoEvento {
            titulo: titulo.to_string(),
            inicio: inicio.to_string(),
            fim: None,
            local: None,
            notas: None,
            tipo: None,
        }
    }

    #[test]
    fn criar_e_listar_eventos() {
        let ligacao = ligacao_teste();
        let evento = criar_evento_em(&ligacao, &novo("Aula no IMPTEL", "2026-12-10 08:00"))
            .expect("criar");
        assert_eq!(evento.tipo, "outro", "sem tipo, fica outro");
        assert!(!evento.id.is_empty());
        let eventos = listar_eventos_em(&ligacao, None, None).expect("listar");
        assert_eq!(eventos.len(), 1);
        assert_eq!(eventos[0].titulo, "Aula no IMPTEL");
    }

    #[test]
    fn dia_inclui_evento_que_atravessa_a_meia_noite() {
        let ligacao = ligacao_teste();
        let mut evento = novo("Estudo até tarde", "2026-12-10 22:00");
        evento.fim = Some("2026-12-11 01:00".to_string());
        evento.tipo = Some("pessoal".to_string());
        criar_evento_em(&ligacao, &evento).expect("criar");
        let dia10 = eventos_do_dia_em(&ligacao, "2026-12-10").expect("dia 10");
        assert_eq!(dia10.len(), 1, "aparece no dia em que começa");
        let dia11 = eventos_do_dia_em(&ligacao, "2026-12-11").expect("dia 11");
        assert_eq!(dia11.len(), 1, "aparece no dia em que acaba");
        let dia12 = eventos_do_dia_em(&ligacao, "2026-12-12").expect("dia 12");
        assert!(dia12.is_empty(), "não aparece depois de acabar");
    }

    #[test]
    fn semana_cobre_sete_dias() {
        let ligacao = ligacao_teste();
        criar_evento_em(&ligacao, &novo("Segunda", "2026-12-07 09:00")).expect("criar");
        criar_evento_em(&ligacao, &novo("Domingo", "2026-12-13 18:00")).expect("criar");
        criar_evento_em(&ligacao, &novo("Segunda seguinte", "2026-12-14 09:00"))
            .expect("criar");
        let semana = eventos_da_semana_em(&ligacao, "2026-12-07").expect("semana");
        assert_eq!(semana.len(), 2, "só os 7 dias, sem o dia seguinte");
        assert_eq!(semana[0].titulo, "Segunda");
        assert_eq!(semana[1].titulo, "Domingo");
    }

    #[test]
    fn validacao_rejeita_dados_invalidos() {
        let ligacao = ligacao_teste();
        // Título vazio.
        assert!(criar_evento_em(&ligacao, &novo("   ", "2026-12-10 08:00")).is_err());
        // Início inválido.
        assert!(criar_evento_em(&ligacao, &novo("X", "amanhã")).is_err());
        // Fim antes do início.
        let mut evento = novo("X", "2026-12-10 10:00");
        evento.fim = Some("2026-12-10 09:00".to_string());
        assert!(criar_evento_em(&ligacao, &evento).is_err());
        // Tipo inválido.
        let mut evento = novo("X", "2026-12-10 10:00");
        evento.tipo = Some("ferias".to_string());
        assert!(criar_evento_em(&ligacao, &evento).is_err());
        // Tipo inválido também é rejeitado pelo CHECK do esquema:
        // a base continua vazia depois das tentativas.
        let eventos = listar_eventos_em(&ligacao, None, None).expect("listar");
        assert!(eventos.is_empty());
    }

    #[test]
    fn editar_e_apagar_evento() {
        let ligacao = ligacao_teste();
        let evento = criar_evento_em(&ligacao, &novo("Aula", "2026-12-10 08:00")).expect("criar");
        let mut entrada = novo("Aula no IMPTEL", "2026-12-10 08:30");
        entrada.local = Some("Sapú".to_string());
        entrada.tipo = Some("aula".to_string());
        let editado = editar_evento_em(&ligacao, &evento.id, &entrada).expect("editar");
        assert_eq!(editado.titulo, "Aula no IMPTEL");
        assert_eq!(editado.inicio, "2026-12-10 08:30");
        assert_eq!(editado.local.as_deref(), Some("Sapú"));
        assert_eq!(editado.tipo, "aula");
        // Editar um id que não existe falha.
        assert!(editar_evento_em(&ligacao, "id-que-nao-existe", &entrada).is_err());
        apagar_evento_em(&ligacao, &evento.id).expect("apagar");
        assert!(listar_eventos_em(&ligacao, None, None)
            .expect("listar")
            .is_empty());
        // Apagar duas vezes falha.
        assert!(apagar_evento_em(&ligacao, &evento.id).is_err());
    }

    #[test]
    fn tarefas_criar_concluir_apagar() {
        let ligacao = ligacao_teste();
        let entrada = NovaTarefa {
            titulo: "Estudar electrónica".to_string(),
            quando: Some("2026-12-13 15:00".to_string()),
            notas: None,
        };
        let tarefa = criar_tarefa_em(&ligacao, &entrada).expect("criar");
        assert!(!tarefa.feita);
        // Título vazio e data inválida são rejeitados sem escrever.
        assert!(criar_tarefa_em(
            &ligacao,
            &NovaTarefa { titulo: "  ".into(), quando: None, notas: None }
        )
        .is_err());
        assert!(criar_tarefa_em(
            &ligacao,
            &NovaTarefa { titulo: "X".into(), quando: Some("amanhã".into()), notas: None }
        )
        .is_err());
        let feita = definir_tarefa_feita_em(&ligacao, &tarefa.id, true).expect("concluir");
        assert!(feita.feita);
        assert_eq!(listar_tarefas_em(&ligacao).expect("listar").len(), 1);
        apagar_tarefa_em(&ligacao, &tarefa.id).expect("apagar");
        assert!(listar_tarefas_em(&ligacao).expect("listar").is_empty());
        assert!(apagar_tarefa_em(&ligacao, &tarefa.id).is_err());
    }
    #[test]
    fn objetivos_progresso_e_apagar() {
        let ligacao = ligacao_teste();
        let objetivo = criar_objetivo_em(
            &ligacao,
            &NovoObjetivo { titulo: "Terminar o curso".into(), descricao: None },
        )
        .expect("criar");
        assert_eq!(objetivo.progresso, 0);
        let meio = definir_progresso_objetivo_em(&ligacao, &objetivo.id, 50).expect("progresso");
        assert!(!meio.concluido);
        let fim = definir_progresso_objetivo_em(&ligacao, &objetivo.id, 100).expect("concluir");
        assert!(fim.concluido);
        assert!(definir_progresso_objetivo_em(&ligacao, &objetivo.id, 101).is_err());
        assert!(criar_objetivo_em(
            &ligacao,
            &NovoObjetivo { titulo: " ".into(), descricao: None }
        )
        .is_err());
        apagar_objetivo_em(&ligacao, &objetivo.id).expect("apagar");
        assert!(listar_objetivos_em(&ligacao).expect("listar").is_empty());
    }

    #[test]
    fn ideias_promover_a_objetivo_e_tarefa() {
        let ligacao = ligacao_teste();
        let ideia = criar_ideia_em(&ligacao, "Fazer vídeos de electrónica").expect("criar");
        let promovida = promover_ideia_em(&ligacao, &ideia.id, "objetivo").expect("promover");
        assert_eq!(promovida.destino, "objetivo");
        assert!(listar_ideias_em(&ligacao).expect("ideias").is_empty());
        assert_eq!(listar_objetivos_em(&ligacao).expect("objetivos").len(), 1);
        let ideia2 = criar_ideia_em(&ligacao, "Comprar um ESP32").expect("criar 2");
        promover_ideia_em(&ligacao, &ideia2.id, "tarefa").expect("promover 2");
        assert_eq!(listar_tarefas_em(&ligacao).expect("tarefas").len(), 1);
        assert!(promover_ideia_em(&ligacao, "sem-id", "tarefa").is_err());
        assert!(criar_ideia_em(&ligacao, "  ").is_err());
    }

    #[test]
    fn biblioteca_registar_e_remover_sem_apagar_ficheiro() {
        let ligacao = ligacao_teste();
        // Ficheiro real dentro da pasta do utilizador (a home desta VM).
        let caminho = pasta_base().expect("home").join("biblioteca-teste-assistente.txt");
        std::fs::write(&caminho, "nota").expect("escrever");
        let item = registar_biblioteca_em(&ligacao, &caminho.to_string_lossy()).expect("registar");
        assert_eq!(item.tipo, "nota");
        assert!(item.existe);
        // Registar outra vez atualiza, não duplica.
        registar_biblioteca_em(&ligacao, &caminho.to_string_lossy()).expect("registar 2");
        assert_eq!(listar_biblioteca_em(&ligacao).expect("listar").len(), 1);
        remover_biblioteca_em(&ligacao, &item.id).expect("remover");
        assert!(caminho.is_file(), "remover da biblioteca não apaga o ficheiro");
        std::fs::remove_file(&caminho).expect("limpar");
        assert!(registar_biblioteca_em(&ligacao, "/etc/hosts").is_err(), "fora da home recusa");
    }

    #[test]
    fn lembretes_ativos_para_o_feed() {
        let ligacao = ligacao_teste();
        ligacao
            .execute(
                "INSERT INTO lembretes (id, titulo, quando, repeticao, ativo)
                 VALUES ('1', 'Estudo bíblico', '2026-12-13 18:00', 'semanal', 1),
                        ('2', 'Desligado', '2026-12-13 09:00', 'nunca', 0)",
                [],
            )
            .expect("inserir");
        let lembretes = listar_lembretes_em(&ligacao).expect("listar");
        assert_eq!(lembretes.len(), 1);
        assert_eq!(lembretes[0].titulo, "Estudo bíblico");
    }

}

use std::{collections::HashMap, path::PathBuf};

use serde::{Deserialize, Serialize};
use serde_json::Value;

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ProjectRecord {
    pub id: String,
    pub name: String,
    pub path: PathBuf,
    pub trusted: bool,
    pub active_session: Option<PathBuf>,
    pub created_at: String,
    pub last_opened_at: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AppSettings {
    pub theme: String,
    pub idle_timeout_minutes: u64,
    pub sidebar_collapsed: bool,
    pub pi_path: Option<PathBuf>,
    pub active_project_id: Option<String>,
    pub show_reasoning: bool,
    #[serde(default)]
    pub terminal_shell: TerminalShell,
    #[serde(default = "default_true")]
    pub notify_on_completion: bool,
    #[serde(default)]
    pub minimize_to_tray: bool,
    /// Arranque do SO: ligado por defeito (DEFINICAO.md 7.9). A configuração
    /// inicial pergunta e as definições permitem mudar a qualquer momento.
    #[serde(default = "default_true")]
    pub autostart: bool,
    /// "Não incomodar" próprio da app (passo 4d): instante Unix até ao
    /// qual os avisos ficam retidos em vez de serem mostrados. `None`
    /// é desligado. Não muda o modo do Windows — não há API pública
    /// para isso (PESQUISA-APIS-SO.md 1.4).
    #[serde(default)]
    pub nao_incomodar_ate: Option<i64>,
    #[serde(default = "default_quick_entry_shortcut")]
    pub quick_entry_shortcut: String,
    /// Provedor de IA configurado manualmente (correção 2026-12-13:
    /// o projeto não depende do FreeLLMAPI — é só uma predefinição).
    /// Endereço OpenAI-compatível; a chave NÃO vive aqui, vai para o
    /// cofre de credenciais. Nome do campo mantido por compatibilidade.
    #[serde(default = "default_voz_base_url")]
    pub voz_base_url: String,
    #[serde(default = "default_provedor_nome")]
    pub provedor_nome: String,
    /// Modelo de conversa preferido; vazio/"auto" = o provedor escolhe.
    #[serde(default = "default_modelo_auto")]
    pub provedor_modelo_chat: String,
    /// Modelo de embeddings; vazio/"auto" = o provedor/router escolhe
    /// (correção 2026-12-13: não definimos modelos de embeddings).
    #[serde(default = "default_modelo_auto")]
    pub provedor_modelo_embedding: String,
    #[serde(default = "default_voz_modelo_stt")]
    pub voz_modelo_stt: String,
    #[serde(default = "default_voz_modelo_tts")]
    pub voz_modelo_tts: String,
    #[serde(default = "default_voz_nome")]
    pub voz_nome: String,
    /// Identidade configurável na aba Configurações (onboarding depois).
    #[serde(default = "default_nome_assistente")]
    pub nome_assistente: String,
    #[serde(default = "default_tom_assistente")]
    pub tom_assistente: String,
    #[serde(default = "default_true")]
    pub mostrar_mascote: bool,
    /// O que pode fazer sozinho (DEFINICAO 1.15); o resto confirma sempre.
    #[serde(default = "default_permissoes_sozinho")]
    pub permissoes_sozinho: Vec<String>,
    /// Feed de notícias/conteúdos (correção de Samuel, 2026-12-13):
    /// nichos escolhidos pelo utilizador, ex. futebol, IA. As chaves
    /// GNews/YouTube NÃO vivem aqui — vão para o cofre do SO.
    #[serde(default = "default_feed_nichos")]
    pub feed_nichos: Vec<String>,
    /// Resumo agendado pelo Pi: "nunca", "diario" ou "semanal".
    /// Preferência guardada; o mecanismo de disparo está registado
    /// no plano — ainda não promete notificações agendadas.
    #[serde(default = "default_feed_resumo")]
    pub feed_resumo_agendado: String,
    #[serde(default = "default_feed_gnews_base_url")]
    pub feed_gnews_base_url: String,
    #[serde(default = "default_feed_youtube_base_url")]
    pub feed_youtube_base_url: String,
    /// Biblioteca-loja: registo npm para pesquisar packages do Pi.
    #[serde(default = "default_biblioteca_npm_base_url")]
    pub biblioteca_npm_base_url: String,
    /// Configuração inicial (primeira abertura): nome do utilizador e
    /// se já foi feita/saltada. Sem isto a app mostra o ecrã simples
    /// de boas-vindas (nome, provedor, permissões, arranque).
    #[serde(default)]
    pub nome_utilizador: String,
    #[serde(default)]
    pub configuracao_inicial_feita: bool,
}

pub fn default_voz_base_url() -> String { "http://localhost:3001/v1".into() }
pub fn default_voz_modelo_stt() -> String { "auto".into() }
pub fn default_provedor_nome() -> String { "FreeLLMAPI".into() }
pub fn default_modelo_auto() -> String { "auto".into() }
pub fn default_voz_modelo_tts() -> String { "gemini-2.5-flash-preview-tts".into() }
pub fn default_voz_nome() -> String { "Kore".into() }
pub fn default_nome_assistente() -> String { "Assistente".into() }
pub fn default_tom_assistente() -> String { "natural".into() }
pub fn default_biblioteca_npm_base_url() -> String { "https://registry.npmjs.org".into() }
pub fn default_feed_nichos() -> Vec<String> {
    ["futebol", "inteligência artificial"].iter().map(|item| item.to_string()).collect()
}
pub fn default_feed_resumo() -> String { "nunca".into() }
pub fn default_feed_gnews_base_url() -> String { "https://gnews.io/api/v4".into() }
pub fn default_feed_youtube_base_url() -> String { "https://www.googleapis.com/youtube/v3".into() }
pub fn default_permissoes_sozinho() -> Vec<String> {
    ["criar_tarefas", "abrir_ficheiros", "tocar_media", "ajustar_brilho_volume"]
        .iter().map(|item| item.to_string()).collect()
}

fn default_true() -> bool {
    true
}

pub fn default_quick_entry_shortcut() -> String {
    "Ctrl+Alt+P".into()
}

impl Default for AppSettings {
    fn default() -> Self {
        Self {
            theme: "system".into(),
            idle_timeout_minutes: 10,
            sidebar_collapsed: false,
            pi_path: None,
            active_project_id: None,
            show_reasoning: true,
            notify_on_completion: true,
            minimize_to_tray: false,
            autostart: true,
            nao_incomodar_ate: None,
            quick_entry_shortcut: default_quick_entry_shortcut(),
            voz_base_url: default_voz_base_url(),
            provedor_nome: default_provedor_nome(),
            provedor_modelo_chat: default_modelo_auto(),
            provedor_modelo_embedding: default_modelo_auto(),
            voz_modelo_stt: default_voz_modelo_stt(),
            voz_modelo_tts: default_voz_modelo_tts(),
            voz_nome: default_voz_nome(),
            nome_assistente: default_nome_assistente(),
            tom_assistente: default_tom_assistente(),
            mostrar_mascote: true,
            permissoes_sozinho: default_permissoes_sozinho(),
            feed_nichos: default_feed_nichos(),
            feed_resumo_agendado: default_feed_resumo(),
            feed_gnews_base_url: default_feed_gnews_base_url(),
            feed_youtube_base_url: default_feed_youtube_base_url(),
            biblioteca_npm_base_url: default_biblioteca_npm_base_url(),
            nome_utilizador: String::new(),
            configuracao_inicial_feita: false,
            terminal_shell: TerminalShell::default(),
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
#[serde(rename_all = "camelCase")]
pub struct AppConfig {
    #[serde(default)]
    pub settings: AppSettings,
    #[serde(default)]
    pub projects: Vec<ProjectRecord>,
    #[serde(default)]
    pub dismissed_notification_keys: Vec<String>,
    #[serde(default)]
    pub cached_command_catalogs: HashMap<String, Vec<Value>>,
    #[serde(default)]
    pub cached_session_summaries: HashMap<String, Vec<SessionSummary>>,
    #[serde(default)]
    pub accounts: crate::accounts::AccountsConfig,
    #[serde(default)]
    pub chat_marks: HashMap<String, ChatMarks>,
    #[serde(default)]
    pub connectors: Vec<crate::connectors::ConnectorRecord>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PiEnvironmentReport {
    pub status: String,
    /// `pi` or `oh-my-pi`.
    pub runtime: String,
    pub path: Option<PathBuf>,
    pub version: Option<String>,
    pub compatible: bool,
    pub node_path: Option<PathBuf>,
    pub message: String,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ProviderDefinition {
    pub id: &'static str,
    pub name: &'static str,
    pub environment_variable: &'static str,
    pub placeholder: &'static str,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ProviderCredentialStatus {
    pub id: String,
    pub name: String,
    pub environment_variable: String,
    pub configured_in_app: bool,
    pub configured_in_pi: bool,
    pub effective_source: String,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct BootstrapState {
    pub settings: AppSettings,
    pub projects: Vec<ProjectRecord>,
    pub environment: PiEnvironmentReport,
    pub providers: Vec<ProviderCredentialStatus>,
    pub dismissed_notification_keys: Vec<String>,
    pub cached_command_catalogs: HashMap<String, Vec<Value>>,
    pub cached_session_summaries: HashMap<String, Vec<SessionSummary>>,
    pub chat_marks: HashMap<String, ChatMarks>,
    pub startup_warning: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct SessionSummary {
    pub id: String,
    pub path: PathBuf,
    pub name: Option<String>,
    pub preview: Option<String>,
    pub message_count: usize,
    pub updated_at: String,
    pub is_active: bool,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SessionPage {
    pub messages: Vec<Value>,
    pub cursor: Option<String>,
    pub has_older: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PromptImage {
    pub path: PathBuf,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum PackageScope {
    User,
    Project,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct PiPackageRecord {
    pub source: String,
    pub scope: PackageScope,
    pub installed_path: Option<PathBuf>,
    pub filtered: bool,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PackageCatalogQuery {
    pub name: Option<String>,
    pub package_type: Option<String>,
    pub page: Option<usize>,
}

#[derive(Debug, Clone, Serialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct PackageCatalogItem {
    pub name: String,
    pub description: String,
    pub author: String,
    pub downloads: u64,
    pub published: String,
    pub types: Vec<String>,
    pub npm_url: String,
    pub repository_url: Option<String>,
    pub detail_url: String,
}

#[derive(Debug, Clone, Serialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct PackageCatalogPage {
    pub items: Vec<PackageCatalogItem>,
    pub page: usize,
    pub page_count: usize,
    pub total: usize,
    pub from: usize,
    pub to: usize,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum PackageOperationKind {
    Install,
    Remove,
    Update,
    UpdateAll,
    /// `pi update --models`: refresh Pi's model catalogs.
    RefreshModels,
    /// Reinstall the Pi CLI at the exact version in `source`.
    UpdatePi,
}

/// On-demand comparison of the installed Pi CLI with the npm registry.
#[derive(Debug, Clone, Serialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct PiUpdateReport {
    pub installed: Option<String>,
    /// npm's `latest` tag, whether or not this build supports it.
    pub latest: Option<String>,
    /// Newest stable release in the supported series.
    pub latest_compatible: Option<String>,
    /// The Pi releases this build drives, as a label such as "0.80.x and 1.0–1.8".
    pub supported_series: String,
    /// `latest_compatible` is newer than what is installed and Pi can update itself.
    pub update_available: bool,
    /// npm's latest is past the supported series, so it needs a newer Pi Desktop.
    pub newer_unsupported: Option<String>,
    /// Pi Desktop can run the update (upstream Pi found through its package folder).
    pub can_update: bool,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PackageOperationRequest {
    pub kind: PackageOperationKind,
    pub source: Option<String>,
    pub scope: Option<PackageScope>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PackageProgress {
    pub operation_id: String,
    pub phase: String,
    pub message: String,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PackageOperationResult {
    pub packages: Vec<PiPackageRecord>,
    pub restarted_project_ids: Vec<String>,
    pub warnings: Vec<String>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct AppEvent {
    pub seq: u64,
    pub project_id: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub session_id: Option<String>,
    #[serde(flatten)]
    pub event: AppEventKind,
}

#[derive(Debug, Clone, Serialize)]
#[serde(
    tag = "type",
    rename_all = "snake_case",
    rename_all_fields = "camelCase"
)]
pub enum AppEventKind {
    Connection {
        state: String,
        message: Option<String>,
    },
    Snapshot {
        state: Value,
        messages: Vec<Value>,
        models: Vec<Value>,
        commands: Vec<Value>,
        stats: Value,
        history_cursor: Option<String>,
        has_older: bool,
    },
    PiEvent {
        event: Value,
    },
    PiEvents {
        events: Vec<Value>,
    },
    ProcessExited {
        code: Option<i32>,
        expected: bool,
    },
    ProtocolWarning {
        message: String,
    },
    ExtensionUiExpired {
        request_id: String,
    },
    #[allow(dead_code)]
    ResyncRequired {
        reason: String,
    },
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SettingsPatch {
    pub theme: Option<String>,
    pub idle_timeout_minutes: Option<u64>,
    pub sidebar_collapsed: Option<bool>,
    pub pi_path: Option<Option<PathBuf>>,
    pub active_project_id: Option<Option<String>>,
    pub show_reasoning: Option<bool>,
    #[serde(default)]
    pub terminal_shell: Option<TerminalShell>,
    pub notify_on_completion: Option<bool>,
    pub minimize_to_tray: Option<bool>,
    pub autostart: Option<bool>,
    /// `Some(None)` desliga o "não incomodar"; `Some(Some(ts))` liga-o
    /// até ao instante Unix `ts`; `None` não muda nada.
    pub nao_incomodar_ate: Option<Option<i64>>,
    pub quick_entry_shortcut: Option<String>,
    #[serde(default)]
    pub voz_base_url: Option<String>,
    #[serde(default)]
    pub provedor_nome: Option<String>,
    #[serde(default)]
    pub provedor_modelo_chat: Option<String>,
    #[serde(default)]
    pub provedor_modelo_embedding: Option<String>,
    #[serde(default)]
    pub voz_modelo_stt: Option<String>,
    #[serde(default)]
    pub voz_modelo_tts: Option<String>,
    #[serde(default)]
    pub voz_nome: Option<String>,
    #[serde(default)]
    pub nome_assistente: Option<String>,
    #[serde(default)]
    pub tom_assistente: Option<String>,
    #[serde(default)]
    pub mostrar_mascote: Option<bool>,
    #[serde(default)]
    pub permissoes_sozinho: Option<Vec<String>>,
    #[serde(default)]
    pub feed_nichos: Option<Vec<String>>,
    #[serde(default)]
    pub feed_resumo_agendado: Option<String>,
    #[serde(default)]
    pub feed_gnews_base_url: Option<String>,
    #[serde(default)]
    pub feed_youtube_base_url: Option<String>,
    #[serde(default)]
    pub biblioteca_npm_base_url: Option<String>,
    #[serde(default)]
    pub nome_utilizador: Option<String>,
    #[serde(default)]
    pub configuracao_inicial_feita: Option<bool>,
}

/// Desktop-only organisation for Pi-owned sessions. Pi has no pin or archive
/// concept, so these marks live in app config keyed by session file path.
#[derive(Debug, Clone, Serialize, Deserialize, Default, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct ChatMarks {
    #[serde(default)]
    pub pinned: Vec<String>,
    #[serde(default)]
    pub archived: Vec<String>,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ForkRequest {
    pub entry_id: Option<String>,
    pub text: Option<String>,
    pub user_index_from_end: Option<usize>,
    #[serde(default)]
    pub clone_current: bool,
}

#[derive(Debug, Clone, Serialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct ForkOutcome {
    pub cancelled: bool,
    pub text: Option<String>,
}

#[derive(Debug, Clone, Serialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct SessionSearchHit {
    pub id: String,
    pub path: PathBuf,
    pub name: Option<String>,
    pub preview: Option<String>,
    pub snippet: String,
    pub match_count: usize,
    pub updated_at: String,
}

#[derive(Debug, Clone, Serialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct SessionSearchPage {
    pub hits: Vec<SessionSearchHit>,
    pub next_cursor: Option<usize>,
}

#[derive(Debug, Clone, Serialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct FileMention {
    pub path: String,
    pub is_dir: bool,
}

#[derive(Debug, Clone, Serialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct ContextFile {
    pub path: PathBuf,
    pub label: String,
    pub scope: String,
    pub exists: bool,
}

// ---------------------------------------------------------------------------
// Embedded terminal
// ---------------------------------------------------------------------------

/// The fixed set of shells the embedded terminal may start. The frontend can
/// only choose one of these identifiers; Rust resolves the executable itself.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum TerminalShell {
    #[default]
    Powershell,
    Pwsh,
    Cmd,
    GitBash,
}

impl TerminalShell {
    pub const ALL: [Self; 4] = [Self::Powershell, Self::Pwsh, Self::Cmd, Self::GitBash];

    pub fn label(self) -> &'static str {
        match self {
            Self::Powershell => "PowerShell",
            Self::Pwsh => "PowerShell 7",
            Self::Cmd => "Command Prompt",
            Self::GitBash => "Git Bash",
        }
    }
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct TerminalShellOption {
    pub id: TerminalShell,
    pub label: &'static str,
    pub available: bool,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct TerminalInfo {
    pub id: String,
    pub project_id: String,
    pub shell: TerminalShell,
    pub title: String,
    pub cwd: PathBuf,
}

#[derive(Debug, Clone, Serialize, PartialEq, Eq)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum TerminalEvent {
    Output { data: String },
    Exit { code: Option<u32> },
}

/// Estado do PC (passo 4a). A bateria é `None` num desktop sem bateria
/// (caso do HP ProDesk 600 G3) — a app não deve mostrar o cartão de
/// bateria nesse caso. Valores de disco/memória em bytes.
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct DiscoInfo {
    pub nome: String,
    pub ponto_montagem: String,
    pub sistema_ficheiros: String,
    pub total_bytes: u64,
    pub livre_bytes: u64,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct RedeInfo {
    pub nome: String,
    pub mac: Option<String>,
    pub enderecos_ip: Vec<String>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct EstadoPc {
    /// `None` quando o PC não tem bateria (desktop).
    pub bateria_percentagem: Option<u8>,
    pub memoria_total_bytes: u64,
    pub memoria_usada_bytes: u64,
    pub memoria_livre_bytes: u64,
    pub discos: Vec<DiscoInfo>,
    pub redes: Vec<RedeInfo>,
    pub sistema_operativo: Option<String>,
    pub nome_pc: Option<String>,
}

/// Uma entrada do explorador de ficheiros (passo 4b). `tamanho_bytes` e
/// `modificado_unix` são `None` quando não foi possível lê-los.
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct EntradaFicheiro {
    pub nome: String,
    pub caminho: String,
    pub e_pasta: bool,
    pub tamanho_bytes: Option<u64>,
    pub modificado_unix: Option<i64>,
    pub extensao: Option<String>,
}

/// Um ficheiro de áudio ou vídeo local (passo 4b). `suportado` é falso
/// para os formatos que o WebView2 não reproduz — o leitor avisa em vez
/// de falhar em silêncio.
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct FicheiroMedia {
    pub nome: String,
    pub caminho: String,
    pub tipo: String,
    pub suportado: bool,
    pub tamanho_bytes: Option<u64>,
}

/// O resultado de converter um documento Office para PDF (passo 4c).
/// `pdf_caminho` é o PDF em cache, dentro da app; `em_cache` é
/// verdadeiro quando o ficheiro não mudou e não foi preciso converter
/// de novo.
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct DocumentoOffice {
    pub pdf_caminho: String,
    pub origem: String,
    pub em_cache: bool,
}

/// Se o LibreOffice está instalado e onde (passo 4c). Nunca falha —
/// quando não está instalado, `instalado` é falso.
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct EstadoOffice {
    pub instalado: bool,
    pub caminho: Option<String>,
}

/// Se o OfficeCLI está instalado e onde (passo 4h). Nunca falha —
/// quando não está instalado, `instalado` é falso.
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct EstadoOfficeCli {
    pub instalado: bool,
    pub caminho: Option<String>,
}

/// Resultado de criar/editar/desfazer um documento com o OfficeCLI
/// (passo 4h). `copia_caminho` é a cópia de segurança do original,
/// para desfazer; `validado` é sempre verdadeiro num resultado de
/// sucesso — se a validação falhar, o original é reposto e vem erro.
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ResultadoEdicaoOffice {
    pub caminho: String,
    pub copia_caminho: Option<String>,
    pub validado: bool,
    pub mensagem: String,
}

/// Brilho do ecrã (passo 4d). Nunca falha — quando nenhum ecrã responde
/// (WMI ou DDC/CI), `suportado` é falso e o frontend mostra "não
/// suportado neste ecrã" em vez de falhar em silêncio. `metodo` é
/// `"wmi"` (ecrã interno) ou `"ddc"` (monitor externo).
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct EstadoBrilho {
    pub suportado: bool,
    pub brilho: Option<u8>,
    pub metodo: Option<String>,
}

/// Volume do sistema (passo 4d). `volume` é 0.0–1.0. `suportado` é
/// falso fora do Windows — o volume do sistema só existe no Windows.
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct EstadoVolume {
    pub suportado: bool,
    pub volume: f32,
    pub silenciado: bool,
}

/// Uma notificação retida pelo "não incomodar" próprio da app (passo
/// 4d). Fica só em memória — quando a app fecha, as retidas perdem-se;
/// os lembretes com a app fechada continuam pelo Agendador de Tarefas.
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct NotificacaoRetida {
    pub titulo: String,
    pub corpo: String,
    pub quando_unix: i64,
}

/// Estado do "não incomodar" próprio da app (passo 4d). `windows_estado`
/// é o que o Windows diz (`SHQueryUserNotificationState`): `"aceita"`,
/// `"ocupado"`, `"ecra_inteiro"`, `"apresentacao"`, `"ecra_bloqueado"`,
/// `"hora_silencio"` ou `"desconhecido"` (fora do Windows ou sem leitura).
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct EstadoNaoIncomodar {
    pub ativo: bool,
    pub ate_unix: Option<i64>,
    pub retidas: usize,
    pub windows_estado: String,
}

/// Estado da energia (passo 4e). `suportado` é falso fora do Windows.
/// `pi_ocupado` é verdadeiro quando o Pi ainda está a trabalhar em
/// algum projeto — nesse caso suspender ou desligar precisa de uma
/// segunda confirmação do utilizador, a saber disso. `projetos_ocupados`
/// lista esses projetos.
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct EstadoEnergia {
    pub suportado: bool,
    pub pi_ocupado: bool,
    pub projetos_ocupados: Vec<String>,
}

/// Um evento do calendário próprio (passo 4f). Vive na tabela `eventos`
/// do SQLite (`sqlite/schema.sql`): a app é a fonte de verdade, sem
/// servidor e sem o Calendário do Windows (bloqueado numa app não
/// empacotada — ver PESQUISA-APIS-SO.md 1.2). As datas são texto ISO,
/// como no esquema. `fim`, `local` e `notas` podem ser nulos.
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Evento {
    pub id: String,
    pub titulo: String,
    pub inicio: String,
    pub fim: Option<String>,
    pub local: Option<String>,
    pub notas: Option<String>,
    pub tipo: String,
    pub criado_em: String,
}

/// Dados para criar ou editar um evento (passo 4f). `tipo` é opcional
/// — quando falta, fica `"outro"`. O `id` é gerado pela app ao criar.
#[derive(Debug, Clone, serde::Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct NovoEvento {
    pub titulo: String,
    pub inicio: String,
    pub fim: Option<String>,
    pub local: Option<String>,
    pub notas: Option<String>,
    pub tipo: Option<String>,
}

/// Uma tarefa do utilizador (integração v6, 2026-12-13). Vive na
/// tabela `tarefas` do mesmo SQLite da agenda — a app é a fonte de
/// verdade e a extensão `pi-vida` lê a mesma base. `quando` pode ser
/// nulo (tarefa sem hora marcada).
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Tarefa {
    pub id: String,
    pub titulo: String,
    pub quando: Option<String>,
    pub notas: Option<String>,
    pub feita: bool,
    pub criada_em: String,
}

/// Dados para criar uma tarefa. O `id` é gerado pela app.
#[derive(Debug, Clone, serde::Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct NovaTarefa {
    pub titulo: String,
    pub quando: Option<String>,
    pub notas: Option<String>,
}

/// Um objetivo duradouro do utilizador (aba Objetivos, 2026-12-13).
/// Vive na tabela `objetivos` do mesmo SQLite. `progresso` vai de 0
/// a 100; a 100 fica concluído.
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Objetivo {
    pub id: String,
    pub titulo: String,
    pub descricao: Option<String>,
    pub progresso: i64,
    pub concluido: bool,
    pub criado_em: String,
}

/// Dados para criar um objetivo. O `id` é gerado pela app.
#[derive(Debug, Clone, serde::Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct NovoObjetivo {
    pub titulo: String,
    pub descricao: Option<String>,
}

/// Uma ideia rápida guardada pelo utilizador (aba Ideias).
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Ideia {
    pub id: String,
    pub texto: String,
    pub criada_em: String,
}

/// Resultado de promover uma ideia a objetivo ou tarefa.
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct IdeiaPromovida {
    pub destino: String,
    pub titulo: String,
}

/// Um documento da Biblioteca: ficheiro do utilizador aberto ou
/// guardado na app. Remover da biblioteca nunca apaga o ficheiro.
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ItemBiblioteca {
    pub id: String,
    pub caminho: String,
    pub nome: String,
    pub tipo: String,
    pub aberto_em: String,
    pub existe: bool,
}

/// Um lembrete ativo (tabela `lembretes`), para o Feed do dia.
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Lembrete {
    pub id: String,
    pub titulo: String,
    pub quando: String,
    pub repeticao: String,
}

/// Uma notícia do Feed (GNews). Só título/descrição curtos e a
/// ligação — o artigo completo lê-se na fonte.
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct NoticiaFeed {
    pub titulo: String,
    pub descricao: String,
    pub url: String,
    pub fonte: String,
    pub publicado_em: String,
    pub imagem: Option<String>,
}

/// Um vídeo do YouTube (Data API v3, pesquisa pública).
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct VideoYoutube {
    pub titulo: String,
    pub canal: String,
    pub url: String,
    pub publicado_em: String,
    pub miniatura: Option<String>,
    pub descricao: String,
}

/// Um item da Biblioteca-loja: skill ou plugin para o Pi.
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ItemLoja {
    pub id: String,
    pub nome: String,
    pub descricao: String,
    pub fonte: String,
    pub tipo: String,
    pub instrucoes_url: String,
    pub comando: String,
    pub pagina_url: String,
    /// Nota visível no cartão (ex.: licença, cuidado a ter).
    pub nota: String,
    /// Confirmação reforçada antes de instalar (ferramentas poderosas).
    pub confirmacao_reforcada: bool,
}

/// Estado de uma instalação pedida ao Pi pela Biblioteca.
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct InstalacaoBiblioteca {
    pub item_id: String,
    pub nome: String,
    pub estado: String,
    pub atualizado_em: String,
}

/// Estado do Feed: chaves guardadas, nichos e agendamento.
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct EstadoFeed {
    pub tem_chave_gnews: bool,
    pub tem_chave_youtube: bool,
    pub nichos: Vec<String>,
    pub resumo_agendado: String,
    pub mensagem: String,
}

/// Uma notificação ativa do Windows, lida pelo passo 4g (WinRT
/// `UserNotificationListener`). Vive só na memória, enquanto o painel
/// está aberto — nunca é guardada em disco nem em registos, porque o
/// conteúdo pode ser sensível. Título e texto vêm cortados.
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct NotificacaoWindows {
    pub id: u32,
    /// Nome da app de origem (pode vir vazio).
    pub app: String,
    pub titulo: String,
    pub texto: String,
    /// Instante Unix da criação, quando o Windows o dá.
    pub quando_unix: Option<i64>,
}

/// Estado da permissão para ler notificações (passo 4g). `acesso` é
/// `"permitido"`, `"negado"`, `"nao_definido"` ou `"desconhecido"`.
/// `mensagem` explica o que fazer quando não está permitido — sem
/// permissão o Windows devolve a lista vazia em silêncio, e a app
/// nunca deve mostrar esse vazio sem explicação.
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct EstadoAcessoNotificacoes {
    pub suportado: bool,
    pub acesso: String,
    pub mensagem: Option<String>,
}

/// Fotografia das notificações ativas (passo 4g): o estado de acesso
/// mais a lista. Sem permissão, a lista vem vazia **com** a mensagem.
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct EstadoLeituraNotificacoes {
    pub suportado: bool,
    pub acesso: String,
    pub mensagem: Option<String>,
    pub notificacoes: Vec<NotificacaoWindows>,
}

/// Estado do provedor/voz. `tem_chave` nunca expõe a chave.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct EstadoVoz {
    pub base_url: String,
    pub modelo_stt: String,
    pub modelo_tts: String,
    pub voz: String,
    pub tem_chave: bool,
    pub acessivel: bool,
    pub mensagem: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct TranscricaoVoz { pub texto: String }

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AudioVoz {
    pub audio_base64: String,
    pub mime: String,
}

/// Estado da memória: memória rápida, resumo da última sessão e
/// contagem da memória vetorial. Nunca expõe a chave do provedor.
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct EstadoMemoria {
    pub identidade: String,
    pub utilizador: String,
    pub memoria_rapida: String,
    pub regras: String,
    pub resumo_ultima_sessao: String,
    pub total_vetorial: i64,
    pub modelo_embedding: String,
    pub dimensoes_embedding: i64,
    pub tem_chave: bool,
    pub pasta_dados: String,
}

/// Um resultado da pesquisa na memória vetorial. `semelhanca` é o
/// cosseno (0..1) quando a busca foi por significado; 0 quando foi
/// por palavra exata (FTS5).
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ResultadoMemoria {
    pub texto: String,
    pub categoria: String,
    pub criado_em: String,
    pub semelhanca: f32,
}

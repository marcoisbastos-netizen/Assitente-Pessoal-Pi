export type Theme = "light" | "dark" | "system";

export interface AppSettings {
  theme: Theme;
  idleTimeoutMinutes: number;
  sidebarCollapsed: boolean;
  piPath: string | null;
  activeProjectId: string | null;
  showReasoning: boolean;
  /** Rust always sends these; optional so older fixtures and payloads stay valid. */
  notifyOnCompletion?: boolean;
  minimizeToTray?: boolean;
  /** Arranque do SO, ligado por defeito (passo 4a). */
  autostart?: boolean;
  /** "Não incomodar" próprio da app (passo 4d): instante Unix até ao
      qual os avisos ficam retidos; null é desligado. */
  naoIncomodarAte?: number | null;
  quickEntryShortcut?: string;
  /** Provedor de IA manual (OpenAI-compatível). A chave não vive aqui. */
  vozBaseUrl?: string;
  provedorNome?: string;
  provedorModeloChat?: string;
  /** Vazio/"auto": o provedor escolhe o modelo de embeddings. */
  provedorModeloEmbedding?: string;
  vozModeloStt?: string;
  vozModeloTts?: string;
  vozNome?: string;
  nomeAssistente?: string;
  tomAssistente?: string;
  mostrarMascote?: boolean;
  permissoesSozinho?: string[];
  /** Feed: nichos e resumo agendado. Chaves no cofre do SO. */
  feedNichos?: string[];
  feedResumoAgendado?: string;
  feedGnewsBaseUrl?: string;
  feedYoutubeBaseUrl?: string;
  bibliotecaNpmBaseUrl?: string;
  nomeUtilizador?: string;
  configuracaoInicialFeita?: boolean;
  /** Default shell for new terminal tabs. Older configs omit it. */
  terminalShell?: TerminalShell;
}

export interface DiscoInfo {
  nome: string;
  pontoMontagem: string;
  sistemaFicheiros: string;
  totalBytes: number;
  livreBytes: number;
}

export interface RedeInfo {
  nome: string;
  mac: string | null;
  enderecosIp: string[];
}

/** Estado do PC (passo 4a). `bateriaPercentagem` é null num desktop sem bateria. */
export interface EstadoPc {
  bateriaPercentagem: number | null;
  memoriaTotalBytes: number;
  memoriaUsadaBytes: number;
  memoriaLivreBytes: number;
  discos: DiscoInfo[];
  redes: RedeInfo[];
  sistemaOperativo: string | null;
  nomePc: string | null;
}

/** Uma entrada do explorador de ficheiros (passo 4b). */
export interface EntradaFicheiro {
  nome: string;
  caminho: string;
  ePasta: boolean;
  tamanhoBytes: number | null;
  modificadoUnix: number | null;
  extensao: string | null;
}

/** Um ficheiro de áudio ou vídeo local (passo 4b). */
export interface FicheiroMedia {
  nome: string;
  caminho: string;
  tipo: string;
  suportado: boolean;
  tamanhoBytes: number | null;
}

/** O resultado de converter um documento Office para PDF (passo 4c). */
export interface DocumentoOffice {
  pdfCaminho: string;
  origem: string;
  emCache: boolean;
}

/** Se o LibreOffice está instalado e onde (passo 4c). */
export interface EstadoOffice {
  instalado: boolean;
  caminho: string | null;
}

/** Se o OfficeCLI está instalado e onde (passo 4h). */
export interface EstadoOfficeCli {
  instalado: boolean;
  caminho: string | null;
}

/** Resultado de criar/editar/desfazer com o OfficeCLI (passo 4h).
    `copiaCaminho` é a cópia do original, para desfazer. */
export interface ResultadoEdicaoOffice {
  caminho: string;
  copiaCaminho: string | null;
  validado: boolean;
  mensagem: string;
}

/** Ação de edição Office (passo 4h). Substituir/apagar exige confirmação. */
export type AcaoEdicaoOffice = "adicionar" | "substituir" | "apagar_texto";

/** Brilho do ecrã (passo 4d). `suportado` é falso quando nenhum ecrã
    responde (WMI ou DDC/CI) ou fora do Windows. */
export interface EstadoBrilho {
  suportado: boolean;
  brilho: number | null;
  metodo: string | null;
}

/** Volume do sistema (passo 4d). `volume` é 0–1. */
export interface EstadoVolume {
  suportado: boolean;
  volume: number;
  silenciado: boolean;
}

/** Uma notificação retida pelo "não incomodar" (passo 4d). */
export interface NotificacaoRetida {
  titulo: string;
  corpo: string;
  quandoUnix: number;
}

/** Estado do "não incomodar" próprio da app (passo 4d).
    `windowsEstado` é o que o Windows diz: "aceita", "ocupado",
    "ecra_inteiro", "apresentacao", "ecra_bloqueado", "hora_silencio"
    ou "desconhecido". */
export interface EstadoNaoIncomodar {
  ativo: boolean;
  ateUnix: number | null;
  retidas: number;
  windowsEstado: string;
}

/** Ação de energia (passo 4e): bloquear, suspender ou desligar. */
export type AcaoEnergia = "bloquear" | "suspender" | "desligar";

/** Estado da energia (passo 4e). `suportado` é falso fora do Windows.
    `piOcupado` é verdadeiro quando o Pi ainda está a trabalhar. */
export interface EstadoEnergia {
  suportado: boolean;
  piOcupado: boolean;
  projetosOcupados: string[];
}

/** Tipo de evento do calendário próprio (passo 4f). */
export type TipoEvento = "aula" | "estudo_biblico" | "pessoal" | "outro";

/** Um evento do calendário próprio (passo 4f). Datas em texto ISO. */
export interface Evento {
  id: string;
  titulo: string;
  inicio: string;
  fim: string | null;
  local: string | null;
  notas: string | null;
  tipo: TipoEvento;
  criadoEm: string;
}

/** Dados para criar ou editar um evento (passo 4f). */
export interface NovoEvento {
  titulo: string;
  inicio: string;
  fim?: string | null;
  local?: string | null;
  notas?: string | null;
  tipo?: TipoEvento;
}

/** Uma tarefa do utilizador (integração v6): tabela `tarefas` do
    mesmo SQLite da agenda. `quando` pode ser nulo. */
export interface Tarefa {
  id: string;
  titulo: string;
  quando: string | null;
  notas: string | null;
  feita: boolean;
  criadaEm: string;
}

export interface NovaTarefa {
  titulo: string;
  quando?: string | null;
  notas?: string | null;
}

/** Objetivo duradouro (aba Objetivos). Progresso 0-100. */
export interface Objetivo {
  id: string;
  titulo: string;
  descricao: string | null;
  progresso: number;
  concluido: boolean;
  criadoEm: string;
}

export interface NovoObjetivo {
  titulo: string;
  descricao?: string | null;
}

/** Ideia rápida guardada (aba Ideias). */
export interface Ideia {
  id: string;
  texto: string;
  criadaEm: string;
}

export interface IdeiaPromovida {
  destino: string;
  titulo: string;
}

/** Documento da Biblioteca: ficheiro aberto/guardado na app. */
export interface ItemBiblioteca {
  id: string;
  caminho: string;
  nome: string;
  tipo: string;
  abertoEm: string;
  existe: boolean;
}

/** Lembrete ativo, para o resumo do Feed. */
export interface ItemLoja {
  id: string;
  nome: string;
  descricao: string;
  fonte: string;
  tipo: string;
  instrucoesUrl: string;
  comando: string;
  paginaUrl: string;
  nota: string;
  confirmacaoReforcada: boolean;
}

export interface InstalacaoBiblioteca {
  itemId: string;
  nome: string;
  estado: string;
  atualizadoEm: string;
}

export interface NoticiaFeed {
  titulo: string;
  descricao: string;
  url: string;
  fonte: string;
  publicadoEm: string;
  imagem: string | null;
}

export interface VideoYoutube {
  titulo: string;
  canal: string;
  url: string;
  publicadoEm: string;
  miniatura: string | null;
  descricao: string;
}

export interface EstadoFeed {
  temChaveGnews: boolean;
  temChaveYoutube: boolean;
  nichos: string[];
  resumoAgendado: string;
  mensagem: string;
}

export interface Lembrete {
  id: string;
  titulo: string;
  quando: string;
  repeticao: string;
}

/** Uma notificação ativa do Windows, lida no passo 4g. Vive só na
    memória, com o painel aberto — nunca é guardada. */
export interface NotificacaoWindows {
  id: number;
  app: string;
  titulo: string;
  texto: string;
  quandoUnix: number | null;
}

/** Estado da permissão para ler notificações (passo 4g). */
export interface EstadoAcessoNotificacoes {
  suportado: boolean;
  acesso: "permitido" | "negado" | "nao_definido" | "desconhecido" | string;
  mensagem: string | null;
}

/** Fotografia das notificações ativas (passo 4g). Sem permissão, a
    lista vem vazia com a mensagem — nunca em silêncio. */
export interface EstadoLeituraNotificacoes {
  suportado: boolean;
  acesso: EstadoAcessoNotificacoes["acesso"];
  mensagem: string | null;
  notificacoes: NotificacaoWindows[];
}

export interface ProjectRecord {
  id: string;
  name: string;
  path: string;
  trusted: boolean;
  activeSession: string | null;
  createdAt: string;
  lastOpenedAt: string;
}

export interface PiEnvironmentReport {
  status: string;
  /** `pi` or `oh-my-pi`; absent from older backends. */
  runtime?: string;
  path: string | null;
  version: string | null;
  compatible: boolean;
  nodePath: string | null;
  message: string;
}

export interface ProviderCredentialStatus {
  id: string;
  name: string;
  environmentVariable: string;
  configuredInApp: boolean;
  configuredInPi: boolean;
  effectiveSource: string;
}

export interface BootstrapState {
  settings: AppSettings;
  projects: ProjectRecord[];
  environment: PiEnvironmentReport;
  providers: ProviderCredentialStatus[];
  dismissedNotificationKeys: string[];
  cachedCommandCatalogs: Record<string, PiCommand[]>;
  cachedSessionSummaries: Record<string, SessionSummary[]>;
  chatMarks?: Record<string, ChatMarks>;
  startupWarning: string | null;
}

export interface SessionSummary {
  id: string;
  path: string;
  name: string | null;
  preview: string | null;
  messageCount: number;
  updatedAt: string;
  isActive: boolean;
}

export interface SessionPage {
  messages: PiMessage[];
  cursor: string | null;
  hasOlder: boolean;
}

export interface PiModel {
  id: string;
  name?: string;
  provider: string;
  contextWindow?: number;
  reasoning?: boolean;
  [key: string]: unknown;
}

export interface PiSessionState {
  model?: PiModel;
  thinkingLevel?: ThinkingLevel;
  isStreaming?: boolean;
  isCompacting?: boolean;
  sessionFile?: string;
  sessionId?: string;
  sessionName?: string;
  messageCount?: number;
  pendingMessageCount?: number;
  [key: string]: unknown;
}

export type ThinkingLevel = "off" | "minimal" | "low" | "medium" | "high" | "xhigh" | "max";

export interface PiContentBlock {
  type: string;
  text?: string;
  thinking?: string;
  id?: string;
  name?: string;
  arguments?: unknown;
  [key: string]: unknown;
}

export interface PiMessage {
  id?: string;
  role?: string;
  content?: string | PiContentBlock[];
  toolCallId?: string;
  toolName?: string;
  isError?: boolean;
  timestamp?: number | string;
  [key: string]: unknown;
}

export type TranscriptItem = MessageItem | ToolItem | CustomItem | NoticeItem;

export interface MessageItem {
  id: string;
  type: "message";
  role: "user" | "assistant";
  text: string;
  reasoning: string;
  complete: boolean;
  timestamp?: number | string;
  /** Bounded, untrusted provider error for a turn Pi stopped with `stopReason: "error"`. */
  error?: string;
  /** Recovery hint shown with `error`, such as running /login after an auth failure. */
  errorHint?: string;
}

export interface ToolItem {
  id: string;
  type: "tool";
  name: string;
  args: unknown;
  output: string;
  status: "running" | "success" | "error";
  isError: boolean;
  details: unknown | null;
  detailsTruncated: boolean;
  argsTruncated: boolean;
}

export interface CustomItem {
  id: string;
  type: "custom";
  label: string;
  text: string;
  details: unknown | null;
  detailsTruncated: boolean;
  complete: boolean;
  timestamp?: number | string;
}

export interface NoticeItem {
  id: string;
  type: "notice";
  tone: "info" | "warning" | "error";
  text: string;
}

export interface ExtensionUIRequest {
  type: "extension_ui_request";
  id: string;
  method: string;
  title?: string;
  message?: string;
  options?: string[];
  placeholder?: string;
  prefill?: string;
  timeout?: number;
  [key: string]: unknown;
}

export interface ExtensionNotification {
  id: string;
  key: string;
  message: string;
  tone: "info" | "warning" | "error";
}

export interface ExtensionWidget {
  lines: string[];
  placement: "aboveEditor" | "belowEditor";
}

interface EventBase {
  seq: number;
  projectId: string;
  sessionId?: string;
}

export type AppEvent = EventBase &
  (
    | { type: "connection"; state: string; message?: string | null }
    | {
        type: "snapshot";
        state: PiSessionState;
        messages: PiMessage[];
        models: PiModel[];
        commands: PiCommand[];
        stats: Record<string, unknown>;
        historyCursor?: string | null;
        hasOlder?: boolean;
      }
    | { type: "pi_event"; event: Record<string, unknown> }
    | { type: "pi_events"; events: Record<string, unknown>[] }
    | { type: "process_exited"; code?: number | null; expected: boolean }
    | { type: "protocol_warning"; message: string }
    | { type: "extension_ui_expired"; requestId: string }
    | { type: "resync_required"; reason: string }
  );

export interface PiCommand {
  name: string;
  description?: string;
  source?: string;
  argumentHint?: string;
  invocation?: "interactive" | "prompt";
  [key: string]: unknown;
}

export type PackageScope = "user" | "project";

export interface PiPackageRecord {
  source: string;
  scope: PackageScope;
  installedPath?: string | null;
  filtered: boolean;
}

export type PackageCatalogType = "" | "extension" | "skill" | "theme" | "prompt";

export interface PackageCatalogQuery {
  name?: string | null;
  packageType?: PackageCatalogType | null;
  page?: number | null;
}

export interface PackageCatalogItem {
  name: string;
  description: string;
  author: string;
  downloads: number;
  published: string;
  types: string[];
  npmUrl: string;
  repositoryUrl?: string | null;
  detailUrl: string;
}

export interface PackageCatalogPage {
  items: PackageCatalogItem[];
  page: number;
  pageCount: number;
  total: number;
  from: number;
  to: number;
}

export type PackageOperationKind =
  | "install"
  | "remove"
  | "update"
  | "update_all"
  /** `pi update --models`. */
  | "refresh_models"
  /** Reinstall Pi at the exact version in `source`; Rust re-checks it is supported. */
  | "update_pi";

/** `check_pi_update`: the installed Pi CLI against npm, fetched only on request. */
export interface PiUpdateReport {
  installed: string | null;
  latest: string | null;
  latestCompatible: string | null;
  /** e.g. "0.80.x and 1.0–1.8": the Pi releases this build drives, ready to show. */
  supportedSeries: string;
  updateAvailable: boolean;
  /** npm's latest when it is past the supported series and needs a newer Pi Desktop. */
  newerUnsupported: string | null;
  canUpdate: boolean;
}

export interface PackageOperationRequest {
  kind: PackageOperationKind;
  source?: string | null;
  scope?: PackageScope | null;
}

export interface PackageProgress {
  operationId: string;
  phase: "started" | "output" | "restarting" | "complete";
  message: string;
}

export interface SessionTransition {
  kind: "new" | "switch";
  sessionPath?: string;
  fromSessionId?: string;
  fromSessionFile?: string;
}

export interface PackageOperationResult {
  packages: PiPackageRecord[];
  restartedProjectIds: string[];
  warnings: string[];
}

export type ChangeStatus =
  | "modified"
  | "added"
  | "deleted"
  | "untracked"
  | "conflicted"
  | "typechange";

export interface ChangedFile {
  path: string;
  status: ChangeStatus;
  added: number | null;
  removed: number | null;
  binary: boolean;
}

export interface ChangesReport {
  source: "git" | "none";
  repoRoot: string | null;
  files: ChangedFile[];
  truncated: boolean;
  message: string | null;
}

export interface FileDiff {
  path: string;
  status: ChangeStatus | null;
  binary: boolean;
  tooLarge: boolean;
  patch: string | null;
  added: number;
  removed: number;
  message: string | null;
}

export interface ProjectRuntime {
  connection: "stopped" | "starting" | "connected" | "error";
  connectionMessage: string | null;
  state: PiSessionState;
  messages: TranscriptItem[];
  models: PiModel[];
  commands: PiCommand[];
  stats: Record<string, unknown>;
  sessions: SessionSummary[];
  sessionsLoading: boolean;
  sessionsLoaded: boolean;
  sessionsError: string | null;
  historyCursor: string | null;
  hasOlder: boolean;
  historyLoading: boolean;
  sessionSwitchingTo: string | null;
  sessionTransitionPending: SessionTransition | null;
  sessionActivity: Record<string, "running" | "attention">;
  backgroundExtensionRequests: Record<string, ExtensionUIRequest[]>;
  isStreaming: boolean;
  isSettled: boolean;
  currentAssistantId: string | null;
  extensionRequests: ExtensionUIRequest[];
  composerText: string | null;
  notifications: ExtensionNotification[];
  status: Record<string, string>;
  connectors: ConnectorRuntimeStatus | null;
  widgets: Record<string, ExtensionWidget>;
  extensionTitle: string | null;
  warning: string | null;
}

export interface AppStoreState {
  bootstrapped: boolean;
  loading: boolean;
  error: string | null;
  settings: AppSettings;
  projects: ProjectRecord[];
  activeProjectId: string | null;
  environment: PiEnvironmentReport | null;
  providers: ProviderCredentialStatus[];
  dismissedNotificationKeys: string[];
  runtimes: Record<string, ProjectRuntime>;
  sidebarOpen: boolean;
  settingsOpen: boolean;
  commandPaletteOpen: boolean;
  packagesOpen: boolean;
  lastEventSeq: number;
  /** Quality-of-life state; optional so existing state fixtures stay valid. */
  chatMarks?: Record<string, ChatMarks>;
  shortcutsOpen?: boolean;
  contextFilesOpen?: boolean;
  notice?: string | null;
}

/** Desktop-only pin/archive marks keyed by session file path. */
export interface ChatMarks {
  pinned: string[];
  archived: string[];
}

export interface ForkRequest {
  entryId?: string | null;
  text?: string | null;
  userIndexFromEnd?: number | null;
  cloneCurrent?: boolean;
}

export interface ForkOutcome {
  cancelled: boolean;
  text: string | null;
}

export interface SessionSearchHit {
  id: string;
  path: string;
  name: string | null;
  preview: string | null;
  snippet: string;
  matchCount: number;
  updatedAt: string;
}

export interface SessionSearchPage {
  hits: SessionSearchHit[];
  nextCursor: number | null;
}

export interface FileMention {
  path: string;
  isDir: boolean;
}

export interface ContextFile {
  path: string;
  label: string;
  scope: "project" | "parent" | "global";
  exists: boolean;
}

// Account profiles (several credentials per provider, chosen per project).
export type AccountKind = "pi_default" | "api_key" | "pi_login";
export type AccountStatus = "ready" | "signed_in" | "expired" | "missing";

export interface AccountView {
  id: string;
  label: string;
  provider: string | null;
  providerName: string | null;
  kind: AccountKind;
  status: AccountStatus;
  statusDetail: string | null;
  lastModel: string | null;
  loginCommand: string | null;
}

export interface ProviderOption {
  id: string;
  name: string;
}

export interface AccountsState {
  accounts: AccountView[];
  defaultAccountId: string;
  projectAccounts: Record<string, string>;
  loginProviders: ProviderOption[];
  keyProviders: ProviderOption[];
}

/** Events from Pi's sign-in, run without a console window (`start_account_login`). */
export type LoginPromptKind = "text" | "secret" | "select" | "manual_code";

export interface LoginPromptOption {
  id: string;
  label: string;
  description: string | null;
}

export interface LoginLink {
  url: string;
  label: string | null;
}

export type LoginEvent =
  | { type: "info"; message: string; links: LoginLink[] }
  | { type: "auth_url"; url: string; instructions: string | null }
  | { type: "device_code"; userCode: string; verificationUri: string }
  | { type: "progress"; message: string }
  | {
      type: "prompt";
      id: number;
      kind: LoginPromptKind;
      message: string;
      placeholder: string | null;
      options: LoginPromptOption[];
    }
  | { type: "prompt_cancelled"; id: number };

export interface NewAccountRequest {
  label: string;
  provider: string;
  kind: Exclude<AccountKind, "pi_default">;
}

export type ConnectorTransport = "stdio" | "http";
export type ConnectorExposure = "direct" | "deferred" | "codemode" | "hidden";

/** Non-secret connector settings; env and header values live in Credential Manager. */
export interface ConnectorRecord {
  id: string;
  name: string;
  enabled: boolean;
  transport: ConnectorTransport;
  command: string | null;
  args: string[];
  cwd: string | null;
  url: string | null;
  envKeys: string[];
  headerKeys: string[];
  timeoutSeconds: number | null;
  exposure: ConnectorExposure | null;
  description: string | null;
}

/** `value: null` keeps the secret already stored for an existing connector. */
export interface ConnectorSecretInput {
  key: string;
  value: string | null;
}

export interface ConnectorInput {
  id: string | null;
  name: string;
  enabled: boolean;
  transport: ConnectorTransport;
  command: string | null;
  args: string[];
  cwd: string | null;
  url: string | null;
  env: ConnectorSecretInput[];
  headers: ConnectorSecretInput[];
  timeoutSeconds: number | null;
  exposure: ConnectorExposure | null;
  description: string | null;
}

export interface ConnectorChangeResult {
  connectors: ConnectorRecord[];
  restartedProjectIds: string[];
  warnings: string[];
}

export type ConnectorServerState = "connecting" | "connected" | "error" | "disabled" | "registered";

export interface ConnectorRuntimeServer {
  name: string;
  state: ConnectorServerState;
  error: string | null;
  tools: { name: string; description: string | null }[];
  toolCount: number;
}

/** Live status reported by the bundled connectors extension inside a Pi process. */
export interface ConnectorRuntimeStatus {
  mode: "client" | "pi";
  servers: ConnectorRuntimeServer[];
  warnings: string[];
}

// Embedded terminal

export type TerminalShell = "powershell" | "pwsh" | "cmd" | "gitBash";

export interface TerminalShellOption {
  id: TerminalShell;
  label: string;
  available: boolean;
}

export interface TerminalInfo {
  id: string;
  projectId: string;
  shell: TerminalShell;
  title: string;
  cwd: string;
}

export type TerminalEvent =
  | { type: "output"; data: string }
  | { type: "exit"; code: number | null };

// ---- Built-in browser -------------------------------------------------------

export interface BrowserBounds {
  x: number;
  y: number;
  width: number;
  height: number;
}

export interface BrowserTab {
  id: string;
  url: string;
  title: string;
  loading: boolean;
}

export interface BrowserSnapshot {
  tabs: BrowserTab[];
  activeTabId: string | null;
}

export type BrowserEvent =
  | { type: "state"; snapshot: BrowserSnapshot }
  | {
      type: "agent";
      active: boolean;
      action: string;
      detail: string | null;
      client: string | null;
    }
  | { type: "notice"; message: string };

export type BrowserUiCommand =
  | { type: "navigate"; url: string; tabId?: string | null }
  | { type: "new_tab"; url?: string | null }
  | { type: "select_tab"; tabId: string }
  | { type: "close_tab"; tabId: string }
  | { type: "back" }
  | { type: "forward" }
  | { type: "reload" }
  | { type: "stop" }
  | { type: "set_bounds"; bounds: BrowserBounds; visible: boolean }
  | { type: "close_all" };

/** Estado do provedor/voz. Nunca expõe a chave. */
export interface EstadoVoz {
  baseUrl: string;
  modeloStt: string;
  modeloTts: string;
  voz: string;
  temChave: boolean;
  acessivel: boolean;
  mensagem: string;
}

export interface TranscricaoVoz {
  texto: string;
}

export interface AudioVoz {
  audioBase64: string;
  mime: string;
}

/** Estado da memória. Nunca expõe a chave do provedor. */
export interface EstadoMemoria {
  identidade: string;
  utilizador: string;
  memoriaRapida: string;
  regras: string;
  resumoUltimaSessao: string;
  totalVetorial: number;
  modeloEmbedding: string;
  dimensoesEmbedding: number;
  temChave: boolean;
  pastaDados: string;
}

export interface ResultadoMemoria {
  texto: string;
  categoria: string;
  criadoEm: string;
  semelhanca: number;
}

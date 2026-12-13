# Estudo da base — pi-desktop (Inas1234/pi-desktop v0.2.0)

- **Data do estudo:** 2026-12-09
- **Fonte:** clone em `~/workspace/assistente-pessoal/pi-desktop-base/`
  (commit `63af5fd`, “Merge pull request #22 from Inas1234/desktop-parity”)
- **Método:** só leitura e análise do código. Nada foi instalado nem modificado
  (exceto este relatório).
- **Licença da base:** MIT (`LICENSE`, `package.json`, `src-tauri/Cargo.toml`).
- **Regra de ouro da base** (em `AGENTS.md` e no `README.md`): o Pi é o motor
  e continua dono do modelo, ferramentas, extensões, sessões e filas; a app
  é dona do ciclo de vida do processo, do transporte do protocolo, das
  credenciais e da apresentação. **Não há backend Node embutido nem segunda
  base de dados de conversas.** Isto coincide com a nossa arquitetura
  (Pi = motor, app + Pi = assistente) — com uma exceção importante: a nossa
  base de dados SQLite para tarefas/lembretes/eventos **não** é uma segunda
  base de conversas; é a fonte de verdade da app para agenda/tarefas, e tem
  de ser acrescentada (a base não a tem).

## 1. Arquitetura geral

### 1.1 Pilha

| Camada | Tecnologia | Ficheiros / provas |
| --- | --- | --- |
| Frontend | React 19.2.7 + Vite 8 + Tailwind CSS 4.3.3, TypeScript 7 (estrito) | `package.json`, `vite.config.ts` (porta 1420, alias `@` → `./src`) |
| Backend | Rust edição 2024, Rust ≥ 1.88, Tauri 2.11 | `src-tauri/Cargo.toml` |
| Gestor de pacotes | **pnpm 10.10.0** — o `AGENTS.md` da base proíbe npm/Yarn e outro lockfile | `package.json` (`"packageManager": "pnpm@10.10.0"`) |
| Janela | WebView2 (Windows), janela sem decorações, 1180×780 | `src-tauri/tauri.conf.json` |
| Empacotamento | NSIS, só Windows 10/11 x64 como alvo v1 | `src-tauri/tauri.conf.json` (`"targets": ["nsis"]`, `"category": "DeveloperTool"`) |

### 1.2 Como o frontend React fala com o backend Rust/Tauri

O caminho é **Tauri `invoke` + canais (`Channel`)**, com uma camada tipada
no meio. Não há HTTP nem WebSocket entre frontend e backend.

1. **`src/lib/bridge.ts`** — é a fronteira. Exporta o objeto `desktop` com
   um método por comando Tauri (ex.: `initialize`, `addProject`,
   `listSessions`, `sendPrompt`, `setModel`, `listModels`,
   `listProviderCredentials`, `setProviderKey`, `listPiPackages`,
   `listChanges`, `openTerminal`, `browserSubscribe`). Cada método chama
   `invoke<T>(command, args)`. Os comandos de streaming usam
   `new Channel<AppEvent>()` (`initialize`, `startAccountLogin`,
   `runPiPackageOperation`, `openTerminal`, `browserSubscribe`).
   Fora do Tauri, `initialize` devolve um `previewBootstrap` (estado de
   pré-visualização) e os outros métodos lançam erro — dá para ver a UI
   com `pnpm dev` sem Pi, mas sem funcionar.
2. **`src-tauri/src/lib.rs`, `run()`** — regista os comandos com
   `tauri::generate_handler![...]` (cerca de 80 comandos) e guarda o estado
   partilhado em `AppState` (`commands.rs`, linhas 24–29):
   `manager: Arc<ProjectManager>`, `packages: Arc<PiPackageManager>`,
   `connectors: Arc<ConnectorManager>`, `terminals: Arc<TerminalManager>`,
   mais um `ArtifactStore` separado. Os plugins ativados são
   `tauri-plugin-dialog`, `tauri-plugin-opener`,
   `tauri-plugin-window-state`, `tauri-plugin-notification` e
   `tauri-plugin-global-shortcut` (ver `Cargo.toml`, feature `desktop`).
3. **`src-tauri/src/commands.rs`** (722 linhas) — os handlers Tauri
   propriamente ditos. A maior parte só delega no `ProjectManager`
   (ex.: `send_prompt` → `manager.send_prompt(project_id, "prompt", …)`,
   `steer` → tipo `"steer"`, `follow_up` → tipo `"follow_up"`).
4. **`src/stores/app-store.ts`** (1 637 linhas) — a loja de estado do
   frontend, com `useSyncExternalStore`. Recebe `AppEvent` ordenados
   (`seq`), deteta falhas de sequência (`reduceEvent`, linhas 988–994:
   se `event.seq > lastEventSeq + 1`, marca aviso de “event gap”) e reduz
   os eventos do Pi em instantâneos imutáveis por projeto
   (`applyPiEvent`, `normalizeMessages`). A regra da base é: **não há
   Redux; o estado mutável vive no `app-store.ts`**.
5. **Tipos partilhados** — `src/lib/types.ts` (643 linhas) no frontend e
   `src-tauri/src/models.rs` (445 linhas) no Rust. Os nomes serde e os
   nomes dos argumentos Tauri têm de ser consistentes (regra do
   `AGENTS.md` da base: mudar um comando IPC mexe em `models.rs`,
   `manager.rs`, `commands.rs`, `lib.rs`, `bridge.ts`, `types.ts` e
   `app-store.ts`).
6. **Segurança IPC** — `lib.rs`, `main_webview_only()`: os comandos só são
   servidos às webviews `main` e `quick-entry`. As webviews filhas do
   painel do browser (que carregam páginas não confiáveis) não chegam aos
   comandos. A CSP está em `tauri.conf.json` e as permissões mínimas em
   `src-tauri/capabilities/default.json` (`core:default`, janela,
   `dialog:allow-open`, `opener:allow-open-url` só para `http(s)://*`,
   `window-state:default`).
7. **Arranque** — `src/main.tsx` (31 linhas) monta `app.tsx`;
   `src/app.tsx` (311 linhas) chama `appStore.initialize()` e
   `browserStore.connect()`, mostra um ecrã de arranque (“Starting Pi
   Desktop”) e, se o Pi não for compatível, um estado de configuração
   (“Pi could not be diagnosed”, com o comando
   `pnpm add -g @earendil-works/pi-coding-agent`).

### 1.3 Como o Rust fala com o Pi — RPC por JSONL sobre stdin/stdout

Não há SDK embutido nem servidor HTTP. O Rust lança o **Pi CLI instalado
no PC do utilizador** como processo filho e fala com ele por **JSONL**
(uma linha JSON por comando/evento).

Ficheiro central: **`src-tauri/src/manager.rs`** (2 395 linhas),
`ProjectManager` + `ProjectRuntime`.

- **Descoberta do Pi** — `src-tauri/src/diagnostics.rs`:
  `discover_runtime()` procura, por ordem, um caminho manual
  (`settings.pi_path`), `pi.cmd` no `PATH` (Windows), `pi` no `PATH`, e
  por fim `omp` / `oh-my-pi` só para dizer que foi detetado.
  `require_pi()` **recusa o oh-my-pi**: devolve erro explicativo. Versões
  suportadas: `SUPPORTED_PI_VERSIONS = "0.80.x and 1.0–1.8"`
  (`diagnostics.rs`, linha 258). O pacote é
  `@earendil-works/pi-coding-agent`.
- **Arranque do processo** — `manager.rs`, `spawn_runtime()`:
  `pi --mode rpc [--session <ficheiro>] --approve | --no-approve`
  (conforme a confiança do projeto), com `cwd` = pasta do projeto e
  variáveis `PI_SKIP_VERSION_CHECK=1`, `PI_TELEMETRY=0`. stdin/stdout/
  stderr por pipes. O processo é preso a um **Windows Job Object**
  (`windows_job.rs`, 99 linhas) para a árvore de processos morrer com a
  app. Há ainda `--extension` para o manifesto de conectores MCP
  (`connectors::prepare_launch`) e para a extensão do browser
  (`browser::agent_launch()`).
- **Protocolo** — `rpc_runtime()`: cada comando é um objeto JSON com um
  campo `type` e um `id` UUID gerado; escreve-se a linha no stdin do Pi
  e espera-se a resposta com o mesmo `id` (mapa `pending`, timeout
  **30 s**, `RPC_TIMEOUT`). Registos limitados a **32 MB**
  (`MAX_RPC_RECORD_BYTES`); imagens até 20 MB, 8 por prompt.
  As respostas têm a forma `{type: "response", id, success, data}`.
  Os eventos do Pi chegam pelo stdout, enquadrados por **LF** (com CR
  opcional removido) em `stdout_loop` / `BoundedLfFramer`; linhas
  inválidas ou demasiado grandes não rebentam o stream — geram um
  `ProtocolWarning`. Eventos desconhecidos de versões futuras do Pi são
  tolerados.
- **Comandos RPC usados** (vistos em `manager.rs` e `manager/qol.rs`):
  `get_state`, `get_available_models`, `get_session_stats`,
  `get_messages`, `get_command_catalog` (com fallback para
  `get_commands`), `new_session`, `switch_session`, `set_session_name`,
  `set_model`, `set_thinking_level`, `abort`, `prompt`, `steer`,
  `follow_up`, `fork`, `clone`, `get_fork_messages`,
  `extension_ui_response`. O arranque de cada runtime chama
  `bootstrap_runtime()`, que faz `get_state` + `get_available_models` +
  `get_session_stats` + catálogo de comandos e carrega a página de
  mensagens, e emite um evento `Snapshot`.
- **Eventos para o frontend** — `models.rs`, `AppEventKind`:
  `Connection`, `Snapshot`, `PiEvent`, `PiEvents` (lote),
  `ProcessExited`, `ProtocolWarning`, `ExtensionUiExpired`,
  `ResyncRequired`. A ociosidade decide-se por **`agent_settled`**, nunca
  por `agent_end` (regra explícita do `AGENTS.md` da base).
- **Vários chats por projeto** — um runtime ativo por projeto, mais até
  3 runtimes em segundo plano (`MAX_BACKGROUND_RUNTIMES_PER_PROJECT`);
  mudar de chat com um run ativo desvia o runtime atual para segundo
  plano em vez de abortar. Um “idle reaper” (a cada 30 s) para runtimes
  parados e inativos após o `idle_timeout_minutes` (por omissão 10).
  Se o Pi sair de forma inesperada, há **uma** tentativa de reinício
  após 750 ms (`restart_after_crash`).
- **Projeção / limpeza** — `src-tauri/src/projection.rs` (422 linhas):
  esconde mensagens `role: "system"` do transcript (o prompt de sistema
  do Pi, que pode ter dezenas de KB), retira o campo `messages` de
  `agent_end`, trunca saídas de ferramentas (48 KB de texto, 64 KB de
  detalhes, profundidade 8, 128 itens por coleção).

## 2. Gestão de sessões, projetos, credenciais e modelos

| Área | Ficheiros | O que faz |
| --- | --- | --- |
| Configuração da app | `src-tauri/src/config.rs` (438 linhas), `models.rs` (`AppConfig`, `AppSettings`) | `ConfigStore::load()` lê `config.json` (pasta de configuração do `directories::ProjectDirs` para `dev.pi / Pi Desktop`, ou `PI_DESKTOP_CONFIG_DIR`). Escrita atómica (ficheiro temporário + `persist`). Se o JSON for inválido, guarda cópia `config.invalid-<uuid>.json` e usa omissões com aviso. `AppConfig` guarda: `settings`, `projects`, `dismissed_notification_keys` (máx. 256), `cached_command_catalogs` (máx. 256/projeto), `cached_session_summaries` (máx. 200/projeto), `accounts`, `chat_marks`, `connectors`. `AppSettings`: tema (`system`/`light`/`dark`), `idle_timeout_minutes`, `sidebar_collapsed`, `pi_path`, `active_project_id`, `show_reasoning`, `notify_on_completion` (por omissão sim), `minimize_to_tray`, `quick_entry_shortcut` (por omissão `Ctrl+Alt+P`), `terminal_shell`. |
| Projetos | `commands.rs` (`add_project`, `remove_project`, `update_project_trust`, `activate_project`, `restart_project`, `stop_project`), `models.rs` (`ProjectRecord`: `id`, `name`, `path`, `trusted`, `active_session`, `created_at`, `last_opened_at`) | Vários projetos locais; cada um tem um `trusted` booleano — com confiança, o Pi carrega recursos locais do projeto (settings, extensões, prompts, skills, packages); sem confiança, não. A confiança **não** significa “aprovar todas as ferramentas” (o `AGENTS.md` da base insiste nisto). Para o nosso assistente, o conceito de “projeto” tem de mudar: o projeto-mãe é um só, e os filhos são temporários. |
| Sessões | `src-tauri/src/sessions.rs` (839 linhas), `session_search.rs` (332 linhas), `chat_marks.rs`, `manager/qol.rs` | **As sessões JSONL do Pi são a fonte de verdade** — a base não copia o transcript. Precedência do diretório de sessões (`project_session_dir`): 1) variável `PI_CODING_AGENT_SESSION_DIR`; 2) se o projeto for confiável, `.pi/settings.json` do projeto; 3) `~/.pi/agent/settings.json`; 4) omissão `~/.pi/agent/sessions/<caminho-do-projeto-codificado>`. `list_sessions` lê só `.jsonl` e ordena por data; `load_message_page` carrega as 200 mensagens mais recentes e pagina as antigas (índice em memória, máx. 32 ficheiros em cache). Apagar uma sessão vai para a **Reciclagem do Windows** (`trash_session`, crate `trash`) — é recuperável. Pesquisa de texto nas sessões em Rust, por páginas, sem índice permanente. Marcas (fixar/arquivar) são estado da app, não tocam nos ficheiros do Pi. Fork/clone usam o RPC do Pi e criam um novo ficheiro de sessão. |
| Credenciais e contas | `src-tauri/src/credentials.rs` (194 linhas), `accounts.rs` (1 118 linhas), `pi_login.rs` (591 linhas), `account_commands.rs` (304 linhas) | `CredentialStore` usa a crate `keyring` com o **Gestor de Credenciais do Windows** (serviço `Pi Desktop`, segundo o `README.md`; segredos com `zeroize`). Chaves de API simples por fornecedor e chaves por conta (`account:<id>`). `accounts.rs` gere perfis de conta (OAuth / chave), `launch_plan` / `LaunchPlan::apply` injeta as credenciais no ambiente do processo Pi (inclui overlays por conta), e o login corre sem consola (`pi_login.rs`). **Nunca escreve em `~/.pi/agent/auth.json`** (regra do `AGENTS.md`). |
| Modelos e fornecedores | `src-tauri/src/providers.rs` (78 linhas), `models.rs` (`PiEnvironmentReport`, `ProviderDefinition`, `ProviderCredentialStatus`), `commands.rs` (`list_models`, `set_model`, `set_thinking_level`) | `simple_key_providers()` lista ~30 fornecedores por variável de ambiente (Anthropic, OpenAI, DeepSeek, Google Gemini, Groq, Cerebras, Mistral, xAI, OpenRouter, Vercel AI Gateway, NVIDIA, Hugging Face, Fireworks, Together, Kimi, MiniMax, Xiaomi, etc.). **Não há nenhuma referência ao FreeLLMAPI** — o router gratuito tem de ser acrescentado (muito provavelmente como um fornecedor/modelo com endpoint próprio, ou por configuração do Pi). Os modelos disponíveis vêm do RPC `get_available_models`; o nível de pensamento (`off`/`minimal`/`low`/`medium`/`high`/`xhigh`/`max`) vai por `set_thinking_level`. |
| Pacotes Pi | `src-tauri/src/packages.rs` (1 186 linhas), `catalog.rs` (585 linhas), `commands.rs` (pacotes) | Instalar/remover/atualizar pacotes Pi (npm, Git, caminho local), catálogo, verificação de atualização do Pi **a pedido** (um pedido ao registo npm, nunca em segundo plano). É por aqui que entram `pi-code`, `pi-hermes-memory` e as nossas extensões (`pi-vida`, assistente-pessoal) — com `pi install …` através do Pi. |
| Conectores MCP | `src-tauri/src/connectors.rs` (1 437 linhas), `src-tauri/src/pi-extension/mcp-connectors.ts` | Registo de servidores MCP; `prepare_launch()` devolve um plano que é passado ao Pi com `--extension` + variável de manifesto, e os segredos vão por ambiente (cofre `KeyringVault`). É o mecanismo a reutilizar para carregar extensões nossas no arranque do Pi. |
| Terminal | `src-tauri/src/terminal.rs` (708 linhas), `pty.rs` (375 linhas), `windows_job.rs` | Sessões ConPTY reais (PowerShell, PowerShell 7, cmd, Git Bash) na pasta do projeto. **É funcionalidade de programador — a remover** (ver §4). |
| Alterações / diffs | `src-tauri/src/changes.rs` (1 456 linhas), `src/lib/changes.ts` | Estado e diffs do `git` do utilizador (argumentos fixos, limites de 512 KB/20 000 linhas por ficheiro, 1 000 ficheiros, 2 MB de saída). Descartar move o conteúdo para a Reciclagem e restaura a partir do `HEAD`. **Funcionalidade de programador — a remover.** |
| Artefactos / pré-visualizações | `src-tauri/src/artifacts.rs` (544 linhas), `src/lib/artifacts.ts`, `src/components/artifacts-panel.tsx` (599 linhas) | Pré-visualização de `html`/`svg`/`mermaid`/`markdown` (blocos terminados ou ficheiros escritos pelo Pi) num iframe em sandbox, servido por um protocolo próprio `pi-artifact:` com CSP estrito (sem rede, sem formulários, sem iframes aninhados; sem acesso ao IPC do Tauri nem à internet). Limites: 32 artefactos, 12 versões cada, 1 MB por versão, 8 documentos em palco. **É um padrão a reaproveitar** para mostrar documentos dentro da app (ver §5). |
| Browser embutido | `src-tauri/src/browser/` (`controller.rs` 940 linhas, `bridge.rs` 350, `mod.rs` 553), `src-tauri/resources/pi-extensions/desktop-browser/index.ts` | Webviews filhas WebView2 dentro da janela, com separadores e navegação. O Pi conduz o browser através da extensão `desktop-browser` (`browser_navigate`, `browser_read`, `browser_screenshot`, `browser_click`, `browser_type`, `browser_tabs`), por uma ponte TCP em `127.0.0.1` com porta do SO e **token aleatório por arranque** (`lib.rs`, `browser_setup`). É o mecanismo mais próximo do que queremos para “controlar apps” — mas é um browser, não o Word/LibreOffice. |
| Extensões Pi incluídas | `pi-extensions/pi-desktop-plan/` (`index.ts`, `package.json`) | Um pacote Pi pequeno que acrescenta a ferramenta `todo_write` para o painel de plano. Serve de exemplo de como empacotar uma extensão nossa. |
| Shell do SO | `src-tauri/src/desktop_shell.rs` (313 linhas), `src/quick-entry.tsx` (116 linhas) | Ícone na bandeja (tray), atalho global configurável (por omissão `Ctrl+Alt+P`), janela de entrada rápida, minimizar/fechar-para-a-bandeja, e **notificações nativas só de envio** (`tauri-plugin-notification`, `desktop_shell.rs` linha 285: `app.notification().builder().title(…).body(…).show()`), disparadas quando um run termina ou o Pi precisa de input e a janela não está ativa, com arrefecimento entre toasts. **Não há leitura de notificações, nem arranque com o SO, nem calendário, nem brilho/volume** — ver §5. |
| Loja do frontend | `src/stores/app-store.ts`, `browser-store.ts`, `terminal-store.ts`, `dock-store.ts`, `accounts-store.ts` | Ver §1.2, ponto 4. O `app-store.ts` tem 1 637 linhas e 912 linhas de testes — é o ficheiro de frontend mais pesado a adaptar. |

## 3. O que se aproveita tal como está

Lista concreta — estes ficheiros/módulos são a “programação reciclada”:

**Backend Rust (aproveitar quase sem tocar):**
- `src-tauri/src/manager.rs` + `src-tauri/src/manager/qol.rs` — ciclo de
  vida do Pi, RPC JSONL, sessões paralelas, reaper de inatividade,
  reinício após crash. É o coração da integração com o Pi.
- `src-tauri/src/diagnostics.rs` — descoberta e validação do Pi
  (`pi.cmd`, versões 0.80.x e 1.0–1.8). Aproveitar, mas rever o intervalo
  de versões quando o Pi evoluir.
- `src-tauri/src/credentials.rs` — chaves no Gestor de Credenciais do
  Windows, com `zeroize`. Aproveitar.
- `src-tauri/src/sessions.rs` + `session_search.rs` — leitura/paginação/
  pesquisa das sessões JSONL do Pi, sem copiar o transcript.
- `src-tauri/src/projection.rs` — limpeza/projeção dos eventos do Pi.
- `src-tauri/src/accounts.rs` + `pi_login.rs` + `account_commands.rs` —
  contas, login e injeção de credenciais no arranque do Pi.
- `src-tauri/src/providers.rs` — registo de fornecedores por variável de
  ambiente (acrescentar o FreeLLMAPI aqui ou ao lado).
- `src-tauri/src/packages.rs` + `catalog.rs` — instalar/gerir pacotes Pi
  (é por aqui que entram `pi-code`, `pi-hermes-memory`, `pi-vida`).
- `src-tauri/src/connectors.rs` — conectores MCP e `prepare_launch()`
  (mecanismo para injetar extensões no arranque do Pi).
- `src-tauri/src/windows_job.rs` — limpeza da árvore de processos no
  Windows.
- `src-tauri/src/config.rs` — **aproveitar o padrão, não o conteúdo**:
  escrita atómica, recuperação de JSON inválido, limites. Os campos
  (`projects`, `cached_command_catalogs`, …) mudam para o nosso modelo.
- `src-tauri/src/artifacts.rs` — protocolo `pi-artifact:` e sandbox de
  pré-visualização; padrão a reutilizar para documentos dentro da app.
- `src-tauri/src/desktop_shell.rs` — **aproveitar em parte**: o plugin de
  notificações e o atalho global servem de base; a bandeja pode ficar
  como alternativa à mascote flutuante, mas não é a mascote.
- `src-tauri/src/browser/` + `src-tauri/resources/pi-extensions/desktop-browser/`
  — aproveitar o **mecanismo** (ponte loopback + token + extensão Pi),
  não o painel de browser em si.
- `pi-extensions/pi-desktop-plan/` — exemplo de pacote de extensão Pi.

**Fronteira e tipos (aproveitar o padrão, adaptar os conteúdos):**
- `src/lib/bridge.ts` — o objeto `desktop` tipado; acrescentar os nossos
  comandos (tarefas, lembretes, eventos, SQLite, mascote, onboarding)
  pelo mesmo padrão (comando em `models.rs` → `manager`/novo módulo →
  `commands.rs` → `lib.rs` → `bridge.ts` → `types.ts` → `app-store.ts`).
- `src-tauri/src/models.rs` — estruturas `AppEvent`, `AppEventKind`,
  `BootstrapState`, `SessionSummary`, `SessionPage`; acrescentar os
  nossos modelos.
- `src/lib/types.ts` + `src/stores/app-store.ts` — o padrão
  `useSyncExternalStore` + `reduceEvent` com deteção de falhas de
  sequência. O conteúdo (projetos/sessões) muda para o nosso modelo
  (um projeto-mãe + tarefas/eventos).
- `src-tauri/src/lib.rs` — o `run()` e o registo de comandos; a guarda
  `main_webview_only()` deve manter-se.

**Frontend (aproveitar com adaptação forte):**
- `src/components/conversation.tsx` (358 linhas),
  `message-item.tsx`, `tool-card.tsx`, `composer.tsx` (657 linhas),
  `lazy-markdown.tsx`, `markdown-body.tsx` — a base do chat e do
  compositor. Precisam de ser simplificados (ver §4): tirar comandos
  `/`, menções `@ficheiro`, cartões de ferramentas de código, e pôr a
  linguagem simples.
- `src/components/extension-dialog.tsx` — diálogos de extensão do Pi
  (select/confirm/input); a nossa app precisa disto para confirmações.
- `src/components/settings-dialog.tsx` (332 linhas) e
  `accounts-settings.tsx`, `connectors-settings.tsx` — o **padrão** de
  configurações; o conteúdo muda para o nosso onboarding/configuração
  simples.
- `src/components/model-picker.tsx` — seletor de modelo/fornecedor;
  adaptar ao FreeLLMAPI.
- `src/components/ui/` (button, dialog, exit-presence) — primitivas
  Radix reutilizáveis.
- `src/lib/motion.ts`, `motion-features.ts`, `docs/design-motion.md` —
  tokens de movimento; a base proíbe animar tokens individuais e
  animações contínuas em idle — os sprites da mascote têm de respeitar
  isto (ou justificar a exceção).
- Testes: `src/stores/app-store.test.ts` (912 linhas) e os testes Rust
  em cada ficheiro são o padrão a seguir para regressões.

## 4. O que se substitui ou se tira

A interface da base é para programadores. Vai fora ou é refeita:

| O que é | Ficheiros | Destino |
| --- | --- | --- |
| Shell da app (barra de título, sidebar, workspace, dock) | `src/app.tsx`, `src/components/title-bar.tsx`, `src/components/workspace-header.tsx`, `src/components/sidebar.tsx` (473 linhas), `src/components/dock.tsx` (218 linhas), `src/stores/dock-store.ts`, `src/components/pi-mark.tsx` (ecrã de arranque) | **Substituir pela nossa shell**: arranque só com mascote + caixa de texto + botão live; chat no centro; mascote pequena no topo durante a conversa; painel à direita só quando pedido; sem sidebar sempre visível. |
| Sidebar de projetos e sessões | `src/components/sidebar.tsx`, `session-row.tsx`, `session-search-results.tsx`, `src/components/command-palette.tsx` (atalho `Ctrl+K`), `src/stores/app-store.ts` (parte de projetos) | **Tirar.** O nosso modelo não é “vários projetos de código”: é um projeto-mãe persistente + filhos temporários. A lista de chats do Pi não é a navegação da app. |
| Terminal embutido | `src/components/terminal-panel.tsx` (417 linhas), `terminal-actions.test.tsx`, `src/stores/terminal-store.ts` (314 linhas), `src-tauri/src/terminal.rs`, `src-tauri/src/pty.rs`, `src-tauri/src/windows_job.rs` (só a parte do terminal) | **Tirar tudo.** A nossa app não mostra um terminal ao utilizador. (Manter `windows_job.rs` para o processo Pi, não para terminais.) |
| Painel de alterações / diffs de git | `src/components/changes-panel.tsx` (670 linhas), `src/lib/changes.ts`, `src-tauri/src/changes.rs` | **Tirar tudo.** É ferramenta de código. |
| Painel do browser | `src/components/browser-panel.tsx` (288 linhas), `src/stores/browser-store.ts` | **Tirar como painel de programador.** O mecanismo Rust (`src-tauri/src/browser/`) pode ficar para uso do agente, sem painel visível — a decidir. |
| Gestão de pacotes Pi (UI) | `src/components/package-manager-dialog.tsx` (717 linhas) | **Tirar a UI.** O backend (`packages.rs`) fica; a instalação de pacotes passa a ser feita pelo assistente ou nas configurações simples. |
| Painel de artefactos de código | `src/components/artifacts-panel.tsx` (599 linhas), `artifacts-host.tsx`, `src/lib/artifacts.ts`, `artifact-documents.ts` | **Substituir** pelo nosso painel de documentos/ficheiros (modelo DeepSeek Harness: converter e mostrar dentro da app). O backend `artifacts.rs` reaproveita-se. |
| Comandos de programador | `src/lib/slash-commands.ts`, `src/lib/mentions.ts`, `src/lib/subagents.ts`, `src/components/subagent-card.tsx`, `src/components/tool-card.tsx` (parte de código), `src/components/context-files-dialog.tsx` (editar `AGENTS.md`/`CLAUDE.md`/`SYSTEM.md`) | **Tirar ou simplificar radicalmente.** O utilizador fala em linguagem natural; não há `/`, nem `@ficheiro`, nem edição de ficheiros de contexto do Pi na UI. |
| Configurações de programador | `src/components/settings-dialog.tsx` (conteúdo), `desktop-settings.tsx`, `connectors-settings.tsx` (583 linhas), `accounts-settings.tsx` | **Substituir** por configurações simples + onboarding (nome, tom, voz, língua, permissões, o que pode fazer sozinho). |
| Estilo visual | `src/styles.css` (tokens monocromáticos, fonte monospace `JetBrains Mono`/`Cascadia Mono`, 12 px, sem sombras nem gradientes, “terminal-esque”) | **Substituir** pelos nossos tokens: fundo claro, texto escuro, verde de destaque, modo escuro; tipografia legível para qualquer pessoa. O ficheiro `docs/design-motion.md` pode servir de referência, mas os tokens mudam. |
| `quick-entry.tsx` | Janela de entrada rápida (`Ctrl+Alt+P`) | **Adaptar**: pode ser a base da interação rápida da mascote flutuante — mas a mascote flutuante é outra coisa (ver §5). |

## 5. O que falta na base para o nosso assistente — e onde se encaixa

Nada disto existe na base (verificado por pesquisa de `sqlite`, `rusqlite`,
`autostart`, `calendar`, `brightness` em `src/` e `src-tauri/` — sem
resultados):

1. **SQLite dentro da app** — não há nenhuma dependência de SQLite
   (`Cargo.toml` não tem `rusqlite` nem `sqlx`). **Encaixe:** novo módulo
   Rust, ex. `src-tauri/src/sqlite.rs` (ou `store.rs`), com a dependência
   `rusqlite` (a confirmar na altura), um ficheiro único na pasta de
   dados da app, tabelas `tarefas`, `lembretes`, `eventos`. Novos comandos
   Tauri (`criar_tarefa`, `listar_tarefas`, `concluir_tarefa`, …) em
   `commands.rs`, registados em `lib.rs`, expostos em `bridge.ts`.
   O Pi chega aos dados **pela app** (API interna), não por servidor —
   o que está conforme a nossa decisão (sem PocketBase, sem porta).
   Atenção à regra da base: “não introduzir uma segunda base de dados de
   conversas” — o SQLite é para tarefas/eventos, não para copiar o
   transcript do Pi.
2. **Extensão `pi-vida`** — não existe. **Encaixe:** pacote/extensão Pi
   (como `pi-extensions/pi-desktop-plan/`), carregado no arranque do Pi.
   Em `manager.rs`, `spawn_runtime()` já aceita vários `--extension`
   (conectores MCP e browser); a `pi-vida` entra pelo mesmo mecanismo.
   Conteúdo ao iniciar: quem ele é, quem és tu, memória rápida, tarefas
   do dia, regras, o que ficou a meio; memória vetorial só quando precisa.
3. **Notificações — ler (e não só enviar)** — o plugin
   `tauri-plugin-notification` já está ligado, mas só é usado para
   **enviar** toasts de conclusão/input (`desktop_shell.rs`, linha 285).
   Não há leitura de notificações do SO. **Encaixe:** novo módulo Rust
   (ou plugin Tauri) para ler notificações do Windows; é a função 3 da
   nossa ordem de APIs do SO.
4. **Calendário (ler e criar)** — não existe. **Encaixe:** novo módulo
   Rust / comandos Tauri; a fonte de eventos é o SQLite (`eventos`) e,
   se for preciso, o calendário do SO. É a função 2 da ordem.
5. **Brilho, volume, “não incomodar”, estado do PC, energia** — não
   existem. **Encaixe:** novos comandos Tauri em Rust (APIs do Windows);
   energia sempre com confirmação.
6. **Arranque com o SO** — não existe nenhum plugin de autostart
   (`Cargo.toml` não tem `tauri-plugin-autostart`). **Encaixe:**
   acrescentar `tauri-plugin-autostart` (ou registo no Windows) e uma
   opção nas configurações: opcional, ligado por defeito.
7. **Mascote e sprites 2D** — não existem (só o `PiMark`, um logótipo
   estático). **Encaixe:** novos componentes React (mascote no centro ao
   abrir; pequena no topo durante a conversa) + ficheiros de sprites
   (5 animações confirmadas: parada, a falar, a ouvir, a pensar, feliz a
   cumprimentar) servidos como recursos da app. A mascote v3 está em
   `~/workspace/assistente-pessoal/mascote/`.
8. **Mascote flutuante no ambiente de trabalho** — não existe. A base tem
   bandeja (tray) e janela de entrada rápida (`quick-entry`), que são o
   ponto de partida mais próximo, mas uma mascote flutuante sempre
   visível é outra janela Tauri (pequena, sem moldura, sempre por cima).
   **Encaixe:** nova janela em `tauri.conf.json` + `desktop_shell.rs`,
   com voz e caixa de texto.
9. **Onboarding / configuração inicial** — não existe. A base tem um
   ecrã de configuração só quando o Pi falta ou não há projeto.
   **Encaixe:** novo fluxo React (boas-vindas, nome do utilizador, nome
   do assistente, tom, voz, língua, permissões, o que pode fazer sozinho)
   antes do primeiro chat; as escolhas vão para a configuração
   (nome/tom/voz por utilizador, não fixos).
10. **Lembretes com o Pi fechado** — não existe. A base só notifica
    quando um run termina. **Encaixe:** o nosso script de lembretes tem
    de passar a ler a tabela `tarefas` do SQLite (em vez de
    `tarefas.json`); o Agendador de Tarefas do Windows continua a ser o
    mecanismo fora da app.
11. **Memória (pi-hermes-memory + vetorial)** — não existe na base.
    **Encaixe:** pacotes Pi instalados por `packages.rs`
    (`pi install npm:pi-hermes-memory`, `pi-code`); a parte vetorial
    (SQLite + sqlite-vec, embeddings `bge-m3` via FreeLLMAPI) é uma
    extensão nova.
12. **FreeLLMAPI como router** — não existe. `providers.rs` só conhece
    fornecedores por chave de API. **Encaixe:** acrescentar o router
    (endpoint local `http://localhost:3001/v1`) como fornecedor/modelo
    ou por configuração do Pi; a família de embeddings tem de ficar fixa.
13. **Programas embutidos (explorador, Word, música/vídeo, Excel,
    PowerPoint, PDF, bloco de notas)** — não existem como tal. O que há
    de mais próximo é o protocolo `pi-artifact:` (pré-visualizações
    HTML/SVG/Mermaid/Markdown) e o browser embutido. **Encaixe:** novo
    painel à direita (o nosso “dock”, mas para documentos/ficheiros) com
    o modelo DeepSeek Harness — converter documentos Office para PDF e
    mostrar dentro da app, com LibreOffice por baixo; leitor local de
    música/vídeo só com ficheiros do PC.
14. **Modo live (voz)** — não existe nada de microfone, STT ou TTS na
    base. **Encaixe:** a decidir (plugin Tauri ou serviço local); o
    botão live já está previsto na interface, mas a voz é um bloco novo.
15. **Regras de confirmação e “o que nunca guardar”** — não existem como
    regras da app. A base tem confiança de projeto e aprovação de
    ferramentas do Pi, que não é a mesma coisa. **Encaixe:** regras no
    `pi-vida` + na configuração, aplicadas antes de ações destrutivas /
    envio / gastos / energia.

## 6. Riscos e limites

1. **Versão de pré-visualização.** É a v0.2.0, e o próprio `README.md`
   diz: “Pi Desktop 0.2.0 is a preview release.” O `CHANGELOG.md` tem uma
   secção “Unreleased” longa — o projeto muda depressa. Se clonarmos e
   adaptarmos, ficamos com uma fotografia de 2026-12-09; atualizações
   futuras da base têm de ser trazidas à mão (não há atualizador).
2. **Instalador não assinado.** “The Windows installer is not yet
   Authenticode-signed and may trigger an unknown-publisher warning”
   (`README.md`). O SmartScreen vai avisar. Isto afeta também a nossa
   app se não arranjarmos assinatura.
3. **Projeto pequeno, um só autor.** Autor `Inas1234`
   (`package.json`, `Cargo.toml`). Não há garantia de manutenção a longo
   prazo — mais uma razão para reciclar o código (ficamos com ele) em vez
   de depender do projeto a montante.
4. **Pi não incluído e versão presa.** A app usa o Pi instalado no PC
   (`pi.cmd`, `@earendil-works/pi-coding-agent`); sem Pi instalado, a
   app só mostra o ecrã de configuração. E só aceita Pi **0.80.x e
   1.0–1.8** (`diagnostics.rs`, linha 258) — uma versão mais recente do
   Pi pode ser recusada até a base ser atualizada.
5. **Oh-my-pi explicitamente recusado.** `require_pi()` devolve erro se
   só houver OMP instalado. O nosso plano tinha o OMP como segundo motor
   para tarefas pesadas — **com esta base, o OMP não arranca**. Se o OMP
   for preciso, é preciso outro caminho (ou aceitar Pi só).
6. **Só Windows como alvo empacotado.** A base diz “Windows 10/11 x64 is
   the only packaged v1 target” (`AGENTS.md`). Para o Samuel está bem
   (o PC dele é Windows), mas não há pacote macOS/Linux nesta base.
7. **Dependências de construção no Windows.** Para construir é preciso
   Rust ≥ 1.88 com linker do Windows (MSVC / Windows SDK), pnpm 10.10,
   Node.js (para o Pi e para o frontend), WebView2 (já vem no Windows
   10/11). O `AGENTS.md` da base proíbe npm/Yarn — só pnpm.
8. **Sem telemetria nem atualizador** (`AGENTS.md`: “No telemetry,
   analytics, or automatic updater”). É bom para privacidade, mas
   significa que as atualizações da nossa app também têm de ser pensadas
   (instalador novo, sem auto-update).
9. **Limites de segurança a respeitar ao adaptar.** CSP restrita,
   `main_webview_only()`, segredos só no Gestor de Credenciais (nunca
   em `config.json` nem em logs), caminhos validados em Rust antes de
   agir, sem execução arbitrária de shell a partir do frontend. Ao
   acrescentar o SQLite e as APIs do SO, não relaxar estas regras.
10. **Limites de escala da base.** Registos RPC de 32 MB, imagens de
    20 MB (8 por prompt), transcript inicial de 200 mensagens, 3
    runtimes em segundo plano, timeout RPC de 30 s. São limites
    razoáveis para um assistente pessoal, mas convém conhecê-los antes
    de pedir ao Pi tarefas muito longas.
11. **A interface de programador está entranhada.** A sidebar, o dock,
    o terminal e as alterações não são só componentes — o
    `app-store.ts` (1 637 linhas) e os `AppSettings`/`AppConfig` assumem
    o modelo “vários projetos de código”. Substituir a UI é um trabalho
    de fundo, não só trocar CSS. O plano deve prever: primeiro adaptar o
    modelo de estado (um projeto-mãe + tarefas/eventos), só depois
    redesenhar os componentes.
12. **O que este estudo NÃO verificou.** Não se correu nenhum comando de
    construção nem teste (não era pedido); não se confirmou que a base
    compila neste ambiente nem no PC do Samuel; não se testou o Pi real
    (não está instalado aqui). Tudo acima vem da leitura do código.

## Conclusão

A base serve para o que o Samuel pediu: **reciclar a programação e criar
uma interface nova.** O que se recicla é o essencial e o mais difícil de
fazer bem — o ciclo de vida do Pi, o RPC JSONL, as sessões, as credenciais
e a fronteira Tauri tipada. O que se tira é a interface de programador
inteira (sidebar, terminal, diffs, dock de código). O que falta é tudo o
que faz do Pi um assistente pessoal: SQLite, `pi-vida`, memória,
notificações/calendário, mascote, onboarding e modo live.

Ordem de trabalho sugerida (a confirmar pelo Samuel):
1. Adaptar o modelo de estado e a configuração (projeto-mãe, SQLite,
   `pi-vida`) mantendo o `manager.rs` intacto.
2. Interface nova mínima (mascote + chat + caixa de texto + botão live)
   por cima da base, com as skills de design.
3. Tarefas/lembretes/eventos no SQLite e lembretes com o Pi fechado.
4. APIs do SO e programas embutidos, pela ordem já definida.

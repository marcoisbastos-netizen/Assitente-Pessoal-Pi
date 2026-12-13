import { isTauri } from "@tauri-apps/api/core";
import { listen } from "@tauri-apps/api/event";
import { open } from "@tauri-apps/plugin-dialog";
import {
  AlertTriangle,
  FolderOpen,
  Info,
  LoaderCircle,
  Mic,
  Moon,
  PanelRight,
  RefreshCw,
  Settings,
  Sun,
} from "lucide-react";
import { LazyMotion, MotionConfig } from "motion/react";
import { lazy, Suspense, useEffect, useState } from "react";

import mascote from "@/assets/mascote.webp";
import { ArtifactsHost } from "@/components/artifacts-host";
import { AssistenteNav, type AssistenteSection } from "@/components/assistente-nav";
import { Composer } from "@/components/composer";
import { ConfiguracaoInicial } from "@/components/configuracao-inicial";
import { ConfiguracoesPanel } from "@/components/configuracoes-panel";
import { Conversation } from "@/components/conversation";
import { Dock } from "@/components/dock";
import { ExtensionDialog } from "@/components/extension-dialog";
import { LiveCard } from "@/components/live-card";
import { BibliotecaPanel, FeedPanel, IdeiasPanel, ObjetivosPanel } from "@/components/secoes-panel";
import { TitleBar } from "@/components/title-bar";
import { Button } from "@/components/ui/button";
import { ExitPresence } from "@/components/ui/exit-presence";
import { desktop } from "@/lib/bridge";
import { MODO_PROGRAMADOR } from "@/lib/modo-programador";
import { setupHeadline } from "@/lib/runtime";
import { appStore, useAppStore } from "@/stores/app-store";
import { browserStore } from "@/stores/browser-store";
import { dockStore, handleDockShortcut, useDockStore } from "@/stores/dock-store";

const SettingsDialog = lazy(() =>
  import("@/components/settings-dialog").then((module) => ({ default: module.SettingsDialog })),
);
const CommandPalette = lazy(() =>
  import("@/components/command-palette").then((module) => ({ default: module.CommandPalette })),
);
const ShortcutHelp = lazy(() =>
  import("@/components/shortcut-help").then((module) => ({ default: module.ShortcutHelp })),
);
const ContextFilesDialog = lazy(() =>
  import("@/components/context-files-dialog").then((module) => ({
    default: module.ContextFilesDialog,
  })),
);
const PackageManagerDialog = lazy(() =>
  import("@/components/package-manager-dialog").then((module) => ({
    default: module.PackageManagerDialog,
  })),
);

export default function App() {
  const snapshot = useAppStore((value) => value);
  const [quickPath, setQuickPath] = useState<string | null>(null);
  const [section, setSection] = useState<AssistenteSection>("conversa");
  // Modo live pré-definido (v6): o cartão abre com a app.
  const [liveOpen, setLiveOpen] = useState(true);
  const dockOpen = useDockStore((value) => value.open);
  const project = snapshot.projects.find((item) => item.id === snapshot.activeProjectId);
  const runtime = project ? snapshot.runtimes[project.id] : undefined;
  // The Changes and Artifacts tabs need a project Pi can run in; the Browser tab does not.
  const usable =
    snapshot.environment?.compatible && project && runtime ? { project, runtime } : null;
  useEffect(() => {
    void appStore.initialize();
    // O Browser da base está escondido: nem ligamos os eventos dele,
    // para nunca abrir sozinho na cara do assistente.
    if (MODO_PROGRAMADOR) void browserStore.connect();
    const abrirConfig = () => setSection("configuracoes");
    const abrirConversa = () => setSection("conversa");
    window.addEventListener("assistente:configuracoes", abrirConfig);
    window.addEventListener("assistente:conversa", abrirConversa);
    return () => {
      window.removeEventListener("assistente:configuracoes", abrirConfig);
      window.removeEventListener("assistente:conversa", abrirConversa);
    };
  }, []);

  useEffect(() => {
    document.title = runtime?.extensionTitle || "Assistente Pessoal";
  }, [runtime?.extensionTitle]);

  useEffect(() => {
    function shortcut(event: KeyboardEvent) {
      if (handleDockShortcut(event)) return;
      if (event.ctrlKey && event.key.toLowerCase() === "b") {
        event.preventDefault();
        void appStore.toggleSidebar();
      }
      if (MODO_PROGRAMADOR && event.ctrlKey && event.key.toLowerCase() === "k") {
        event.preventDefault();
        appStore.setCommandPaletteOpen(true);
      }
      if (event.ctrlKey && event.key.toLowerCase() === "l") {
        event.preventDefault();
        window.dispatchEvent(new Event("pi:model-picker"));
      }
      if (event.ctrlKey && !event.shiftKey && event.key.toLowerCase() === "n") {
        event.preventDefault();
        const projectId = appStore.getSnapshot().activeProjectId;
        if (projectId) void appStore.newSession(projectId);
      }
      if (MODO_PROGRAMADOR && event.ctrlKey && event.key === "/") {
        event.preventDefault();
        appStore.setShortcutsOpen(!appStore.getSnapshot().shortcutsOpen);
      }
      if (event.ctrlKey && event.key === ",") {
        event.preventDefault();
        setSection("configuracoes");
      }
    }
    window.addEventListener("keydown", shortcut);
    return () => window.removeEventListener("keydown", shortcut);
  }, []);

  // Events from the tray menu and the global quick-entry window.
  useEffect(() => {
    if (!isTauri()) return;
    const stops: Array<() => void> = [];
    let disposed = false;
    const keep = (stop: () => void) => {
      if (disposed) stop();
      else stops.push(stop);
    };
    void listen<{ text: string; newChat: boolean }>("quick-entry", (event) => {
      void appStore.quickEntry(event.payload.text, event.payload.newChat);
    })
      .then(keep)
      .catch(() => undefined);
    void listen<{ action: string }>("desktop-action", (event) => {
      const projectId = appStore.getSnapshot().activeProjectId;
      if (event.payload.action === "new-chat" && projectId) {
        void appStore.newSession(projectId);
        window.dispatchEvent(new Event("pi:focus-composer"));
      }
    })
      .then(keep)
      .catch(() => undefined);
    return () => {
      disposed = true;
      for (const stop of stops) stop();
    };
  }, []);

  /** Voz live: envia a fala transcrita ao Pi pelo chat existente e
   * espera a resposta completa (agent_settled) para a ler em voz alta. */
  async function conversarPorVoz(texto: string): Promise<string> {
    const inicial = appStore.getSnapshot();
    const projectId = inicial.activeProjectId;
    const runtimeInicial = projectId ? inicial.runtimes[projectId] : undefined;
    if (!projectId || !runtimeInicial) {
      throw new Error("Abre primeiro uma conversa com o Pi, depois fala comigo.");
    }
    const antes = new Set(runtimeInicial.messages.map((item) => item.id));
    await appStore.send(projectId, texto, [], runtimeInicial.isStreaming ? "follow_up" : "prompt");
    const limite = Date.now() + 240_000;
    while (Date.now() < limite) {
      await new Promise((resolve) => window.setTimeout(resolve, 400));
      const atual = appStore.getSnapshot().runtimes[projectId];
      if (!atual) break;
      const novas = atual.messages.filter(
        (item) => item.type === "message" && item.role === "assistant" && !antes.has(item.id),
      );
      const ultima = novas[novas.length - 1];
      if (ultima?.type === "message" && ultima.error) {
        throw new Error(`O Pi não conseguiu responder: ${ultima.error}`);
      }
      if (atual.isSettled && ultima?.type === "message" && ultima.complete && ultima.text.trim()) {
        return ultima.text;
      }
    }
    throw new Error("O Pi demorou demasiado a responder. A resposta pode aparecer no chat.");
  }

  async function chooseFirstProject() {
    const selected = await open({
      directory: true,
      multiple: false,
      title: "Escolher a pasta do assistente",
    });
    if (typeof selected === "string") setQuickPath(selected);
  }

  if (snapshot.loading) {
    return (
      <div className="splash assistente-splash">
        <img src={mascote} alt="" className="assistente-splash-mascot" />
        <LoaderCircle className="spin" size={20} />
        <span>A abrir o teu assistente…</span>
      </div>
    );
  }

  const dark =
    snapshot.settings.theme === "dark" ||
    (snapshot.settings.theme === "system" &&
      typeof matchMedia !== "undefined" &&
      matchMedia("(prefers-color-scheme: dark)").matches);
  const piWorking = Boolean(runtime?.isStreaming || (runtime && !runtime.isSettled));

  return (
    <LazyMotion
      features={() => import("@/lib/motion-features").then((module) => module.default)}
      strict
    >
      <MotionConfig reducedMotion="user">
        <div className="app-shell assistente">
          <TitleBar />
          <div className="app-body">
            {snapshot.sidebarOpen && (
              <AssistenteNav
                section={section}
                onSection={setSection}
                onNewChat={() => {
                  setSection("conversa");
                  const projectId = appStore.getSnapshot().activeProjectId;
                  if (projectId) void appStore.newSession(projectId);
                }}
              />
            )}
            <main className="workspace assistente-main">
              <div className="assistente-topbar">
                <div className="assistente-mini">
                  {snapshot.settings.mostrarMascote !== false && <img src={mascote} alt="" />}
                  <span>{piWorking ? "A pensar…" : "Estou aqui"}</span>
                </div>
                <div className="assistente-top-actions">
                  <button
                    type="button"
                    aria-label="Modo live"
                    title="Modo live"
                    onClick={() => setLiveOpen((value) => !value)}
                  >
                    <Mic size={22} aria-hidden />
                  </button>
                  <button
                    type="button"
                    aria-label={dark ? "Modo claro" : "Modo escuro"}
                    title={dark ? "Modo claro" : "Modo escuro"}
                    onClick={() => void appStore.updateSettings({ theme: dark ? "light" : "dark" })}
                  >
                    {dark ? <Sun size={22} aria-hidden /> : <Moon size={22} aria-hidden />}
                  </button>
                  <button
                    type="button"
                    aria-label="Painel Hoje"
                    title="Painel (Hoje, Tarefas, Ficheiros…)"
                    onClick={() => dockStore.toggle("hoje")}
                  >
                    <PanelRight size={22} aria-hidden />
                  </button>
                </div>
              </div>
              {snapshot.settings.configuracaoInicialFeita === false ? (
                <ConfiguracaoInicial onConfiguracoes={() => setSection("configuracoes")} />
              ) : section === "configuracoes" ? (
                <ConfiguracoesPanel />
              ) : section === "feed" ? (
                <FeedPanel />
              ) : section === "ideias" ? (
                <IdeiasPanel />
              ) : section === "objetivos" ? (
                <ObjetivosPanel />
              ) : section === "biblioteca" ? (
                <BibliotecaPanel />
              ) : !snapshot.environment?.compatible ? (
                <div className="setup-state">
                  <img src={mascote} alt="" className="assistente-setup-mascot" />
                  <h1>{setupHeadline(snapshot.environment)}</h1>
                  <p>{snapshot.environment?.message ?? "Pi could not be diagnosed."}</p>
                  <p>
                    O motor do assistente vem dentro da app. Se isto aparecer, reinstala a app e
                    volta a abrir.
                  </p>
                  <div>
                    <Button variant="primary" onClick={() => setSection("configuracoes")}>
                      <Settings size={16} /> Abrir configurações
                    </Button>
                    <Button onClick={() => window.location.reload()}>
                      <RefreshCw size={16} /> Verificar outra vez
                    </Button>
                  </div>
                </div>
              ) : !project || !runtime ? (
                <div className="setup-state">
                  <img src={mascote} alt="" className="assistente-setup-mascot" />
                  <h1>
                    Olá
                    {snapshot.settings.nomeUtilizador
                      ? `, ${snapshot.settings.nomeUtilizador}`
                      : ""}
                    . O que precisas hoje?
                  </h1>
                  <p>
                    Escolhe a pasta onde o assistente vai trabalhar — por exemplo a pasta
                    “Assistente Pessoal” na tua pasta de utilizador. Tu decides se os recursos
                    locais do Pi nessa pasta são de confiança.
                  </p>
                  <Button variant="primary" onClick={() => void chooseFirstProject()}>
                    <FolderOpen size={16} /> Escolher pasta
                  </Button>
                  {quickPath && (
                    <div className="quick-trust">
                      <code>{quickPath}</code>
                      <p>
                        Permitir ao Pi carregar definições, extensões e pacotes locais desta pasta?
                      </p>
                      <div>
                        <Button
                          onClick={() => {
                            void appStore.addProject(quickPath, false);
                            setQuickPath(null);
                          }}
                        >
                          Abrir restrito
                        </Button>
                        <Button
                          variant="primary"
                          onClick={() => {
                            void appStore.addProject(quickPath, true);
                            setQuickPath(null);
                          }}
                        >
                          Confiar e abrir
                        </Button>
                      </div>
                    </div>
                  )}
                </div>
              ) : (
                <>
                  {runtime.connection === "error" && (
                    <div className="connection-error">
                      <span>{runtime.connectionMessage}</span>
                      <Button size="sm" onClick={() => void desktop.restartProject(project.id)}>
                        <RefreshCw size={14} /> Reiniciar
                      </Button>
                    </div>
                  )}
                  <Conversation
                    key={project.id}
                    project={project}
                    runtime={runtime}
                    showReasoning={snapshot.settings.showReasoning}
                  />
                  <Composer project={project} runtime={runtime} />
                  <ExtensionDialog
                    projectId={project.id}
                    request={runtime.extensionRequests[0] ?? null}
                  />
                </>
              )}
              <LiveCard
                open={liveOpen}
                piWorking={piWorking}
                onClose={() => setLiveOpen(false)}
                onConversar={conversarPorVoz}
              />
            </main>
            {MODO_PROGRAMADOR && usable && (
              <ArtifactsHost project={usable.project} runtime={usable.runtime} />
            )}
            {dockOpen && <Dock project={usable?.project} runtime={usable?.runtime} />}
          </div>
          {snapshot.error && (
            <button type="button" className="app-toast error" onClick={() => appStore.clearError()}>
              <AlertTriangle size={14} />
              <span>{snapshot.error}</span>
              <small>Dismiss</small>
            </button>
          )}
          {snapshot.notice && (
            <button type="button" className="app-toast info" onClick={() => appStore.clearNotice()}>
              <Info size={14} aria-hidden />
              <span>{snapshot.notice}</span>
              <small>Dismiss</small>
            </button>
          )}
          {project && runtime?.notifications[0] && (
            <button
              type="button"
              className={`app-toast ${runtime.notifications[0].tone}`}
              onClick={() => void appStore.dismissNotification(runtime.notifications[0].key)}
            >
              <span>{runtime.notifications[0].message}</span>
              <small>Dismiss</small>
            </button>
          )}
          <Suspense fallback={null}>
            {MODO_PROGRAMADOR && (
              <>
                <ExitPresence open={snapshot.settingsOpen}>
                  <SettingsDialog />
                </ExitPresence>
                <ExitPresence open={snapshot.commandPaletteOpen}>
                  <CommandPalette />
                </ExitPresence>
                {project && (
                  <ExitPresence open={snapshot.packagesOpen}>
                    <PackageManagerDialog project={project} />
                  </ExitPresence>
                )}
                <ExitPresence open={Boolean(snapshot.shortcutsOpen)}>
                  <ShortcutHelp />
                </ExitPresence>
                {project && (
                  <ExitPresence open={Boolean(snapshot.contextFilesOpen)}>
                    <ContextFilesDialog project={project} />
                  </ExitPresence>
                )}
              </>
            )}
          </Suspense>
        </div>
      </MotionConfig>
    </LazyMotion>
  );
}

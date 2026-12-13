import { useEffect, useState } from "react";

import mascote from "@/assets/mascote.webp";
import { ConfortoSettings } from "@/components/conforto-settings";
import { DesktopSettings } from "@/components/desktop-settings";
import { EnergiaSettings } from "@/components/energia-settings";
import { FeedSettings } from "@/components/feed-settings";
import { MemoriaSettings } from "@/components/memoria-settings";
import { ProviderCredentials } from "@/components/provider-credentials";
import { Button } from "@/components/ui/button";
import { VozSettings } from "@/components/voz-settings";
import { desktop } from "@/lib/bridge";
import type { Theme } from "@/lib/types";
import { appStore, useAppStore } from "@/stores/app-store";

const PERMISSOES: { id: string; rotulo: string; ajuda: string }[] = [
  {
    id: "criar_tarefas",
    rotulo: "Criar tarefas, lembretes e eventos",
    ajuda: "Sem perguntar primeiro.",
  },
  {
    id: "abrir_ficheiros",
    rotulo: "Ler, procurar e abrir ficheiros",
    ajuda: "Só dentro da tua pasta.",
  },
  {
    id: "tocar_media",
    rotulo: "Tocar música e vídeo local",
    ajuda: "Ficheiros do PC, nada online.",
  },
  {
    id: "ajustar_brilho_volume",
    rotulo: "Ajustar brilho e volume",
    ajuda: "Quando o ecrã/sistema suporta.",
  },
];

const CONFIRMA_SEMPRE = [
  "Apagar ficheiros, pastas ou tarefas",
  "Enviar mensagens ou publicar em teu nome",
  "Gastar dinheiro, comprar ou subscrever",
  "Bloquear, suspender ou desligar o PC",
  "Mudar configurações do sistema",
  "Partilhar os teus dados com a internet ou outras pessoas",
];

/**
 * Aba Configurações: ambiente visual para configurar o assistente sem
 * mexer em código. Reutiliza definições e credenciais da base — nada
 * de sistema paralelo, nada de chaves em texto simples.
 */
export function ConfiguracoesPanel() {
  const settings = useAppStore((snapshot) => snapshot.settings);
  const project = useAppStore((snapshot) =>
    snapshot.projects.find((item) => item.id === snapshot.activeProjectId),
  );
  const runtime = useAppStore((snapshot) =>
    snapshot.activeProjectId ? snapshot.runtimes[snapshot.activeProjectId] : undefined,
  );
  const [nome, setNome] = useState(settings.nomeAssistente ?? "Assistente");
  const [arranque, setArranque] = useState<boolean | null>(null);
  const [erro, setErro] = useState<string | null>(null);

  useEffect(() => setNome(settings.nomeAssistente ?? "Assistente"), [settings.nomeAssistente]);
  useEffect(() => {
    void appStore.refreshProviders();
    desktop
      .obterArranque()
      .then(setArranque)
      .catch(() => setArranque(null));
  }, []);

  const permissoes = settings.permissoesSozinho ?? PERMISSOES.map((item) => item.id);
  const modeloAtual = runtime?.state.model;

  function interruptor(rotulo: string, ligado: boolean, mudar: () => void) {
    return (
      <button
        type="button"
        className="switch"
        role="switch"
        aria-checked={ligado}
        aria-label={rotulo}
        data-on={ligado}
        onClick={mudar}
      >
        <span />
      </button>
    );
  }

  return (
    <div className="configuracoes">
      <h1>Configurações</h1>
      <p className="configuracoes-intro">
        Configura o teu assistente aqui, sem mexer em código. As chaves ficam no cofre seguro do
        sistema.
      </p>
      {erro ? (
        <p role="alert">
          <small>{erro}</small>
        </p>
      ) : null}

      <section className="settings-section">
        <h3>O assistente</h3>
        <div className="setting-row">
          <span>
            <strong>Nome</strong>
            <small>Como ele se apresenta.</small>
          </span>
          <span style={{ display: "flex", gap: 8, flex: 1, minWidth: 0 }}>
            <input
              value={nome}
              aria-label="Nome do assistente"
              style={{ flex: 1, minWidth: 0 }}
              onChange={(event) => setNome(event.target.value)}
            />
            <Button
              size="sm"
              onClick={() => void appStore.updateSettings({ nomeAssistente: nome.trim() })}
            >
              Guardar
            </Button>
          </span>
        </div>
        <div className="setting-row">
          <span>
            <strong>Tom</strong>
            <small>Como ele fala contigo.</small>
          </span>
          <select
            aria-label="Tom do assistente"
            value={settings.tomAssistente ?? "natural"}
            onChange={(event) =>
              void appStore.updateSettings({ tomAssistente: event.target.value })
            }
          >
            <option value="natural">Natural</option>
            <option value="direto">Direto</option>
            <option value="divertido">Divertido</option>
            <option value="formal">Formal</option>
          </select>
        </div>
        <div className="setting-row">
          <span>
            <strong>Mascote</strong>
            <small>Mostrar a mascote no topo e no cartão live.</small>
          </span>
          <span style={{ display: "flex", alignItems: "center", gap: 10 }}>
            <img src={mascote} alt="" className="configuracoes-mascote" />
            {interruptor(
              "Mostrar mascote",
              settings.mostrarMascote !== false,
              () =>
                void appStore.updateSettings({ mostrarMascote: settings.mostrarMascote === false }),
            )}
          </span>
        </div>
        <div className="setting-row">
          <span>
            <strong>Tema</strong>
            <small>Claro, escuro ou seguir o sistema.</small>
          </span>
          <div className="theme-segment">
            {(
              [
                ["system", "Sistema"],
                ["light", "Claro"],
                ["dark", "Escuro"],
              ] as [Theme, string][]
            ).map(([theme, rotulo]) => (
              <button
                type="button"
                data-active={settings.theme === theme}
                key={theme}
                onClick={() => void appStore.updateSettings({ theme })}
              >
                {rotulo}
              </button>
            ))}
          </div>
        </div>
        <div className="setting-row">
          <span>
            <strong>Iniciar com o sistema</strong>
            <small>Ligado por defeito; a mascote e os lembretes ficam prontos ao ligar o PC.</small>
          </span>
          {interruptor("Iniciar com o sistema", arranque === true, () => {
            const novo = arranque !== true;
            desktop
              .definirArranque(novo)
              .then(setArranque)
              .catch((error: unknown) =>
                setErro(error instanceof Error ? error.message : String(error)),
              );
          })}
        </div>
      </section>

      <section className="settings-section">
        <h3>Modelo de IA</h3>
        <div className="setting-row">
          <span>
            <strong>Modelo da conversa</strong>
            <small>
              {project
                ? "Modelo que o Pi usa nesta conversa."
                : "Abre uma conversa com o Pi para escolher o modelo."}
            </small>
          </span>
          <select
            aria-label="Modelo da conversa"
            disabled={!project || !runtime || runtime.models.length === 0}
            value={modeloAtual ? `${modeloAtual.provider}/${modeloAtual.id}` : ""}
            onChange={(event) => {
              const modelo = runtime?.models.find(
                (item) => `${item.provider}/${item.id}` === event.target.value,
              );
              if (project && modelo) void appStore.setModel(project.id, modelo.provider, modelo.id);
            }}
          >
            <option value="">
              {runtime && runtime.models.length > 0
                ? "Escolher modelo…"
                : "Sem modelos do Pi ainda"}
            </option>
            {(runtime?.models ?? []).map((modelo) => (
              <option
                key={`${modelo.provider}/${modelo.id}`}
                value={`${modelo.provider}/${modelo.id}`}
              >
                {modelo.provider} · {modelo.name ?? modelo.id}
              </option>
            ))}
          </select>
        </div>
      </section>

      <VozSettings settings={settings} />

      <ProviderCredentials />

      <FeedSettings settings={settings} />

      <MemoriaSettings />

      <section className="settings-section">
        <h3>O que pode fazer sozinho</h3>
        {PERMISSOES.map((permissao) => (
          <div className="setting-row" key={permissao.id}>
            <span>
              <strong>{permissao.rotulo}</strong>
              <small>{permissao.ajuda}</small>
            </span>
            {interruptor(
              permissao.rotulo,
              permissoes.includes(permissao.id),
              () =>
                void appStore.updateSettings({
                  permissoesSozinho: permissoes.includes(permissao.id)
                    ? permissoes.filter((item) => item !== permissao.id)
                    : [...permissoes, permissao.id],
                }),
            )}
          </div>
        ))}
        <p>
          <small>Confirma sempre contigo antes de:</small>
        </p>
        <ul className="configuracoes-lista">
          {CONFIRMA_SEMPRE.map((item) => (
            <li key={item}>{item}</li>
          ))}
        </ul>
      </section>

      <DesktopSettings settings={settings} />
      <ConfortoSettings />
      <EnergiaSettings />
    </div>
  );
}

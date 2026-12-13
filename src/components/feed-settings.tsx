import { useCallback, useEffect, useState } from "react";

import { Button } from "@/components/ui/button";
import { desktop } from "@/lib/bridge";
import type { AppSettings, EstadoFeed } from "@/lib/types";
import { appStore } from "@/stores/app-store";

/** Feed nas Configurações: nichos, resumo agendado e chaves
 * gratuitas (GNews + YouTube) guardadas no cofre do SO. */
export function FeedSettings({ settings }: { settings: AppSettings }) {
  const [estado, setEstado] = useState<EstadoFeed | null>(null);
  const [nichos, setNichos] = useState((settings.feedNichos ?? []).join(", "));
  const [resumo, setResumo] = useState(settings.feedResumoAgendado ?? "nunca");
  const [chaveGnews, setChaveGnews] = useState("");
  const [chaveYoutube, setChaveYoutube] = useState("");
  const [erro, setErro] = useState<string | null>(null);
  const [guardado, setGuardado] = useState(false);

  const verificar = useCallback(async () => {
    try {
      setEstado(await desktop.estadoFeed());
    } catch (error) {
      setErro(error instanceof Error ? error.message : String(error));
    }
  }, []);

  useEffect(() => {
    void verificar();
  }, [verificar]);

  async function guardar() {
    try {
      await appStore.updateSettings({
        feedNichos: nichos
          .split(",")
          .map((nicho) => nicho.trim())
          .filter(Boolean),
        feedResumoAgendado: resumo,
      });
      if (chaveGnews.trim()) {
        await desktop.definirChaveFeed("gnews", chaveGnews.trim());
        setChaveGnews("");
      }
      if (chaveYoutube.trim()) {
        await desktop.definirChaveFeed("youtube", chaveYoutube.trim());
        setChaveYoutube("");
      }
      setGuardado(true);
      await verificar();
    } catch (error) {
      setErro(error instanceof Error ? error.message : String(error));
    }
  }

  return (
    <section className="settings-section">
      <h3>Feed — notícias e YouTube</h3>
      {estado && (
        <p>
          <small>{estado.mensagem}</small>
        </p>
      )}
      <div className="setting-row">
        <span>
          <strong>Nichos</strong>
          <small>Separados por vírgulas. Ex.: futebol, inteligência artificial</small>
        </span>
        <input
          value={nichos}
          onChange={(event) => setNichos(event.target.value)}
          aria-label="Nichos do Feed"
        />
      </div>
      <div className="setting-row">
        <span>
          <strong>Resumo agendado</strong>
          <small>Ainda não dispara sozinho; pede o resumo no Feed ou na conversa.</small>
        </span>
        <select
          value={resumo}
          onChange={(event) => setResumo(event.target.value)}
          aria-label="Resumo agendado do Feed"
        >
          <option value="nunca">Nunca</option>
          <option value="diario">Todos os dias</option>
          <option value="semanal">Todas as semanas</option>
        </select>
      </div>
      <div className="setting-row">
        <span>
          <strong>Chave das notícias (GNews)</strong>
          <small>
            Gratuita em gnews.io (100 pedidos/dia).{" "}
            {estado?.temChaveGnews ? "Já guardada no cofre." : "Ainda não guardada."}
          </small>
        </span>
        <input
          type="password"
          value={chaveGnews}
          onChange={(event) => setChaveGnews(event.target.value)}
          placeholder="Colar chave"
          aria-label="Chave GNews"
        />
      </div>
      <div className="setting-row">
        <span>
          <strong>Chave do YouTube</strong>
          <small>
            Gratuita na Google Cloud (ativar YouTube Data API v3).{" "}
            {estado?.temChaveYoutube ? "Já guardada no cofre." : "Ainda não guardada."}
          </small>
        </span>
        <input
          type="password"
          value={chaveYoutube}
          onChange={(event) => setChaveYoutube(event.target.value)}
          placeholder="Colar chave"
          aria-label="Chave YouTube"
        />
      </div>
      {erro && (
        <p>
          <small>{erro}</small>
        </p>
      )}
      <Button onClick={() => void guardar()}>{guardado ? "Guardado" : "Guardar Feed"}</Button>
    </section>
  );
}

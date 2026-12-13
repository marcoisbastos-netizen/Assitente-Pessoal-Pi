import { useCallback, useEffect, useState } from "react";

import { Button } from "@/components/ui/button";
import { desktop } from "@/lib/bridge";
import type { EstadoBrilho, EstadoNaoIncomodar, EstadoVolume } from "@/lib/types";

/** Passo 4d — brilho, volume e "não incomodar" próprio da app.
 *
 * O brilho depende do ecrã: quando nenhum responde (WMI ou DDC/CI),
 * o controlo fica desligado com a mensagem "não suportado neste ecrã".
 * O "não incomodar" é um modo próprio — não muda o modo do Windows;
 * quando está ativo, os avisos ficam retidos e são mostrados ao desligar.
 */
export function ConfortoSettings() {
  const [brilho, setBrilho] = useState<EstadoBrilho | null>(null);
  const [brilhoLocal, setBrilhoLocal] = useState(50);
  const [volume, setVolume] = useState<EstadoVolume | null>(null);
  const [volumeLocal, setVolumeLocal] = useState(50);
  const [dnd, setDnd] = useState<EstadoNaoIncomodar | null>(null);
  const [erro, setErro] = useState<string | null>(null);

  const carregar = useCallback(async () => {
    try {
      const [b, v, n] = await Promise.all([
        desktop.obterBrilho(),
        desktop.obterVolume(),
        desktop.obterNaoIncomodar(),
      ]);
      setBrilho(b);
      setVolume(v);
      setDnd(n);
      if (b.brilho !== null) setBrilhoLocal(b.brilho);
      setVolumeLocal(Math.round(v.volume * 100));
    } catch (error) {
      setErro(error instanceof Error ? error.message : String(error));
    }
  }, []);

  useEffect(() => {
    void carregar();
  }, [carregar]);

  const guardarBrilho = async (nivel: number) => {
    try {
      setBrilho(await desktop.definirBrilho(nivel));
      setErro(null);
    } catch (error) {
      setErro(error instanceof Error ? error.message : String(error));
      void carregar();
    }
  };

  const guardarVolume = async (nivel: number) => {
    try {
      setVolume(await desktop.definirVolume(nivel / 100));
      setErro(null);
    } catch (error) {
      setErro(error instanceof Error ? error.message : String(error));
      void carregar();
    }
  };

  const ligarDnd = async (minutos: number) => {
    try {
      const ate = Math.floor(Date.now() / 1000) + minutos * 60;
      setDnd(await desktop.definirNaoIncomodar(ate));
      setErro(null);
    } catch (error) {
      setErro(error instanceof Error ? error.message : String(error));
    }
  };

  const desligarDnd = async () => {
    try {
      setDnd(await desktop.definirNaoIncomodar(null));
      setErro(null);
    } catch (error) {
      setErro(error instanceof Error ? error.message : String(error));
    }
  };

  const estadoWindows =
    dnd?.windowsEstado === "apresentacao"
      ? "O Windows está em modo de apresentação — os avisos já são segurados pelo sistema."
      : dnd?.windowsEstado === "ecra_inteiro"
        ? "Uma app está em ecrã inteiro — os avisos já são segurados pelo sistema."
        : dnd?.windowsEstado === "ecra_bloqueado"
          ? "O ecrã está bloqueado."
          : null;

  return (
    <section className="settings-section">
      <h3>Brilho, volume e silêncio</h3>
      <div className="setting-row">
        <span>
          <strong>Brilho do ecrã</strong>
          <small>
            {brilho === null
              ? "A ler o brilho…"
              : brilho.suportado
                ? `A funcionar por ${brilho.metodo === "wmi" ? "WMI (ecrã interno)" : "DDC/CI (monitor externo)"}.`
                : "Brilho indisponível neste ecrã."}
          </small>
        </span>
        <span style={{ display: "flex", alignItems: "center", gap: 8, minWidth: 0, flex: 1 }}>
          <input
            type="range"
            min={0}
            max={100}
            value={brilhoLocal}
            disabled={!brilho?.suportado}
            aria-label="Brilho do ecrã"
            style={{ flex: 1, minWidth: 0 }}
            onChange={(event) => setBrilhoLocal(Number(event.target.value))}
            onPointerUp={() => void guardarBrilho(brilhoLocal)}
            onKeyUp={() => void guardarBrilho(brilhoLocal)}
            onBlur={() => void guardarBrilho(brilhoLocal)}
          />
          <span aria-hidden>{brilhoLocal}%</span>
        </span>
      </div>
      <div className="setting-row">
        <span>
          <strong>Volume do sistema</strong>
          <small>
            {volume === null
              ? "A ler o volume…"
              : volume.suportado
                ? "Volume do Windows (saída predefinida)."
                : "Volume indisponível."}
          </small>
        </span>
        <span style={{ display: "flex", alignItems: "center", gap: 8, minWidth: 0, flex: 1 }}>
          <input
            type="range"
            min={0}
            max={100}
            value={volumeLocal}
            disabled={!volume?.suportado}
            aria-label="Volume do sistema"
            style={{ flex: 1, minWidth: 0 }}
            onChange={(event) => setVolumeLocal(Number(event.target.value))}
            onPointerUp={() => void guardarVolume(volumeLocal)}
            onKeyUp={() => void guardarVolume(volumeLocal)}
            onBlur={() => void guardarVolume(volumeLocal)}
          />
          <span aria-hidden>{volumeLocal}%</span>
        </span>
      </div>
      <div className="setting-row">
        <span>
          <strong>Silenciar o sistema</strong>
          <small>Silencia a saída de áudio do Windows.</small>
        </span>
        <button
          type="button"
          className="switch"
          role="switch"
          aria-checked={volume?.silenciado === true}
          aria-label="Silenciar o sistema"
          data-on={volume?.silenciado === true}
          disabled={!volume?.suportado}
          onClick={async () => {
            try {
              setVolume(await desktop.definirMudo(!(volume?.silenciado ?? false)));
              setErro(null);
            } catch (error) {
              setErro(error instanceof Error ? error.message : String(error));
            }
          }}
        >
          <span />
        </button>
      </div>
      <div className="setting-row">
        <span>
          <strong>Não incomodar</strong>
          <small>
            {dnd === null
              ? "A ler o estado…"
              : dnd.ativo
                ? `Ativo até às ${new Date((dnd.ateUnix ?? 0) * 1000).toLocaleTimeString([], { hour: "2-digit", minute: "2-digit" })}. Os avisos ficam retidos (${dnd.retidas}) e são mostrados ao desligar.`
                : "Quando está ativo, a app guarda os avisos em vez de os mostrar. Não muda o modo do Windows."}
          </small>
        </span>
        <span className="setting-actions">
          {dnd?.ativo ? (
            <Button size="sm" onClick={() => void desligarDnd()}>
              Desligar e mostrar {dnd.retidas > 0 ? `(${dnd.retidas})` : ""}
            </Button>
          ) : (
            <>
              <Button size="sm" variant="ghost" onClick={() => void ligarDnd(30)}>
                30 min
              </Button>
              <Button size="sm" variant="ghost" onClick={() => void ligarDnd(60)}>
                1 h
              </Button>
              <Button size="sm" variant="ghost" onClick={() => void ligarDnd(120)}>
                2 h
              </Button>
            </>
          )}
        </span>
      </div>
      {estadoWindows !== null && <small>{estadoWindows}</small>}
      {erro !== null && (
        <small role="alert" style={{ color: "var(--danger, red)" }}>
          {erro}
        </small>
      )}
    </section>
  );
}

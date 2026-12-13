import { useCallback, useEffect, useState } from "react";

import { Button } from "@/components/ui/button";
import { desktop } from "@/lib/bridge";
import type { AcaoEnergia, EstadoEnergia } from "@/lib/types";

/** Passo 4e — energia: bloquear, suspender e desligar o PC, sempre com
 * confirmação (DEFINICAO.md 1.15, confirmado por Samuel).
 *
 * A confirmação tem dois lados e os dois contam:
 * - aqui, no frontend, o utilizador confirma numa caixa própria antes
 *   de qualquer chamada — e se o Pi estiver ocupado, tem de confirmar
 *   uma segunda vez, a saber disso;
 * - no Rust, `executar_energia` recusa-se a correr sem
 *   `confirmado: true`, por isso o Pi nunca pode chamar estas ações
 *   sem passar pela confirmação.
 *
 * Bloquear é reversível e não interrompe o Pi; suspender e desligar
 * com o Pi a meio de uma tarefa só acontecem com a segunda
 * confirmação. Fora do Windows, os botões ficam desligados.
 */
const ACOES: {
  acao: AcaoEnergia;
  titulo: string;
  descricao: string;
  perigosa: boolean;
}[] = [
  {
    acao: "bloquear",
    titulo: "Bloquear",
    descricao: "Bloqueia o ecrã já. O Pi continua a trabalhar.",
    perigosa: false,
  },
  {
    acao: "suspender",
    titulo: "Suspender",
    descricao:
      "Põe o PC a dormir. Se a hibernação estiver ligada, o Windows hiberna em vez de suspender.",
    perigosa: true,
  },
  {
    acao: "desligar",
    titulo: "Desligar",
    descricao: "Desliga o PC já. Guarda o trabalho antes de confirmar.",
    perigosa: true,
  },
];

export function EnergiaSettings() {
  const [estado, setEstado] = useState<EstadoEnergia | null>(null);
  const [pendente, setPendente] = useState<AcaoEnergia | null>(null);
  const [confirmarOcupado, setConfirmarOcupado] = useState(false);
  const [aExecutar, setAExecutar] = useState(false);
  const [erro, setErro] = useState<string | null>(null);

  const carregar = useCallback(async () => {
    try {
      setEstado(await desktop.estadoEnergia());
      setErro(null);
    } catch (error) {
      setErro(error instanceof Error ? error.message : String(error));
    }
  }, []);

  useEffect(() => {
    void carregar();
  }, [carregar]);

  const pedir = (acao: AcaoEnergia) => {
    setPendente(acao);
    setConfirmarOcupado(false);
    setErro(null);
    void carregar();
  };

  const confirmar = async () => {
    if (pendente === null) return;
    const ocupado = estado?.piOcupado === true;
    if (ocupado && !confirmarOcupado) {
      setErro("O Pi ainda está a trabalhar — confirma a caixa em baixo para avançar mesmo assim.");
      return;
    }
    setAExecutar(true);
    try {
      await desktop.executarEnergia(pendente, true, ocupado && confirmarOcupado);
      setErro(null);
    } catch (error) {
      setErro(error instanceof Error ? error.message : String(error));
      setAExecutar(false);
      void carregar();
    }
  };

  const acaoPendente = ACOES.find((a) => a.acao === pendente) ?? null;
  const suportado = estado?.suportado !== false;

  return (
    <section className="settings-section">
      <h3>Energia — bloquear, suspender, desligar</h3>
      <div className="setting-row">
        <span>
          <strong>Energia do PC</strong>
          <small>
            {estado === null
              ? "A ler o estado…"
              : !suportado
                ? "Indisponível neste sistema."
                : estado.piOcupado
                  ? `O Pi ainda está a trabalhar em ${estado.projetosOcupados.join(", ")} — suspender ou desligar precisa de uma segunda confirmação.`
                  : "O Pi não está a trabalhar. Estas ações pedem sempre confirmação."}
          </small>
        </span>
        <span className="setting-actions">
          {ACOES.map((a) => (
            <Button
              key={a.acao}
              size="sm"
              variant={a.perigosa ? "danger" : "secondary"}
              disabled={!suportado || aExecutar}
              onClick={() => pedir(a.acao)}
            >
              {a.titulo}
            </Button>
          ))}
        </span>
      </div>
      {acaoPendente !== null && (
        <div
          className="setting-row"
          role="alertdialog"
          aria-label={`Confirmar ${acaoPendente.titulo.toLowerCase()}`}
        >
          <span>
            <strong>Confirmar: {acaoPendente.titulo.toLowerCase()} o PC?</strong>
            <small>{acaoPendente.descricao}</small>
            {estado?.piOcupado === true && (
              <small>
                O Pi ainda está a trabalhar em {estado.projetosOcupados.join(", ")}. Se avançares, a
                tarefa fica a meio.
              </small>
            )}
            {estado?.piOcupado === true && (
              <label style={{ display: "flex", gap: 8, alignItems: "center" }}>
                <input
                  type="checkbox"
                  checked={confirmarOcupado}
                  onChange={(event) => setConfirmarOcupado(event.target.checked)}
                />
                <span>Sim, avançar mesmo com o Pi a trabalhar.</span>
              </label>
            )}
          </span>
          <span className="setting-actions">
            <Button
              size="sm"
              variant="ghost"
              disabled={aExecutar}
              onClick={() => setPendente(null)}
            >
              Cancelar
            </Button>
            <Button
              size="sm"
              variant={acaoPendente.perigosa ? "danger" : "primary"}
              disabled={aExecutar}
              onClick={() => void confirmar()}
            >
              {aExecutar ? "A executar…" : `Confirmar ${acaoPendente.titulo.toLowerCase()}`}
            </Button>
          </span>
        </div>
      )}
      {erro !== null && (
        <small role="alert" style={{ color: "var(--danger, red)" }}>
          {erro}
        </small>
      )}
    </section>
  );
}

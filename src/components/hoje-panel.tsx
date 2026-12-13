import { useCallback, useEffect, useState } from "react";

import { desktop } from "@/lib/bridge";
import type { Evento, Tarefa } from "@/lib/types";
import { dockStore } from "@/stores/dock-store";

function errorText(error: unknown): string {
  return error instanceof Error ? error.message : String(error);
}

function hojeIso(): string {
  const agora = new Date();
  const mes = String(agora.getMonth() + 1).padStart(2, "0");
  const dia = String(agora.getDate()).padStart(2, "0");
  return `${agora.getFullYear()}-${mes}-${dia}`;
}

function horaDe(texto: string): string {
  return texto.replace(" ", "T").slice(11, 16) || "—";
}

/**
 * Painel "Hoje" da interface v6: linha do tempo com os eventos de hoje
 * (comando `eventos_do_dia`, passo 4f) e as tarefas por fazer de hoje
 * ou em atraso (tabela `tarefas`). Dados reais do SQLite da app —
 * nada de exemplo. Sem projeto aberto também funciona.
 */
export function HojePanel() {
  const [eventos, setEventos] = useState<Evento[] | null>(null);
  const [tarefas, setTarefas] = useState<Tarefa[]>([]);
  const [erro, setErro] = useState<string | null>(null);
  const agora = new Date();
  const horaAgora = `${String(agora.getHours()).padStart(2, "0")}:${String(agora.getMinutes()).padStart(2, "0")}`;

  const carregar = useCallback(async () => {
    try {
      const [listaEventos, listaTarefas] = await Promise.all([
        desktop.eventosDoDia(hojeIso()),
        desktop.listarTarefas(),
      ]);
      setEventos(listaEventos);
      setTarefas(listaTarefas);
      setErro(null);
    } catch (error) {
      setErro(errorText(error));
    }
  }, []);

  useEffect(() => {
    void carregar();
  }, [carregar]);

  const hoje = hojeIso();
  const tarefasHoje = tarefas.filter(
    (tarefa) => !tarefa.feita && (!tarefa.quando || tarefa.quando.slice(0, 10) <= hoje),
  );

  return (
    <div className="assistente-panel">
      <h2>Hoje</h2>
      {erro && <p className="assistente-panel-erro">{erro}</p>}
      {eventos === null && !erro && <p className="assistente-panel-vazio">A carregar…</p>}
      {eventos !== null && eventos.length === 0 && (
        <p className="assistente-panel-vazio">
          Sem eventos hoje.{" "}
          <button
            type="button"
            className="assistente-link"
            onClick={() => dockStore.show("agenda")}
          >
            Abrir a agenda
          </button>
        </p>
      )}
      {eventos !== null && eventos.length > 0 && (
        <div className="hoje-timeline">
          {eventos.map((evento) => {
            const hora = horaDe(evento.inicio);
            const passado = hora !== "—" && hora < horaAgora;
            return (
              <div key={evento.id} className="hoje-item" data-past={passado || undefined}>
                <span className="hoje-hora">{hora}</span>
                <span className="hoje-titulo">
                  {evento.titulo}
                  {evento.local ? <small>{evento.local}</small> : null}
                </span>
              </div>
            );
          })}
          <div className="hoje-item hoje-agora">
            <span className="hoje-hora">{horaAgora}</span>
            <span className="hoje-titulo">
              Agora <small>AGORA</small>
            </span>
          </div>
        </div>
      )}
      <h3>Tarefas por fazer</h3>
      {tarefasHoje.length === 0 ? (
        <p className="assistente-panel-vazio">Nada pendente para hoje.</p>
      ) : (
        <ul className="hoje-tarefas">
          {tarefasHoje.map((tarefa) => (
            <li key={tarefa.id}>
              <span>{tarefa.titulo}</span>
              {tarefa.quando && <small>{horaDe(tarefa.quando)}</small>}
            </li>
          ))}
        </ul>
      )}
      <button type="button" className="assistente-link" onClick={() => dockStore.show("tarefas")}>
        Ver todas as tarefas
      </button>
    </div>
  );
}

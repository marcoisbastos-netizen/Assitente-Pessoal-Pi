import { Plus, Trash2 } from "lucide-react";
import { useCallback, useEffect, useState } from "react";

import { desktop } from "@/lib/bridge";
import type { Tarefa } from "@/lib/types";

function errorText(error: unknown): string {
  return error instanceof Error ? error.message : String(error);
}

/**
 * Painel "Tarefas" da interface v6: caixas para riscar, como na v2-v6,
 * sobre a tabela `tarefas` do SQLite (comandos `listar_tarefas`,
 * `criar_tarefa`, `definir_tarefa_feita`, `apagar_tarefa`).
 * Apagar pede confirmação em dois passos (DEFINICAO.md 1.15).
 */
export function TarefasPanel() {
  const [tarefas, setTarefas] = useState<Tarefa[] | null>(null);
  const [titulo, setTitulo] = useState("");
  const [quando, setQuando] = useState("");
  const [erro, setErro] = useState<string | null>(null);
  const [confirmarApagar, setConfirmarApagar] = useState<string | null>(null);

  const carregar = useCallback(async () => {
    try {
      setTarefas(await desktop.listarTarefas());
      setErro(null);
    } catch (error) {
      setErro(errorText(error));
    }
  }, []);

  useEffect(() => {
    void carregar();
  }, [carregar]);

  async function adicionar() {
    const limpo = titulo.trim();
    if (!limpo) return;
    try {
      await desktop.criarTarefa({
        titulo: limpo,
        quando: quando ? quando.replace("T", " ") : null,
      });
      setTitulo("");
      setQuando("");
      await carregar();
    } catch (error) {
      setErro(errorText(error));
    }
  }

  async function alternar(tarefa: Tarefa) {
    try {
      await desktop.definirTarefaFeita(tarefa.id, !tarefa.feita);
      await carregar();
    } catch (error) {
      setErro(errorText(error));
    }
  }

  async function apagar(id: string) {
    try {
      await desktop.apagarTarefa(id);
      setConfirmarApagar(null);
      await carregar();
    } catch (error) {
      setErro(errorText(error));
    }
  }

  const porFazer = (tarefas ?? []).filter((tarefa) => !tarefa.feita);
  const feitas = (tarefas ?? []).filter((tarefa) => tarefa.feita);

  function linha(tarefa: Tarefa) {
    return (
      <li key={tarefa.id} className="tarefa-linha" data-feita={tarefa.feita || undefined}>
        <label>
          <input
            type="checkbox"
            checked={tarefa.feita}
            onChange={() => void alternar(tarefa)}
            aria-label={tarefa.feita ? `Reabrir ${tarefa.titulo}` : `Concluir ${tarefa.titulo}`}
          />
          <span>{tarefa.titulo}</span>
          {tarefa.quando && <small>{tarefa.quando.slice(0, 16)}</small>}
        </label>
        {confirmarApagar === tarefa.id ? (
          <span className="tarefa-confirmar">
            <button type="button" onClick={() => void apagar(tarefa.id)}>
              Apagar mesmo
            </button>
            <button type="button" onClick={() => setConfirmarApagar(null)}>
              Cancelar
            </button>
          </span>
        ) : (
          <button
            type="button"
            className="tarefa-apagar"
            aria-label={`Apagar ${tarefa.titulo}`}
            onClick={() => setConfirmarApagar(tarefa.id)}
          >
            <Trash2 size={16} aria-hidden />
          </button>
        )}
      </li>
    );
  }

  return (
    <div className="assistente-panel">
      <h2>Tarefas</h2>
      {erro && <p className="assistente-panel-erro">{erro}</p>}
      <div className="tarefa-nova">
        <input
          value={titulo}
          onChange={(event) => setTitulo(event.target.value)}
          onKeyDown={(event) => {
            if (event.key === "Enter") void adicionar();
          }}
          placeholder="Nova tarefa…"
          aria-label="Nova tarefa"
        />
        <input
          type="datetime-local"
          value={quando}
          onChange={(event) => setQuando(event.target.value)}
          aria-label="Quando (opcional)"
        />
        <button type="button" onClick={() => void adicionar()} disabled={!titulo.trim()}>
          <Plus size={18} aria-hidden /> Adicionar
        </button>
      </div>
      {tarefas === null && !erro && <p className="assistente-panel-vazio">A carregar…</p>}
      {tarefas !== null && porFazer.length === 0 && (
        <p className="assistente-panel-vazio">Nada por fazer.</p>
      )}
      <ul className="tarefa-lista">{porFazer.map(linha)}</ul>
      {feitas.length > 0 && (
        <>
          <h3>Feitas</h3>
          <ul className="tarefa-lista">{feitas.map(linha)}</ul>
        </>
      )}
    </div>
  );
}

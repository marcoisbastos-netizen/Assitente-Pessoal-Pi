import { ChevronLeft, ChevronRight, Pencil, Plus, Trash2 } from "lucide-react";
import { useCallback, useEffect, useMemo, useState } from "react";

import { Button } from "@/components/ui/button";
import { desktop } from "@/lib/bridge";
import type { Evento, NovoEvento, TipoEvento } from "@/lib/types";

function errorText(error: unknown): string {
  return error instanceof Error ? error.message : String(error);
}

const TIPOS: { id: TipoEvento; rotulo: string }[] = [
  { id: "aula", rotulo: "Aula" },
  { id: "estudo_biblico", rotulo: "Estudo Bíblico" },
  { id: "pessoal", rotulo: "Pessoal" },
  { id: "outro", rotulo: "Outro" },
];

function rotuloTipo(tipo: string): string {
  return TIPOS.find((item) => item.id === tipo)?.rotulo ?? "Outro";
}

function dataIso(data: Date): string {
  const ano = data.getFullYear();
  const mes = String(data.getMonth() + 1).padStart(2, "0");
  const dia = String(data.getDate()).padStart(2, "0");
  return `${ano}-${mes}-${dia}`;
}

function hojeIso(): string {
  return dataIso(new Date());
}

/** "2026-12-10 09:00" ou "2026-12-10T09:00:00Z" → "2026-12-10T09:00" (datetime-local). */
function paraInput(inicio: string): string {
  return inicio.replace(" ", "T").slice(0, 16);
}

/** "2026-12-10T09:00" (datetime-local) → "2026-12-10 09:00" (ISO do esquema). */
function deInput(valor: string): string {
  return valor.replace("T", " ");
}

function horas(inicio: string, fim: string | null): string {
  const comeco = paraInput(inicio).slice(11, 16);
  if (!fim) return comeco;
  return `${comeco}–${paraInput(fim).slice(11, 16)}`;
}

function segundaDaSemana(data: Date): Date {
  const copia = new Date(data);
  const dia = copia.getDay(); // 0 = domingo
  copia.setDate(copia.getDate() - ((dia + 6) % 7));
  return copia;
}

function somarDias(data: Date, dias: number): Date {
  const copia = new Date(data);
  copia.setDate(copia.getDate() + dias);
  return copia;
}

type Vista = "dia" | "semana";

interface Formulario {
  titulo: string;
  inicio: string;
  fim: string;
  local: string;
  notas: string;
  tipo: TipoEvento;
}

const FORMULARIO_VAZIO: Formulario = {
  titulo: "",
  inicio: "",
  fim: "",
  local: "",
  notas: "",
  tipo: "outro",
};

function formularioDe(evento: Evento): Formulario {
  return {
    titulo: evento.titulo,
    inicio: paraInput(evento.inicio),
    fim: evento.fim ? paraInput(evento.fim) : "",
    local: evento.local ?? "",
    notas: evento.notas ?? "",
    tipo: evento.tipo,
  };
}

/**
 * Agenda do calendário próprio (passo 4f): vista de dia e de semana
 * sobre a tabela `eventos` do SQLite. Não precisa de projeto aberto:
 * a agenda é do utilizador, não do projeto de código — tal como os
 * ficheiros. A vista de dia é a "Hoje" da interface (interface v6):
 * abre sempre no dia de hoje.
 */
export function AgendaPanel() {
  const [vista, setVista] = useState<Vista>("dia");
  const [dia, setDia] = useState<string>(() => hojeIso());
  const [eventos, setEventos] = useState<Evento[]>([]);
  const [aCarregar, setACarregar] = useState(false);
  const [erro, setErro] = useState<string | null>(null);
  const [aEditar, setAEditar] = useState<Evento | null>(null);
  const [aCriar, setACriar] = useState(false);
  const [formulario, setFormulario] = useState<Formulario>(FORMULARIO_VAZIO);
  const [aGuardar, setAGuardar] = useState(false);
  const [aConfirmarApagar, setAConfirmarApagar] = useState<string | null>(null);

  const carregar = useCallback(async () => {
    setACarregar(true);
    setErro(null);
    try {
      setEventos(
        vista === "dia"
          ? await desktop.eventosDoDia(dia)
          : await desktop.eventosDaSemana(dataIso(segundaDaSemana(new Date(`${dia}T12:00:00`)))),
      );
    } catch (error: unknown) {
      setErro(errorText(error));
    } finally {
      setACarregar(false);
    }
  }, [vista, dia]);

  useEffect(() => {
    void carregar();
  }, [carregar]);

  const diasSemana = useMemo(() => {
    const segunda = segundaDaSemana(new Date(`${dia}T12:00:00`));
    return Array.from({ length: 7 }, (_, indice) => somarDias(segunda, indice));
  }, [dia]);

  const eventosPorDia = useMemo(() => {
    const mapa = new Map<string, Evento[]>();
    for (const evento of eventos) {
      const chave = evento.inicio.slice(0, 10);
      const lista = mapa.get(chave) ?? [];
      lista.push(evento);
      mapa.set(chave, lista);
      // Um evento que atravessa a meia-noite também aparece no dia em
      // que acaba (o Rust já o devolve nos dois dias; aqui só se agrupa).
      if (evento.fim) {
        const fimDia = evento.fim.slice(0, 10);
        if (fimDia !== chave) {
          const listaFim = mapa.get(fimDia) ?? [];
          if (!listaFim.includes(evento)) listaFim.push(evento);
          mapa.set(fimDia, listaFim);
        }
      }
    }
    return mapa;
  }, [eventos]);

  function abrirCriar() {
    setAEditar(null);
    setAConfirmarApagar(null);
    setFormulario({ ...FORMULARIO_VAZIO, inicio: `${dia}T09:00` });
    setACriar(true);
  }

  function abrirEditar(evento: Evento) {
    setACriar(false);
    setAConfirmarApagar(null);
    setFormulario(formularioDe(evento));
    setAEditar(evento);
  }

  function fecharFormulario() {
    setACriar(false);
    setAEditar(null);
  }

  async function guardar() {
    if (!formulario.titulo.trim() || !formulario.inicio) {
      setErro("O evento precisa de um título e de um início.");
      return;
    }
    const entrada: NovoEvento = {
      titulo: formulario.titulo.trim(),
      inicio: deInput(formulario.inicio),
      fim: formulario.fim ? deInput(formulario.fim) : null,
      local: formulario.local.trim() || null,
      notas: formulario.notas.trim() || null,
      tipo: formulario.tipo,
    };
    setAGuardar(true);
    setErro(null);
    try {
      if (aEditar) {
        await desktop.editarEvento(aEditar.id, entrada);
      } else {
        await desktop.criarEvento(entrada);
      }
      fecharFormulario();
      await carregar();
    } catch (error: unknown) {
      setErro(errorText(error));
    } finally {
      setAGuardar(false);
    }
  }

  async function apagar(evento: Evento) {
    setErro(null);
    try {
      await desktop.apagarEvento(evento.id);
      setAConfirmarApagar(null);
      await carregar();
    } catch (error: unknown) {
      setErro(errorText(error));
    }
  }

  const aMostrarFormulario = aCriar || aEditar !== null;
  const tituloDia = new Date(`${dia}T12:00:00`).toLocaleDateString("pt-PT", {
    weekday: "long",
    day: "numeric",
    month: "long",
  });

  return (
    <div className="agenda-panel">
      <div className="ficheiros-abas" role="tablist" aria-label="Vista da agenda">
        {(
          [
            { id: "dia", rotulo: "Dia" },
            { id: "semana", rotulo: "Semana" },
          ] as const
        ).map((aba) => (
          <button
            key={aba.id}
            type="button"
            role="tab"
            aria-selected={vista === aba.id}
            onClick={() => setVista(aba.id)}
          >
            {aba.rotulo}
          </button>
        ))}
      </div>

      <div className="agenda-navegacao">
        <Button
          variant="ghost"
          size="compact"
          aria-label="Dia anterior"
          onClick={() =>
            setDia(dataIso(somarDias(new Date(`${dia}T12:00:00`), vista === "dia" ? -1 : -7)))
          }
        >
          <ChevronLeft size={16} aria-hidden="true" />
        </Button>
        <button type="button" className="agenda-hoje" onClick={() => setDia(hojeIso())}>
          Hoje
        </button>
        <Button
          variant="ghost"
          size="compact"
          aria-label="Dia seguinte"
          onClick={() =>
            setDia(dataIso(somarDias(new Date(`${dia}T12:00:00`), vista === "dia" ? 1 : 7)))
          }
        >
          <ChevronRight size={16} aria-hidden="true" />
        </Button>
        <span className="agenda-titulo">
          {vista === "dia" ? tituloDia : `Semana de ${dataIso(diasSemana[0])}`}
        </span>
        <Button variant="ghost" size="sm" onClick={abrirCriar}>
          <Plus size={16} aria-hidden="true" /> Novo
        </Button>
      </div>

      {erro ? (
        <p className="dock-state" role="alert">
          {erro}
        </p>
      ) : null}

      {aMostrarFormulario ? (
        <form
          className="agenda-formulario"
          onSubmit={(evento) => {
            evento.preventDefault();
            void guardar();
          }}
        >
          <label>
            Título
            <input
              className="field-input"
              value={formulario.titulo}
              onChange={(evento) => setFormulario({ ...formulario, titulo: evento.target.value })}
              placeholder="Ex.: Aula no IMPTEL"
            />
          </label>
          <label>
            Início
            <input
              className="field-input"
              type="datetime-local"
              value={formulario.inicio}
              onChange={(evento) => setFormulario({ ...formulario, inicio: evento.target.value })}
            />
          </label>
          <label>
            Fim
            <input
              className="field-input"
              type="datetime-local"
              value={formulario.fim}
              onChange={(evento) => setFormulario({ ...formulario, fim: evento.target.value })}
            />
          </label>
          <label>
            Local
            <input
              className="field-input"
              value={formulario.local}
              onChange={(evento) => setFormulario({ ...formulario, local: evento.target.value })}
              placeholder="Onde é"
            />
          </label>
          <label>
            Tipo
            <select
              className="field-input"
              value={formulario.tipo}
              onChange={(evento) =>
                setFormulario({ ...formulario, tipo: evento.target.value as TipoEvento })
              }
            >
              {TIPOS.map((tipo) => (
                <option key={tipo.id} value={tipo.id}>
                  {tipo.rotulo}
                </option>
              ))}
            </select>
          </label>
          <label>
            Notas
            <textarea
              className="field-input"
              value={formulario.notas}
              onChange={(evento) => setFormulario({ ...formulario, notas: evento.target.value })}
              rows={2}
            />
          </label>
          <div className="agenda-formulario-acoes">
            <Button type="submit" disabled={aGuardar}>
              {aEditar ? "Guardar" : "Criar evento"}
            </Button>
            <Button type="button" variant="ghost" onClick={fecharFormulario}>
              Cancelar
            </Button>
          </div>
        </form>
      ) : null}

      {aCarregar ? (
        <p className="dock-state">A carregar…</p>
      ) : vista === "dia" ? (
        eventos.length === 0 ? (
          <p className="dock-state">Nada marcado para este dia.</p>
        ) : (
          <ul className="agenda-lista">
            {eventos.map((evento) => (
              <li key={evento.id} className="agenda-evento">
                <span className="agenda-horas">{horas(evento.inicio, evento.fim)}</span>
                <span className="agenda-evento-texto">
                  <strong>{evento.titulo}</strong>
                  <span>
                    {rotuloTipo(evento.tipo)}
                    {evento.local ? ` · ${evento.local}` : ""}
                  </span>
                  {evento.notas ? <span>{evento.notas}</span> : null}
                </span>
                <span className="agenda-evento-acoes">
                  <Button
                    variant="ghost"
                    size="compact"
                    aria-label={`Editar ${evento.titulo}`}
                    onClick={() => abrirEditar(evento)}
                  >
                    <Pencil size={14} aria-hidden="true" />
                  </Button>
                  {aConfirmarApagar === evento.id ? (
                    <Button variant="ghost" size="sm" onClick={() => void apagar(evento)}>
                      Confirmar apagar?
                    </Button>
                  ) : (
                    <Button
                      variant="ghost"
                      size="compact"
                      aria-label={`Apagar ${evento.titulo}`}
                      onClick={() => setAConfirmarApagar(evento.id)}
                    >
                      <Trash2 size={14} aria-hidden="true" />
                    </Button>
                  )}
                </span>
              </li>
            ))}
          </ul>
        )
      ) : (
        <div className="agenda-semana">
          {diasSemana.map((diaSemana) => {
            const chave = dataIso(diaSemana);
            const doDia = eventosPorDia.get(chave) ?? [];
            const eHoje = chave === hojeIso();
            return (
              <button
                key={chave}
                type="button"
                className="agenda-dia-semana"
                data-hoje={eHoje || undefined}
                onClick={() => {
                  setDia(chave);
                  setVista("dia");
                }}
              >
                <strong>
                  {diaSemana.toLocaleDateString("pt-PT", { weekday: "short" })}{" "}
                  {diaSemana.getDate()}
                </strong>
                {doDia.length === 0 ? (
                  <span className="agenda-vazio">—</span>
                ) : (
                  doDia.map((evento) => (
                    <span key={evento.id} className="agenda-mini">
                      {horas(evento.inicio, evento.fim)} {evento.titulo}
                    </span>
                  ))
                )}
              </button>
            );
          })}
        </div>
      )}
    </div>
  );
}

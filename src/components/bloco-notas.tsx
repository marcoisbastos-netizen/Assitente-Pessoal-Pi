import { useEffect, useState } from "react";

import { Button } from "@/components/ui/button";
import { desktop } from "@/lib/bridge";

function errorText(error: unknown): string {
  return error instanceof Error ? error.message : String(error);
}

/**
 * Bloco de notas simples dentro da app (passo 4b). Lê e guarda ficheiros
 * `.txt` e `.md` dentro da pasta do utilizador, com o limite de 1 MB
 * do lado Rust. Nada apaga ficheiros.
 */
export function BlocoNotas({ caminho, onFechar }: { caminho: string; onFechar: () => void }) {
  const [conteudo, setConteudo] = useState("");
  const [guardado, setGuardado] = useState("");
  const [estado, setEstado] = useState<"a-carregar" | "pronto" | "erro">("a-carregar");
  const [erro, setErro] = useState<string | null>(null);
  const [aGuardar, setAGuardar] = useState(false);
  const sujo = conteudo !== guardado;

  useEffect(() => {
    let cancelado = false;
    desktop
      .lerTexto(caminho)
      .then((texto) => {
        if (cancelado) return;
        setConteudo(texto);
        setGuardado(texto);
        setEstado("pronto");
      })
      .catch((error: unknown) => {
        if (cancelado) return;
        setErro(errorText(error));
        setEstado("erro");
      });
    return () => {
      cancelado = true;
    };
  }, [caminho]);

  async function guardar() {
    setAGuardar(true);
    setErro(null);
    try {
      await desktop.escreverTexto(caminho, conteudo);
      setGuardado(conteudo);
    } catch (error: unknown) {
      setErro(errorText(error));
    } finally {
      setAGuardar(false);
    }
  }

  if (estado === "a-carregar") return <p className="dock-state">A abrir a nota…</p>;
  if (estado === "erro") {
    return (
      <div className="ficheiros-visor">
        <p className="dock-state">{erro ?? "Não foi possível abrir a nota."}</p>
        <Button variant="ghost" size="sm" onClick={onFechar}>
          Voltar
        </Button>
      </div>
    );
  }

  return (
    <div className="ficheiros-visor">
      <div className="ficheiros-visor-barra">
        <span className="ficheiros-visor-titulo" title={caminho}>
          {caminho.split(/[\\/]/).pop()}
          {sujo ? " • por guardar" : ""}
        </span>
        <Button variant="ghost" size="sm" onClick={onFechar}>
          Fechar
        </Button>
      </div>
      {erro ? <p className="dock-state">{erro}</p> : null}
      <textarea
        className="ficheiros-nota"
        aria-label={`Nota ${caminho}`}
        value={conteudo}
        onChange={(event) => setConteudo(event.target.value)}
        onKeyDown={(event) => {
          if (event.key === "s" && (event.ctrlKey || event.metaKey)) {
            event.preventDefault();
            void guardar();
          }
        }}
      />
      <div className="ficheiros-acoes">
        <Button
          variant="primary"
          size="sm"
          onClick={() => void guardar()}
          disabled={!sujo || aGuardar}
        >
          {aGuardar ? "A guardar…" : "Guardar (Ctrl+S)"}
        </Button>
      </div>
    </div>
  );
}

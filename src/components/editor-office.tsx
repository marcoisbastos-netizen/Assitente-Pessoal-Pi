import { useEffect, useState } from "react";

import { Button } from "@/components/ui/button";
import { desktop } from "@/lib/bridge";
import type { AcaoEdicaoOffice } from "@/lib/types";

function errorText(error: unknown): string {
  return error instanceof Error ? error.message : String(error);
}

/**
 * Editar um documento Office dentro da app (passo 4h, OfficeCLI).
 * Não é edição visual com o rato: escolhe-se a alteração e a app
 * aplica-a por baixo, com cópia do original guardada, validação no
 * fim e botão Desfazer. Substituir/apagar texto exige confirmação
 * aqui e outra vez no Rust. Sem o OfficeCLI instalado, avisa com
 * clareza — nunca falha em silêncio. Só .docx/.xlsx/.pptx.
 */
export function EditorOffice({ caminho, onAlterado }: { caminho: string; onAlterado: () => void }) {
  const extensao = caminho.split(".").pop()?.toLowerCase() ?? "";
  const editavel = ["docx", "xlsx", "pptx"].includes(extensao);
  const [instalado, setInstalado] = useState<boolean | null>(null);
  const [acao, setAcao] = useState<AcaoEdicaoOffice>("adicionar");
  const [texto, setTexto] = useState("");
  const [procurar, setProcurar] = useState("");
  const [celula, setCelula] = useState("A1");
  const [confirmado, setConfirmado] = useState(false);
  const [aAplicar, setAAplicar] = useState(false);
  const [mensagem, setMensagem] = useState<string | null>(null);
  const [erro, setErro] = useState<string | null>(null);
  const [copia, setCopia] = useState<string | null>(null);

  useEffect(() => {
    let cancelado = false;
    desktop
      .estadoOfficeCli()
      .then((estado) => {
        if (!cancelado) setInstalado(estado.instalado);
      })
      .catch(() => {
        if (!cancelado) setInstalado(false);
      });
    return () => {
      cancelado = true;
    };
  }, []);

  if (!editavel) {
    return (
      <p className="dock-state">
        Este formato só pode ser visto dentro da app. Editar com o OfficeCLI é só para .docx, .xlsx
        e .pptx.
      </p>
    );
  }
  if (instalado === null) return <p className="dock-state">A verificar o OfficeCLI…</p>;
  if (!instalado) {
    return (
      <p className="dock-state">
        O OfficeCLI não está instalado. É um só ficheiro, gratuito — instala-o de
        github.com/iOfficeAI/OfficeCLI (releases) para criares e alterares Word, Excel e PowerPoint
        sem Office instalado.
      </p>
    );
  }

  const precisaConfirmacao = acao !== "adicionar";

  async function aplicar() {
    setAAplicar(true);
    setErro(null);
    setMensagem(null);
    try {
      const resultado = await desktop.editarOffice(caminho, acao, {
        texto: texto || undefined,
        procurar: procurar || undefined,
        celula: extensao === "xlsx" && acao === "adicionar" ? celula : undefined,
        confirmado,
      });
      setMensagem(resultado.mensagem);
      setCopia(resultado.copiaCaminho);
      setConfirmado(false);
      onAlterado();
    } catch (error: unknown) {
      setErro(errorText(error));
    } finally {
      setAAplicar(false);
    }
  }

  async function desfazer() {
    if (!copia) return;
    setAAplicar(true);
    setErro(null);
    try {
      const resultado = await desktop.desfazerOffice(caminho, copia, true);
      setMensagem(resultado.mensagem);
      setCopia(resultado.copiaCaminho);
      onAlterado();
    } catch (error: unknown) {
      setErro(errorText(error));
    } finally {
      setAAplicar(false);
    }
  }

  return (
    <form
      className="editor-office"
      onSubmit={(event) => {
        event.preventDefault();
        void aplicar();
      }}
    >
      <label>
        Alteração
        <select
          value={acao}
          onChange={(event) => {
            setAcao(event.target.value as AcaoEdicaoOffice);
            setConfirmado(false);
          }}
        >
          <option value="adicionar">
            {extensao === "docx"
              ? "Adicionar parágrafo no fim"
              : extensao === "xlsx"
                ? "Escrever numa célula"
                : "Adicionar diapositivo"}
          </option>
          <option value="substituir">Substituir texto</option>
          <option value="apagar_texto">Apagar texto</option>
        </select>
      </label>
      {precisaConfirmacao ? (
        <label>
          Texto a procurar
          <input value={procurar} onChange={(event) => setProcurar(event.target.value)} />
        </label>
      ) : null}
      {acao !== "apagar_texto" ? (
        <label>
          {acao === "substituir" ? "Texto novo" : "Texto"}
          <textarea value={texto} rows={3} onChange={(event) => setTexto(event.target.value)} />
        </label>
      ) : null}
      {extensao === "xlsx" && acao === "adicionar" ? (
        <label>
          Célula (ex. A1)
          <input value={celula} onChange={(event) => setCelula(event.target.value)} />
        </label>
      ) : null}
      {precisaConfirmacao ? (
        <label className="editor-office-confirmar">
          <input
            type="checkbox"
            checked={confirmado}
            onChange={(event) => setConfirmado(event.target.checked)}
          />
          Confirmo: isto apaga ou substitui conteúdo. A cópia do original fica guardada.
        </label>
      ) : null}
      <div className="ficheiros-acoes">
        <Button
          variant="secondary"
          size="sm"
          type="submit"
          disabled={aAplicar || (precisaConfirmacao && !confirmado)}
        >
          {aAplicar ? "A aplicar…" : "Aplicar alteração"}
        </Button>
        {copia ? (
          <Button
            variant="ghost"
            size="sm"
            type="button"
            disabled={aAplicar}
            onClick={() => void desfazer()}
          >
            Desfazer (repor cópia)
          </Button>
        ) : null}
      </div>
      {mensagem ? <p className="dock-state">{mensagem}</p> : null}
      {erro ? <p className="dock-state">{erro}</p> : null}
    </form>
  );
}

import { useEffect, useState } from "react";

import { EditorOffice } from "@/components/editor-office";
import { LeitorPdf } from "@/components/leitor-pdf";
import { Button } from "@/components/ui/button";
import { desktop } from "@/lib/bridge";

function errorText(error: unknown): string {
  return error instanceof Error ? error.message : String(error);
}

/**
 * Visor de documentos Office dentro da app (passo 4c, modelo DeepSeek
 * Harness): o documento é convertido para PDF com o LibreOffice e o
 * PDF é mostrado no leitor de PDF, sem abrir o Word/Excel/PowerPoint
 * noutra janela. Se o LibreOffice não estiver instalado, avisa com
 * clareza — nunca falha em silêncio — e oferece abrir fora da app.
 * O botão Editar abre o editor do 4h (OfficeCLI); depois de uma
 * alteração, o documento é reconvertido e o resultado vê-se aqui.
 */
export function VisorOffice({ caminho, onFechar }: { caminho: string; onFechar: () => void }) {
  const [pdf, setPdf] = useState<string | null>(null);
  const [aConverter, setAConverter] = useState(true);
  const [erro, setErro] = useState<string | null>(null);
  const [semLibreOffice, setSemLibreOffice] = useState(false);
  const [mostrarEditor, setMostrarEditor] = useState(false);
  const [versao, setVersao] = useState(0);

  useEffect(() => {
    // `versao` é o gatilho de reconversão depois de editar (4h): o
    // efeito corre outra vez quando ela muda.
    void versao;
    let cancelado = false;
    async function converter() {
      setAConverter(true);
      setErro(null);
      setSemLibreOffice(false);
      try {
        const estado = await desktop.estadoOffice();
        if (cancelado) return;
        if (!estado.instalado) {
          setSemLibreOffice(true);
          setErro(
            "O LibreOffice não está instalado. Instala o LibreOffice (gratuito) em libreoffice.org para veres documentos do Word, Excel e PowerPoint dentro da app.",
          );
          return;
        }
        const documento = await desktop.converterOffice(caminho);
        if (!cancelado) setPdf(documento.pdfCaminho);
      } catch (error: unknown) {
        if (!cancelado) setErro(errorText(error));
      } finally {
        if (!cancelado) setAConverter(false);
      }
    }
    void converter();
    return () => {
      cancelado = true;
    };
  }, [caminho, versao]);

  if (pdf) {
    return (
      <div className="ficheiros-visor">
        <div className="ficheiros-visor-barra">
          <span className="ficheiros-visor-titulo" title={caminho}>
            {caminho.split(/[\\/]/).pop()}
          </span>
          <Button
            variant="ghost"
            size="sm"
            aria-expanded={mostrarEditor}
            onClick={() => setMostrarEditor((atual) => !atual)}
          >
            {mostrarEditor ? "Fechar edição" : "Editar"}
          </Button>
        </div>
        {mostrarEditor ? (
          <EditorOffice caminho={caminho} onAlterado={() => setVersao((v) => v + 1)} />
        ) : null}
        <LeitorPdf caminho={pdf} onFechar={onFechar} />
      </div>
    );
  }

  return (
    <div className="ficheiros-visor">
      <div className="ficheiros-visor-barra">
        <span className="ficheiros-visor-titulo" title={caminho}>
          {caminho.split(/[\\/]/).pop()}
        </span>
        <Button variant="ghost" size="sm" aria-label="Fechar o documento" onClick={onFechar}>
          Fechar
        </Button>
      </div>
      {aConverter ? (
        <p className="dock-state">A converter o documento…</p>
      ) : (
        <>
          <p className="dock-state">{erro ?? "Não foi possível abrir o documento."}</p>
          {semLibreOffice ? (
            <p className="dock-state">
              O LibreOffice é gratuito e open-source, com cerca de 300–400 MB. Enquanto não estiver
              instalado, podes abrir o documento fora da app.
            </p>
          ) : null}
          <Button
            variant="secondary"
            size="sm"
            onClick={() => void desktop.abrirNoSistema(caminho).catch(() => undefined)}
          >
            Abrir fora da app
          </Button>
        </>
      )}
    </div>
  );
}

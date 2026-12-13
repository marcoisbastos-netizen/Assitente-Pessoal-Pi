import { convertFileSrc, isTauri } from "@tauri-apps/api/core";

import { Button } from "@/components/ui/button";

/**
 * Leitor de PDF dentro da app (passo 4b). O WebView2 tem leitor de PDF
 * embutido; o ficheiro chega-lhe pelo protocolo `asset://`, sem sair
 * da janela e sem instalar nada.
 */
export function LeitorPdf({ caminho, onFechar }: { caminho: string; onFechar: () => void }) {
  if (!isTauri()) {
    return <p className="dock-state">O leitor de PDF só funciona na app de desktop.</p>;
  }
  return (
    <div className="ficheiros-visor">
      <div className="ficheiros-visor-barra">
        <span className="ficheiros-visor-titulo" title={caminho}>
          {caminho.split(/[\\/]/).pop()}
        </span>
        <Button variant="ghost" size="sm" aria-label="Fechar o PDF" onClick={onFechar}>
          Fechar
        </Button>
      </div>
      <iframe className="ficheiros-pdf" title={`PDF: ${caminho}`} src={convertFileSrc(caminho)} />
    </div>
  );
}

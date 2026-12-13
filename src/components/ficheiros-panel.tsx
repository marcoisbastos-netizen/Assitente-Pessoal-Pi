import {
  ChevronLeft,
  FileAudio,
  FileText,
  FileVideo,
  Folder,
  Home,
  Music,
  Search,
} from "lucide-react";
import { useCallback, useEffect, useState } from "react";

import { BlocoNotas } from "@/components/bloco-notas";
import { LeitorMedia } from "@/components/leitor-media";
import { LeitorPdf } from "@/components/leitor-pdf";
import { Button } from "@/components/ui/button";
import { VisorOffice } from "@/components/visor-office";
import { desktop } from "@/lib/bridge";
import type { EntradaFicheiro, FicheiroMedia } from "@/lib/types";

function errorText(error: unknown): string {
  return error instanceof Error ? error.message : String(error);
}

function extensaoDe(nome: string): string {
  return nome.split(".").pop()?.toLowerCase() ?? "";
}

type Vista =
  | { tipo: "pdf"; caminho: string }
  | { tipo: "office"; caminho: string }
  | { tipo: "nota"; caminho: string }
  | { tipo: "media"; lista: FicheiroMedia[]; indice: number }
  | null;

/** Extensões de documentos Office que a app mostra dentro dela (passo 4c). */
const EXTENSOES_OFFICE = ["docx", "doc", "odt", "rtf", "xlsx", "xls", "ods", "pptx", "ppt", "odp"];

type Aba = "explorar" | "media";

const ABAS: { id: Aba; rotulo: string }[] = [
  { id: "explorar", rotulo: "Explorar" },
  { id: "media", rotulo: "Música e vídeo" },
];

/**
 * Painel de ficheiros dentro da app (passo 4b): explorador, leitor de
 * PDF, bloco de notas e leitor de música/vídeo local. Tudo dentro da
 * pasta do utilizador — o lado Rust rejeita qualquer caminho fora dela.
 * Não precisa de projeto aberto: os ficheiros são do utilizador, não
 * do projeto de código.
 */
export function FicheirosPanel() {
  const [aba, setAba] = useState<Aba>("explorar");
  const [caminho, setCaminho] = useState<string | null>(null);
  /** Pilha de pastas visitadas, para o botão "Subir". */
  const [pilha, setPilha] = useState<(string | null)[]>([]);
  const [entradas, setEntradas] = useState<EntradaFicheiro[]>([]);
  const [aCarregar, setACarregar] = useState(false);
  const [erro, setErro] = useState<string | null>(null);
  const [vista, setVista] = useState<Vista>(null);
  const [termoMedia, setTermoMedia] = useState("");
  const [media, setMedia] = useState<FicheiroMedia[]>([]);
  const [aProcurarMedia, setAProcurarMedia] = useState(false);

  const carregarPasta = useCallback(async (novoCaminho: string | null) => {
    setACarregar(true);
    setErro(null);
    try {
      setEntradas(await desktop.listarPasta(novoCaminho));
      setCaminho(novoCaminho);
    } catch (error: unknown) {
      setErro(errorText(error));
    } finally {
      setACarregar(false);
    }
  }, []);

  useEffect(() => {
    void carregarPasta(null);
  }, [carregarPasta]);

  const procurarMedia = useCallback(async (termo: string) => {
    setAProcurarMedia(true);
    setErro(null);
    try {
      setMedia(await desktop.procurarMedia(null, termo));
    } catch (error: unknown) {
      setErro(errorText(error));
    } finally {
      setAProcurarMedia(false);
    }
  }, []);

  useEffect(() => {
    // Só carrega a lista de media uma vez, ao abrir a aba.
    if (aba === "media" && media.length === 0) void procurarMedia("");
  }, [aba, media.length, procurarMedia]);

  async function abrirEntrada(entrada: EntradaFicheiro) {
    if (entrada.ePasta) {
      setVista(null);
      setPilha((anterior) => [...anterior, caminho]);
      await carregarPasta(entrada.caminho);
      return;
    }
    const extensao = extensaoDe(entrada.nome);
    // O que se abre na app fica na Biblioteca (2026-12-13).
    void desktop.registarBiblioteca(entrada.caminho).catch(() => undefined);
    if (extensao === "pdf") {
      setVista({ tipo: "pdf", caminho: entrada.caminho });
    } else if (EXTENSOES_OFFICE.includes(extensao)) {
      // Documento Office: converte para PDF com o LibreOffice e mostra
      // dentro da app (passo 4c) — nunca abre o Word/Excel/PowerPoint.
      setVista({ tipo: "office", caminho: entrada.caminho });
    } else if (extensao === "txt" || extensao === "md") {
      setVista({ tipo: "nota", caminho: entrada.caminho });
    } else if (
      ["mp3", "wav", "ogg", "m4a", "flac", "mp4", "webm", "mkv", "mov", "avi"].includes(extensao)
    ) {
      // A lista de reprodução é a media da pasta atual.
      const lista = await desktop.procurarMedia(caminho, "");
      const indice = lista.findIndex((item) => item.caminho === entrada.caminho);
      setVista({ tipo: "media", lista, indice: Math.max(indice, 0) });
    } else {
      // Tipo que a app não mostra dentro dela: abre fora, na app do sistema.
      try {
        await desktop.abrirNoSistema(entrada.caminho);
      } catch (error: unknown) {
        setErro(errorText(error));
      }
    }
  }

  function iconeEntrada(entrada: EntradaFicheiro) {
    if (entrada.ePasta) return <Folder size={13} aria-hidden="true" />;
    const extensao = extensaoDe(entrada.nome);
    if (["mp3", "wav", "ogg", "m4a", "flac"].includes(extensao)) {
      return <FileAudio size={13} aria-hidden="true" />;
    }
    if (["mp4", "webm", "mkv", "mov", "avi"].includes(extensao)) {
      return <FileVideo size={13} aria-hidden="true" />;
    }
    return <FileText size={13} aria-hidden="true" />;
  }

  const nomePasta = caminho
    ? (caminho.split(/[\\/]/).filter(Boolean).pop() ?? "Pasta")
    : "Pasta do utilizador";

  return (
    <div className="ficheiros-panel">
      <div className="ficheiros-abas" role="tablist" aria-label="Ficheiros">
        {ABAS.map((abaItem) => (
          <button
            key={abaItem.id}
            type="button"
            role="tab"
            aria-selected={aba === abaItem.id}
            onClick={() => {
              setAba(abaItem.id);
              setVista(null);
            }}
          >
            {abaItem.rotulo}
          </button>
        ))}
      </div>

      {vista?.tipo === "pdf" ? (
        <LeitorPdf caminho={vista.caminho} onFechar={() => setVista(null)} />
      ) : vista?.tipo === "office" ? (
        <VisorOffice caminho={vista.caminho} onFechar={() => setVista(null)} />
      ) : vista?.tipo === "nota" ? (
        <BlocoNotas caminho={vista.caminho} onFechar={() => setVista(null)} />
      ) : vista?.tipo === "media" ? (
        <LeitorMedia
          lista={vista.lista}
          indiceInicial={vista.indice}
          onFechar={() => setVista(null)}
        />
      ) : aba === "media" ? (
        <>
          <form
            className="ficheiros-pesquisa"
            onSubmit={(event) => {
              event.preventDefault();
              void procurarMedia(termoMedia);
            }}
          >
            <Search size={13} aria-hidden="true" />
            <input
              type="search"
              aria-label="Procurar música ou vídeo por nome"
              placeholder="Procurar por nome…"
              value={termoMedia}
              onChange={(event) => setTermoMedia(event.target.value)}
            />
            <Button variant="secondary" size="sm" type="submit">
              Procurar
            </Button>
          </form>
          {aProcurarMedia ? <p className="dock-state">A procurar…</p> : null}
          {erro ? <p className="dock-state">{erro}</p> : null}
          <ul className="ficheiros-lista">
            {media.map((item) => (
              <li key={item.caminho}>
                <button
                  type="button"
                  onClick={() => {
                    void desktop.registarBiblioteca(item.caminho).catch(() => undefined);
                    setVista({ tipo: "media", lista: media, indice: media.indexOf(item) });
                  }}
                >
                  {item.tipo === "video" ? (
                    <FileVideo size={13} aria-hidden="true" />
                  ) : (
                    <Music size={13} aria-hidden="true" />
                  )}
                  <span>{item.nome}</span>
                  {!item.suportado ? <span> · formato não suportado</span> : null}
                </button>
              </li>
            ))}
          </ul>
          {media.length === 0 && !aProcurarMedia ? (
            <p className="dock-state">Nenhuma música nem vídeo encontrado.</p>
          ) : null}
        </>
      ) : (
        <>
          <div className="ficheiros-navegacao">
            <Button
              variant="ghost"
              size="compact"
              aria-label="Pasta do utilizador"
              title="Pasta do utilizador"
              onClick={() => {
                setPilha([]);
                void carregarPasta(null);
              }}
            >
              <Home size={13} aria-hidden="true" />
            </Button>
            <Button
              variant="ghost"
              size="compact"
              aria-label="Subir uma pasta"
              title="Subir uma pasta"
              disabled={pilha.length === 0}
              onClick={() => {
                const anterior = pilha[pilha.length - 1] ?? null;
                setPilha((pilhaAtual) => pilhaAtual.slice(0, -1));
                void carregarPasta(anterior);
              }}
            >
              <ChevronLeft size={13} aria-hidden="true" />
            </Button>
            <span className="ficheiros-caminho" title={caminho ?? undefined}>
              {nomePasta}
            </span>
          </div>
          {aCarregar ? <p className="dock-state">A ler a pasta…</p> : null}
          {erro ? <p className="dock-state">{erro}</p> : null}
          <ul className="ficheiros-lista">
            {entradas.map((entrada) => (
              <li key={entrada.caminho}>
                <button type="button" onClick={() => void abrirEntrada(entrada)}>
                  {iconeEntrada(entrada)}
                  <span>{entrada.nome}</span>
                </button>
              </li>
            ))}
          </ul>
          {entradas.length === 0 && !aCarregar ? <p className="dock-state">Pasta vazia.</p> : null}
        </>
      )}
    </div>
  );
}

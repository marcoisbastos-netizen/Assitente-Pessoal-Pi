import { convertFileSrc } from "@tauri-apps/api/core";
import {
  Pause,
  Play,
  Repeat,
  Repeat1,
  Shuffle,
  SkipBack,
  SkipForward,
  Volume2,
  VolumeX,
} from "lucide-react";
import { useEffect, useRef, useState } from "react";

import { Button } from "@/components/ui/button";
import {
  aTocar,
  formatarTempo,
  indiceAnterior,
  type ModoRepeticao,
  proximoIndice,
} from "@/lib/media";
import type { FicheiroMedia } from "@/lib/types";

/**
 * Leitor de música e vídeo local (passo 4b, DEFINICAO.md 7.7). Só
 * ficheiros do PC, servidos pelo protocolo `asset://`, nada de online.
 * Controlos: tocar/parar, seguinte/anterior, volume, repetir e
 * aleatório. `aFalar` baixa o volume enquanto o assistente fala
 * (ducking simples): a música continua, mas não tapa a voz.
 */
export function LeitorMedia({
  lista,
  indiceInicial,
  aFalar,
  onFechar,
}: {
  lista: FicheiroMedia[];
  indiceInicial: number;
  /** Verdadeiro enquanto o assistente está a falar (modo live). */
  aFalar?: boolean;
  onFechar: () => void;
}) {
  const [indice, setIndice] = useState(indiceInicial);
  const [aTocarAgora, setATocarAgora] = useState(false);
  const [volume, setVolume] = useState(0.8);
  const [silenciado, setSilenciado] = useState(false);
  const [repeticao, setRepeticao] = useState<ModoRepeticao>("nenhuma");
  const [aleatorio, setAleatorio] = useState(false);
  const [tempo, setTempo] = useState(0);
  const [duracao, setDuracao] = useState(0);
  const [erro, setErro] = useState<string | null>(null);
  // No Linux (WebKitGTK) o elemento de media nem sempre aceita o
  // protocolo asset:// diretamente; nesse caso o ficheiro é lido
  // uma vez e tocado a partir de um blob. No Windows o asset://
  // funciona e nada disto corre.
  const [srcBlob, setSrcBlob] = useState<string | null>(null);
  const tentouBlob = useRef(false);
  const elemento = useRef<HTMLAudioElement | HTMLVideoElement | null>(null);

  const atual = lista[indice] ?? null;
  const volumeEfetivo = aFalar ? volume * 0.2 : volume;

  useEffect(() => {
    const el = elemento.current;
    // `atual` entra nas dependências para reaplicar o volume quando a
    // faixa muda (o elemento de áudio/vídeo é remontado).
    if (el && atual) el.volume = silenciado ? 0 : volumeEfetivo;
  }, [volumeEfetivo, silenciado, atual]);

  useEffect(() => {
    if (atual) {
      setTempo(0);
      setDuracao(0);
      setErro(null);
      setSrcBlob(null);
      tentouBlob.current = false;
    }
  }, [atual]);

  useEffect(() => {
    return () => {
      if (srcBlob) URL.revokeObjectURL(srcBlob);
    };
  }, [srcBlob]);

  function seguinte() {
    const proximo = proximoIndice(indice, lista.length, repeticao, aleatorio);
    if (proximo >= 0) setIndice(proximo);
  }

  function anterior() {
    setIndice(indiceAnterior(indice, lista.length));
  }

  function aoTerminar() {
    const proximo = proximoIndice(indice, lista.length, repeticao, aleatorio);
    if (proximo >= 0) setIndice(proximo);
    else setATocarAgora(false);
  }

  function ciclarRepeticao() {
    setRepeticao((modo) => (modo === "nenhuma" ? "toda" : modo === "toda" ? "uma" : "nenhuma"));
  }

  if (!atual) return <p className="dock-state">Nada para tocar.</p>;

  const src = srcBlob ?? convertFileSrc(atual.caminho);
  const propsComuns = {
    ref: (el: HTMLAudioElement | HTMLVideoElement | null) => {
      elemento.current = el;
    },
    src,
    onPlay: () => setATocarAgora(true),
    onPause: () => setATocarAgora(false),
    onEnded: aoTerminar,
    onTimeUpdate: (event: React.SyntheticEvent<HTMLAudioElement | HTMLVideoElement>) => {
      setTempo(event.currentTarget.currentTime);
    },
    onLoadedMetadata: (event: React.SyntheticEvent<HTMLAudioElement | HTMLVideoElement>) => {
      setDuracao(event.currentTarget.duration);
      setErro(null);
    },
    onError: () => {
      setATocarAgora(false);
      if (!tentouBlob.current) {
        tentouBlob.current = true;
        void fetch(convertFileSrc(atual.caminho))
          .then((resposta) => {
            if (!resposta.ok) throw new Error(String(resposta.status));
            return resposta.blob();
          })
          .then((blob) => setSrcBlob(URL.createObjectURL(blob)))
          .catch(() =>
            setErro(
              "Não foi possível reproduzir este ficheiro dentro da app. O formato pode não ser suportado neste sistema — tenta abrir fora da app.",
            ),
          );
        return;
      }
      setErro(
        "Não foi possível reproduzir este ficheiro dentro da app. O formato pode não ser suportado neste sistema — tenta abrir fora da app.",
      );
    },
  };

  return (
    <div className="ficheiros-visor">
      <div className="ficheiros-visor-barra">
        <span className="ficheiros-visor-titulo" title={atual.caminho}>
          A tocar: {aTocar(atual)}
        </span>
        <Button variant="ghost" size="sm" onClick={onFechar}>
          Fechar
        </Button>
      </div>
      {!atual.suportado ? (
        <p className="dock-state">Não foi possível tocar {atual.nome}.</p>
      ) : atual.tipo === "video" ? (
        // eslint-disable-next-line jsx-a11y/media-has-caption
        <video className="ficheiros-video" controls={false} {...propsComuns} />
      ) : (
        // eslint-disable-next-line jsx-a11y/media-has-caption
        <audio className="ficheiros-audio" {...propsComuns} />
      )}
      {erro ? <p className="dock-state">{erro}</p> : null}
      <div className="ficheiros-tempo">
        <span>{formatarTempo(tempo)}</span>
        <input
          type="range"
          aria-label="Posição"
          min={0}
          max={duracao || 0}
          step={1}
          value={tempo}
          onChange={(event) => {
            const el = elemento.current;
            if (el) el.currentTime = Number(event.target.value);
            setTempo(Number(event.target.value));
          }}
        />
        <span>{formatarTempo(duracao)}</span>
      </div>
      <fieldset className="ficheiros-acoes" aria-label="Controlos do leitor">
        <Button
          variant="ghost"
          size="icon"
          aria-label="Anterior"
          title="Anterior"
          onClick={anterior}
        >
          <SkipBack size={13} aria-hidden="true" />
        </Button>
        <Button
          variant="primary"
          size="icon"
          aria-label={aTocarAgora ? "Parar" : "Tocar"}
          title={aTocarAgora ? "Parar" : "Tocar"}
          onClick={() => {
            const el = elemento.current;
            if (!el) return;
            if (aTocarAgora) void el.pause();
            else void el.play();
          }}
        >
          {aTocarAgora ? (
            <Pause size={13} aria-hidden="true" />
          ) : (
            <Play size={13} aria-hidden="true" />
          )}
        </Button>
        <Button
          variant="ghost"
          size="icon"
          aria-label="Seguinte"
          title="Seguinte"
          onClick={seguinte}
        >
          <SkipForward size={13} aria-hidden="true" />
        </Button>
        <Button
          variant="ghost"
          size="icon"
          aria-label={silenciado ? "Ativar som" : "Silenciar"}
          title={silenciado ? "Ativar som" : "Silenciar"}
          aria-pressed={silenciado}
          onClick={() => setSilenciado((valor) => !valor)}
        >
          {silenciado ? (
            <VolumeX size={13} aria-hidden="true" />
          ) : (
            <Volume2 size={13} aria-hidden="true" />
          )}
        </Button>
        <input
          type="range"
          aria-label="Volume"
          min={0}
          max={1}
          step={0.05}
          value={volume}
          onChange={(event) => setVolume(Number(event.target.value))}
        />
        <Button
          variant="ghost"
          size="icon"
          aria-label={`Repetir: ${repeticao}`}
          title={`Repetir: ${repeticao}`}
          aria-pressed={repeticao !== "nenhuma"}
          onClick={ciclarRepeticao}
        >
          {repeticao === "uma" ? (
            <Repeat1 size={13} aria-hidden="true" />
          ) : (
            <Repeat size={13} aria-hidden="true" />
          )}
        </Button>
        <Button
          variant="ghost"
          size="icon"
          aria-label="Aleatório"
          title="Aleatório"
          aria-pressed={aleatorio}
          onClick={() => setAleatorio((valor) => !valor)}
        >
          <Shuffle size={13} aria-hidden="true" />
        </Button>
      </fieldset>
      {aFalar ? (
        <p className="dock-state">O assistente está a falar — volume da música baixado.</p>
      ) : null}
    </div>
  );
}

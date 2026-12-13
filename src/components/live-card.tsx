import { Mic, MicOff, PhoneOff, X } from "lucide-react";
import { useCallback, useEffect, useRef, useState } from "react";

import mascote from "@/assets/mascote.webp";
import { desktop } from "@/lib/bridge";
import {
  audioDeBase64,
  blobParaBase64,
  LIMIAR_FALA,
  LIMIAR_INTERROMPER,
  nivelRms,
  textoParaVoz,
} from "@/lib/voz";

type Fase = "pronto" | "a-ouvir" | "a-transcrever" | "a-pensar" | "a-falar" | "silenciado";

const ROTULO: Record<Fase, string> = {
  pronto: "Prime Falar para conversar",
  "a-ouvir": "A ouvir…",
  "a-transcrever": "A perceber o que disseste…",
  "a-pensar": "A pensar…",
  "a-falar": "A falar…",
  silenciado: "Silenciado",
};

/**
 * Cartão flutuante de chamada live da v6, agora com voz real:
 * microfone → STT (provedor configurado) → Pi pelo chat existente →
 * TTS (provedor configurado) → altifalante, em ciclo, como uma chamada.
 * Falar por cima interrompe a leitura; Terminar fecha tudo. Sem
 * Provedor/chave/microfone: o erro aparece aqui.
 */
export function LiveCard({
  open,
  piWorking,
  onClose,
  onConversar,
}: {
  open: boolean;
  piWorking: boolean;
  onClose: () => void;
  /** Envia o texto ao Pi e devolve a resposta em texto. */
  onConversar: (texto: string) => Promise<string>;
}) {
  const [fase, setFase] = useState<Fase>("pronto");
  const [erro, setErro] = useState<string | null>(null);
  const [ultimaFala, setUltimaFala] = useState<string | null>(null);
  const [pos, setPos] = useState<{ x: number; y: number } | null>(null);
  const drag = useRef<{ dx: number; dy: number } | null>(null);
  const card = useRef<HTMLDivElement>(null);

  const ativo = useRef(false);
  const geracao = useRef(0);
  const stream = useRef<MediaStream | null>(null);
  const contextoAudio = useRef<AudioContext | null>(null);
  const analisador = useRef<AnalyserNode | null>(null);
  const gravador = useRef<MediaRecorder | null>(null);
  const leitor = useRef<HTMLAudioElement | null>(null);
  const urlAudio = useRef<string | null>(null);

  const pararLeitura = useCallback(() => {
    leitor.current?.pause();
    leitor.current = null;
    if (urlAudio.current) URL.revokeObjectURL(urlAudio.current);
    urlAudio.current = null;
  }, []);

  const pararTudo = useCallback(() => {
    ativo.current = false;
    geracao.current += 1;
    pararLeitura();
    if (gravador.current && gravador.current.state !== "inactive") gravador.current.stop();
    gravador.current = null;
    stream.current?.getTracks().forEach((track) => {
      track.stop();
    });
    stream.current = null;
    void contextoAudio.current?.close().catch(() => undefined);
    contextoAudio.current = null;
    analisador.current = null;
  }, [pararLeitura]);

  useEffect(() => {
    if (!open) {
      pararTudo();
      setFase("pronto");
    }
    return () => pararTudo();
  }, [open, pararTudo]);

  function nivelAtual(): number {
    const node = analisador.current;
    if (!node) return 0;
    const amostras = new Float32Array(node.fftSize);
    node.getFloatTimeDomainData(amostras);
    return nivelRms(amostras);
  }

  /** Grava até silêncio depois de fala, ou limites de tempo. */
  function ouvirUmaVez(minhaGeracao: number): Promise<Blob | null> {
    return new Promise((resolve) => {
      const media = stream.current;
      if (!media) {
        resolve(null);
        return;
      }
      const pedacos: BlobPart[] = [];
      const recorder = new MediaRecorder(media);
      gravador.current = recorder;
      recorder.ondataavailable = (event) => {
        if (event.data.size > 0) pedacos.push(event.data);
      };
      let falou = false;
      let ultimoSom = Date.now();
      const inicio = Date.now();
      const relogio = window.setInterval(() => {
        if (geracao.current !== minhaGeracao || !ativo.current) {
          window.clearInterval(relogio);
          if (recorder.state !== "inactive") recorder.stop();
          return;
        }
        const agora = Date.now();
        if (nivelAtual() > LIMIAR_FALA) {
          falou = true;
          ultimoSom = agora;
        }
        const silencio = agora - ultimoSom;
        if (
          (falou && silencio > 1200) ||
          agora - inicio > 30000 ||
          (!falou && agora - inicio > 10000)
        ) {
          window.clearInterval(relogio);
          if (recorder.state !== "inactive") recorder.stop();
        }
      }, 100);
      recorder.onstop = () => {
        window.clearInterval(relogio);
        if (!falou || pedacos.length === 0) resolve(null);
        else resolve(new Blob(pedacos, { type: recorder.mimeType || "audio/webm" }));
      };
      recorder.start();
    });
  }

  /** Toca o áudio; falar por cima (nível alto) interrompe. */
  function tocar(blob: Blob, minhaGeracao: number): Promise<void> {
    return new Promise((resolve) => {
      pararLeitura();
      const url = URL.createObjectURL(blob);
      urlAudio.current = url;
      const audio = new Audio(url);
      leitor.current = audio;
      let altoSeguido = 0;
      const relogio = window.setInterval(() => {
        if (geracao.current !== minhaGeracao || !ativo.current) {
          window.clearInterval(relogio);
          audio.pause();
          resolve();
          return;
        }
        if (nivelAtual() > LIMIAR_INTERROMPER) {
          altoSeguido += 1;
          if (altoSeguido >= 3) {
            window.clearInterval(relogio);
            audio.pause();
            resolve();
          }
        } else {
          altoSeguido = 0;
        }
      }, 100);
      const fim = () => {
        window.clearInterval(relogio);
        resolve();
      };
      audio.onended = fim;
      audio.onerror = fim;
      void audio.play().catch(fim);
    });
  }

  async function ciclo(minhaGeracao: number) {
    while (ativo.current && geracao.current === minhaGeracao) {
      setFase("a-ouvir");
      const gravacao = await ouvirUmaVez(minhaGeracao);
      if (!ativo.current || geracao.current !== minhaGeracao) return;
      if (!gravacao) {
        setErro("Não ouvi nada. Prime Falar e tenta outra vez.");
        ativo.current = false;
        setFase("pronto");
        return;
      }
      setFase("a-transcrever");
      const { texto } = await desktop.transcreverAudio(
        await blobParaBase64(gravacao),
        gravacao.type || "audio/webm",
      );
      if (!ativo.current || geracao.current !== minhaGeracao) return;
      setUltimaFala(texto);
      setFase("a-pensar");
      const resposta = await onConversar(texto);
      if (!ativo.current || geracao.current !== minhaGeracao) return;
      const paraLer = textoParaVoz(resposta);
      if (paraLer) {
        setFase("a-falar");
        const audio = await desktop.sintetizarVoz(paraLer);
        if (!ativo.current || geracao.current !== minhaGeracao) return;
        await tocar(audioDeBase64(audio.audioBase64, audio.mime), minhaGeracao);
      }
    }
  }

  async function comecar() {
    setErro(null);
    try {
      if (!navigator.mediaDevices?.getUserMedia) {
        throw new Error("Não foi possível aceder ao microfone.");
      }
      stream.current = await navigator.mediaDevices.getUserMedia({
        audio: { echoCancellation: true, noiseSuppression: true },
      });
    } catch (error) {
      const nome = error instanceof DOMException ? error.name : "";
      setErro(
        nome === "NotAllowedError"
          ? "Permissão do microfone negada. Permite o microfone nas definições do sistema e prime Falar outra vez."
          : nome === "NotFoundError"
            ? "Não foi encontrado nenhum microfone. Liga um e prime Falar outra vez."
            : error instanceof Error
              ? error.message
              : "Não foi possível abrir o microfone.",
      );
      setFase("pronto");
      return;
    }
    const contexto = new AudioContext();
    contextoAudio.current = contexto;
    const fonte = contexto.createMediaStreamSource(stream.current);
    const node = contexto.createAnalyser();
    node.fftSize = 2048;
    fonte.connect(node);
    analisador.current = node;
    ativo.current = true;
    geracao.current += 1;
    const minhaGeracao = geracao.current;
    try {
      await ciclo(minhaGeracao);
    } catch (error) {
      if (geracao.current === minhaGeracao) {
        setErro(error instanceof Error ? error.message : String(error));
        ativo.current = false;
        setFase("pronto");
      }
    }
  }

  function silenciar() {
    if (fase === "silenciado") {
      void comecar();
      return;
    }
    pararTudo();
    setFase("silenciado");
  }

  function terminar() {
    pararTudo();
    setFase("pronto");
    onClose();
  }

  if (!open) return null;

  const estado =
    fase === "a-pensar" || (piWorking && fase === "pronto") ? "A pensar…" : ROTULO[fase];
  const aConversar = fase !== "pronto" && fase !== "silenciado";

  function clamp(x: number, y: number) {
    const el = card.current;
    const parent = el?.offsetParent as HTMLElement | null;
    if (!el || !parent) return { x, y };
    return {
      x: Math.min(Math.max(0, x), Math.max(0, parent.clientWidth - el.offsetWidth)),
      y: Math.min(Math.max(0, y), Math.max(0, parent.clientHeight - el.offsetHeight)),
    };
  }

  return (
    <div
      ref={card}
      className="live-card"
      role="dialog"
      aria-label="Chamada live por voz"
      style={pos ? { left: pos.x, top: pos.y, right: "auto", bottom: "auto" } : undefined}
    >
      <button
        type="button"
        className="live-drag"
        aria-label="Mover cartão live (setas do teclado; duplo clique repõe)"
        onPointerDown={(event) => {
          const el = card.current;
          if (!el) return;
          const rect = el.getBoundingClientRect();
          const parent = (el.offsetParent as HTMLElement | null)?.getBoundingClientRect();
          drag.current = {
            dx: event.clientX - rect.left,
            dy: event.clientY - rect.top,
          };
          if (!pos && parent) {
            setPos({ x: rect.left - parent.left, y: rect.top - parent.top });
          }
          event.currentTarget.setPointerCapture(event.pointerId);
        }}
        onPointerMove={(event) => {
          if (!drag.current || !card.current) return;
          const parent = (card.current.offsetParent as HTMLElement | null)?.getBoundingClientRect();
          if (!parent) return;
          setPos(
            clamp(
              event.clientX - parent.left - drag.current.dx,
              event.clientY - parent.top - drag.current.dy,
            ),
          );
        }}
        onPointerUp={() => {
          drag.current = null;
        }}
        onDoubleClick={() => setPos(null)}
        onKeyDown={(event) => {
          const passo = 16;
          const base = pos ?? { x: 0, y: 0 };
          if (event.key === "ArrowLeft") setPos(clamp(base.x - passo, base.y));
          else if (event.key === "ArrowRight") setPos(clamp(base.x + passo, base.y));
          else if (event.key === "ArrowUp") setPos(clamp(base.x, base.y - passo));
          else if (event.key === "ArrowDown") setPos(clamp(base.x, base.y + passo));
          else return;
          event.preventDefault();
        }}
      >
        <span className="live-grip" aria-hidden />
      </button>
      <button type="button" className="live-close" aria-label="Fechar live" onClick={terminar}>
        <X size={18} aria-hidden />
      </button>
      <div className="live-mascot-wrap">
        <span className="live-ring" aria-hidden />
        <span className="live-ring live-ring-2" aria-hidden />
        <img src={mascote} alt="Mascote do assistente" className="live-mascot" />
      </div>
      <div className="live-state" aria-live="polite">
        {estado}
      </div>
      <div className="live-waves" aria-hidden>
        {[0, 1, 2, 3, 4].map((index) => (
          <span key={index} style={{ animationDelay: `${index * 120}ms` }} />
        ))}
      </div>
      {ultimaFala && aConversar ? <p className="live-note">“{ultimaFala}”</p> : null}
      {erro ? (
        <p className="live-note live-erro" role="alert">
          {erro}
        </p>
      ) : null}
      <div className="live-actions">
        {aConversar ? (
          <button type="button" aria-label="Silenciar" onClick={silenciar}>
            <MicOff size={22} aria-hidden />
          </button>
        ) : (
          <button type="button" aria-label="Falar" onClick={() => void comecar()}>
            <Mic size={22} aria-hidden /> Falar
          </button>
        )}
        <button type="button" className="live-end" aria-label="Terminar chamada" onClick={terminar}>
          <PhoneOff size={22} aria-hidden /> Terminar
        </button>
      </div>
      <p className="live-note">Fala por cima para interromper.</p>
    </div>
  );
}

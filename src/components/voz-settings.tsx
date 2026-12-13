import { useCallback, useEffect, useState } from "react";

import { Button } from "@/components/ui/button";
import { desktop } from "@/lib/bridge";
import type { AppSettings, EstadoVoz } from "@/lib/types";
import { appStore } from "@/stores/app-store";

/**
 * Provedor de IA configurado manualmente (correção de Samuel,
 * 2026-12-13): o projeto não depende do FreeLLMAPI — é só uma
 * predefinição entre outras. Endereço OpenAI-compatível, chave no
 * cofre do SO e modelos editáveis; vazio ou "auto" deixa o provedor
 * escolher, incluindo o modelo de embeddings.
 */
const PREDEFINICOES: Record<
  string,
  { baseUrl: string; chat: string; embedding: string; stt: string; tts: string; voz: string }
> = {
  FreeLLMAPI: {
    baseUrl: "http://localhost:3001/v1",
    chat: "auto",
    embedding: "auto",
    stt: "auto",
    tts: "gemini-2.5-flash-preview-tts",
    voz: "Kore",
  },
  Gemini: {
    baseUrl: "https://generativelanguage.googleapis.com/v1beta/openai/",
    chat: "auto",
    embedding: "auto",
    stt: "auto",
    tts: "gemini-2.5-flash-preview-tts",
    voz: "Kore",
  },
  Groq: {
    baseUrl: "https://api.groq.com/openai/v1",
    chat: "auto",
    embedding: "auto",
    stt: "whisper-large-v3-turbo",
    tts: "auto",
    voz: "auto",
  },
};

export function VozSettings({ settings }: { settings: AppSettings }) {
  const [estado, setEstado] = useState<EstadoVoz | null>(null);
  const [chave, setChave] = useState("");
  const [erro, setErro] = useState<string | null>(null);
  const [nome, setNome] = useState(settings.provedorNome ?? "FreeLLMAPI");
  const [baseUrl, setBaseUrl] = useState(settings.vozBaseUrl ?? "http://localhost:3001/v1");
  const [modeloChat, setModeloChat] = useState(settings.provedorModeloChat ?? "auto");
  const [modeloEmbedding, setModeloEmbedding] = useState(
    settings.provedorModeloEmbedding ?? "auto",
  );
  const [modeloStt, setModeloStt] = useState(settings.vozModeloStt ?? "auto");
  const [modeloTts, setModeloTts] = useState(settings.vozModeloTts ?? "auto");
  const [voz, setVoz] = useState(settings.vozNome ?? "Kore");

  const verificar = useCallback(async () => {
    try {
      setEstado(await desktop.estadoVoz());
      setErro(null);
    } catch (error) {
      setErro(error instanceof Error ? error.message : String(error));
    }
  }, []);

  useEffect(() => {
    void verificar();
  }, [verificar]);

  function aplicarPredefinicao(escolha: string) {
    setNome(escolha);
    const predefinicao = PREDEFINICOES[escolha];
    if (!predefinicao) return;
    setBaseUrl(predefinicao.baseUrl);
    setModeloChat(predefinicao.chat);
    setModeloEmbedding(predefinicao.embedding);
    setModeloStt(predefinicao.stt);
    setModeloTts(predefinicao.tts);
    setVoz(predefinicao.voz);
  }

  async function guardar() {
    try {
      await appStore.updateSettings({
        provedorNome: nome,
        vozBaseUrl: baseUrl.trim(),
        provedorModeloChat: modeloChat.trim(),
        provedorModeloEmbedding: modeloEmbedding.trim(),
        vozModeloStt: modeloStt.trim(),
        vozModeloTts: modeloTts.trim(),
        vozNome: voz.trim(),
      });
      if (chave.trim()) {
        await desktop.definirChaveVoz(chave.trim());
        setChave("");
      }
      await verificar();
    } catch (error) {
      setErro(error instanceof Error ? error.message : String(error));
    }
  }

  const campo = (
    rotulo: string,
    valor: string,
    mudar: (valor: string) => void,
    ajuda: string,
    tipo = "text",
  ) => (
    <div className="setting-row">
      <span>
        <strong>{rotulo}</strong>
        <small>{ajuda}</small>
      </span>
      <input
        type={tipo}
        value={valor}
        aria-label={rotulo}
        style={{ flex: 1, minWidth: 0 }}
        onChange={(event) => mudar(event.target.value)}
      />
    </div>
  );

  return (
    <section className="settings-section">
      <h3>Provedor de IA</h3>
      <p>
        <small>{estado === null ? "A verificar o provedor…" : estado.mensagem}</small>
      </p>
      <div className="setting-row">
        <span>
          <strong>Predefinição</strong>
          <small>Preenche os campos abaixo; podes mudar tudo à mão.</small>
        </span>
        <select
          aria-label="Predefinição do provedor"
          value={nome}
          onChange={(event) => aplicarPredefinicao(event.target.value)}
        >
          <option value="FreeLLMAPI">FreeLLMAPI</option>
          <option value="Gemini">Gemini direto</option>
          <option value="Groq">Groq</option>
          <option value="Personalizado">Personalizado</option>
        </select>
      </div>
      {campo("Endereço base", baseUrl, setBaseUrl, "Endereço OpenAI-compatível do provedor.")}
      {campo(
        "Chave do provedor",
        chave,
        setChave,
        estado?.temChave
          ? "Já há uma chave guardada no cofre do sistema. Escreve outra para substituir."
          : "Fica no cofre do sistema, nunca no ficheiro de definições.",
        "password",
      )}
      {campo(
        "Modelo de conversa",
        modeloChat,
        setModeloChat,
        "Vazio ou “auto”: o provedor escolhe.",
      )}
      {campo(
        "Modelo de embeddings",
        modeloEmbedding,
        setModeloEmbedding,
        "Vazio ou “auto”: o provedor escolhe.",
      )}
      {campo(
        "Modelo de audição (STT)",
        modeloStt,
        setModeloStt,
        "Vazio ou “auto”: o provedor escolhe.",
      )}
      {campo(
        "Modelo de voz (TTS)",
        modeloTts,
        setModeloTts,
        "Vazio ou “auto”: o provedor escolhe.",
      )}
      {campo("Voz", voz, setVoz, "Nome da voz do provedor, por exemplo Kore.")}
      {erro ? (
        <p role="alert">
          <small>{erro}</small>
        </p>
      ) : null}
      <div className="setting-actions">
        <Button size="sm" onClick={() => void guardar()}>
          Guardar provedor
        </Button>
        <Button size="sm" onClick={() => void verificar()}>
          Verificar outra vez
        </Button>
        {estado?.temChave ? (
          <Button
            size="sm"
            onClick={() =>
              void desktop
                .apagarChaveVoz()
                .then(verificar)
                .catch((error: unknown) =>
                  setErro(error instanceof Error ? error.message : String(error)),
                )
            }
          >
            Apagar chave
          </Button>
        ) : null}
      </div>
    </section>
  );
}

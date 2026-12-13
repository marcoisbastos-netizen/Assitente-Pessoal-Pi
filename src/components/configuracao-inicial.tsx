import { useState } from "react";

import mascote from "@/assets/mascote.webp";
import { Button } from "@/components/ui/button";
import { appStore, useAppStore } from "@/stores/app-store";

/**
 * Configuração inicial (primeira abertura): simples, para qualquer
 * pessoa — nome, nome do assistente, arranque e permissões.
 * O provedor de IA e a chave tratam-se nas Configurações.
 * Pode saltar-se e configurar depois (DEFINICAO 1.13).
 */
export function ConfiguracaoInicial({ onConfiguracoes }: { onConfiguracoes: () => void }) {
  const settings = useAppStore((snapshot) => snapshot.settings);
  const [nome, setNome] = useState(settings.nomeUtilizador ?? "");
  const [nomeAssistente, setNomeAssistente] = useState(settings.nomeAssistente ?? "Assistente");
  const [arranque, setArranque] = useState(settings.autostart !== false);
  const [aGuardar, setAGuardar] = useState(false);

  async function concluir() {
    setAGuardar(true);
    try {
      await appStore.updateSettings({
        nomeUtilizador: nome.trim(),
        nomeAssistente: nomeAssistente.trim() || "Assistente",
        autostart: arranque,
        configuracaoInicialFeita: true,
      });
    } finally {
      setAGuardar(false);
    }
  }

  return (
    <div className="setup-state configuracao-inicial">
      <img src={mascote} alt="" className="assistente-setup-mascot" />
      <h1>Olá! Vamos preparar o teu assistente.</h1>
      <p>Três coisas rápidas. Podes mudar tudo depois nas Configurações.</p>
      <label>
        O teu nome
        <input
          value={nome}
          onChange={(event) => setNome(event.target.value)}
          placeholder="Como te chamas?"
          aria-label="O teu nome"
        />
      </label>
      <label>
        Nome do assistente
        <input
          value={nomeAssistente}
          onChange={(event) => setNomeAssistente(event.target.value)}
          aria-label="Nome do assistente"
        />
      </label>
      <label>
        <input
          type="checkbox"
          checked={arranque}
          onChange={(event) => setArranque(event.target.checked)}
        />{" "}
        Abrir quando o computador liga (para os lembretes funcionarem)
      </label>
      <p>
        O assistente pode ler e abrir ficheiros e criar tarefas sozinho. Apagar, enviar mensagens em
        teu nome, gastar dinheiro e desligar o computador pedem sempre a tua confirmação.
      </p>
      <div>
        <Button variant="primary" disabled={aGuardar} onClick={() => void concluir()}>
          Começar
        </Button>
        <Button
          onClick={() => {
            void concluir().then(onConfiguracoes);
          }}
        >
          Escolher o provedor de IA
        </Button>
        <Button onClick={() => void appStore.updateSettings({ configuracaoInicialFeita: true })}>
          Saltar por agora
        </Button>
      </div>
    </div>
  );
}

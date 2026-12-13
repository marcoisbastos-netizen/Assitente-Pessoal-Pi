import { Bell, RefreshCw, Settings, Trash2 } from "lucide-react";
import { useCallback, useEffect, useRef, useState } from "react";

import { Button } from "@/components/ui/button";
import { desktop } from "@/lib/bridge";
import type { EstadoLeituraNotificacoes } from "@/lib/types";

function errorText(error: unknown): string {
  return error instanceof Error ? error.message : String(error);
}

function quando(quandoUnix: number | null): string {
  if (quandoUnix === null) return "";
  return new Date(quandoUnix * 1000).toLocaleTimeString([], {
    hour: "2-digit",
    minute: "2-digit",
  });
}

/**
 * Notificações do Windows (passo 4g): lê os toasts ativos pelo WinRT
 * `UserNotificationListener`, em Rust.
 *
 * Não há evento de alteração fiável numa app não empacotada, por isso
 * o painel pergunta de 5 em 5 segundos — só enquanto está aberto (o
 * dock desmonta o painel ao fechar, e o intervalo morre com ele).
 * Sem permissão, o Windows devolve a lista vazia em silêncio; aqui
 * mostra-se sempre o estado de acesso e o que fazer.
 *
 * Privacidade: o conteúdo lido não é guardado — fica só na memória
 * deste painel e desaparece ao fechá-lo.
 */
export function NotificacoesPanel() {
  const [estado, setEstado] = useState<EstadoLeituraNotificacoes | null>(null);
  const [erro, setErro] = useState<string | null>(null);
  const [aPedir, setAPedir] = useState(false);
  const [aDispensar, setADispensar] = useState<number | null>(null);
  const vivo = useRef(true);

  const carregar = useCallback(async () => {
    try {
      const leitura = await desktop.listarNotificacoesWindows();
      if (!vivo.current) return;
      setEstado(leitura);
      setErro(null);
    } catch (error) {
      if (!vivo.current) return;
      setErro(errorText(error));
    }
  }, []);

  useEffect(() => {
    vivo.current = true;
    void carregar();
    // Polling só com o painel aberto: sem evento fiável do Windows,
    // perguntar de 5 em 5 segundos é o caminho (PESQUISA-APIS-SO 1.3).
    const intervalo = window.setInterval(() => void carregar(), 5000);
    return () => {
      vivo.current = false;
      window.clearInterval(intervalo);
    };
  }, [carregar]);

  const pedirPermissao = async () => {
    setAPedir(true);
    try {
      await desktop.pedirAcessoNotificacoes();
      await carregar();
    } catch (error) {
      setErro(errorText(error));
    } finally {
      setAPedir(false);
    }
  };

  const abrirDefinicoes = async () => {
    try {
      await desktop.abrirDefinicoesNotificacoes();
      setErro(null);
    } catch (error) {
      setErro(errorText(error));
    }
  };

  const dispensar = async (id: number) => {
    setADispensar(id);
    try {
      await desktop.dispensarNotificacaoWindows(id);
      await carregar();
    } catch (error) {
      setErro(errorText(error));
    } finally {
      setADispensar(null);
    }
  };

  const permitido = estado?.acesso === "permitido";

  return (
    <div className="notificacoes-panel">
      <div className="notificacoes-barra">
        <span className="notificacoes-titulo">
          <Bell size={13} aria-hidden="true" /> Notificações do Windows
        </span>
        <Button
          variant="ghost"
          size="compact"
          aria-label="Atualizar notificações"
          title="Atualizar"
          onClick={() => void carregar()}
        >
          <RefreshCw size={13} aria-hidden="true" />
        </Button>
      </div>

      {erro ? (
        <p className="notificacoes-erro" role="alert">
          {erro}
        </p>
      ) : null}

      {estado === null && !erro ? (
        <p className="notificacoes-vazio" aria-busy="true">
          A ler as notificações…
        </p>
      ) : null}

      {estado !== null && !permitido ? (
        <div className="notificacoes-permissao">
          <p>{estado.mensagem ?? "Sem permissão para ler notificações."}</p>
          {estado.suportado ? (
            <div className="notificacoes-acoes">
              {estado.acesso === "nao_definido" ? (
                <Button size="sm" disabled={aPedir} onClick={() => void pedirPermissao()}>
                  {aPedir ? "A pedir…" : "Pedir permissão"}
                </Button>
              ) : null}
              <Button size="sm" variant="ghost" onClick={() => void abrirDefinicoes()}>
                <Settings size={13} aria-hidden="true" /> Abrir definições do Windows
              </Button>
              <Button size="sm" variant="ghost" onClick={() => void carregar()}>
                Verificar outra vez
              </Button>
            </div>
          ) : null}
        </div>
      ) : null}

      {permitido && estado.notificacoes.length === 0 ? (
        <p className="notificacoes-vazio">Sem notificações ativas no centro de notificações.</p>
      ) : null}

      {permitido && estado.notificacoes.length > 0 ? (
        <ul className="notificacoes-lista">
          {estado.notificacoes.map((notificacao) => (
            <li key={notificacao.id} className="notificacoes-item">
              <div className="notificacoes-item-texto">
                <span className="notificacoes-app">
                  {notificacao.app || "Aplicação"}
                  {notificacao.quandoUnix !== null ? ` · ${quando(notificacao.quandoUnix)}` : ""}
                </span>
                {notificacao.titulo ? <strong>{notificacao.titulo}</strong> : null}
                {notificacao.texto ? <span>{notificacao.texto}</span> : null}
              </div>
              <Button
                variant="ghost"
                size="compact"
                aria-label={`Dispensar notificação de ${notificacao.app || "aplicação"}`}
                title="Dispensar"
                disabled={aDispensar === notificacao.id}
                onClick={() => void dispensar(notificacao.id)}
              >
                <Trash2 size={13} aria-hidden="true" />
              </Button>
            </li>
          ))}
        </ul>
      ) : null}

      <p className="notificacoes-nota">
        Só as notificações ainda ativas aparecem aqui. Nada disto é guardado — fica só na memória
        enquanto o painel está aberto.
      </p>
    </div>
  );
}

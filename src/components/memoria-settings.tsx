import { useEffect, useState } from "react";

import { Button } from "@/components/ui/button";
import { desktop } from "@/lib/bridge";
import type { EstadoMemoria, ResultadoMemoria } from "@/lib/types";

const CAMPOS: { id: string; rotulo: string; ajuda: string; chave: keyof EstadoMemoria }[] = [
  {
    id: "utilizador",
    rotulo: "Quem és tu",
    ajuda: "Nome, contexto, projetos e preferências. O assistente carrega isto ao iniciar.",
    chave: "utilizador",
  },
  {
    id: "memoria",
    rotulo: "Memória rápida",
    ajuda: "Resumo do que importa lembrar. Carrega ao iniciar, sem vetor. Máximo 5000 caracteres.",
    chave: "memoriaRapida",
  },
  {
    id: "regras",
    rotulo: "Regras",
    ajuda: "O que pode fazer sozinho, o que confirma sempre e o que nunca guarda.",
    chave: "regras",
  },
];

/**
 * Secção Memória das Configurações (passo 5): ver, corrigir e apagar
 * o que o assistente guardou — DEFINICAO 1.14. Tudo local, em
 * ~/.assistente-pessoal/. Senhas, códigos e cartões nunca entram.
 */
export function MemoriaSettings() {
  const [estado, setEstado] = useState<EstadoMemoria | null>(null);
  const [textos, setTextos] = useState<Record<string, string>>({});
  const [resumo, setResumo] = useState("");
  const [confirmarApagar, setConfirmarApagar] = useState<string | null>(null);
  const [consulta, setConsulta] = useState("");
  const [novoFacto, setNovoFacto] = useState("");
  const [resultados, setResultados] = useState<ResultadoMemoria[] | null>(null);
  const [mensagem, setMensagem] = useState<string | null>(null);
  const [erro, setErro] = useState<string | null>(null);

  function recarregar() {
    desktop
      .estadoMemoria()
      .then((novo) => {
        setEstado(novo);
        setTextos({
          utilizador: novo.utilizador,
          memoria: novo.memoriaRapida,
          regras: novo.regras,
        });
        setResumo(novo.resumoUltimaSessao);
      })
      .catch((error: unknown) => setErro(error instanceof Error ? error.message : String(error)));
  }

  useEffect(recarregar, []);

  function mostrarErro(error: unknown) {
    setErro(error instanceof Error ? error.message : String(error));
    setMensagem(null);
  }

  return (
    <section className="settings-section">
      <h3>Memória</h3>
      <p>
        <small>
          O que o assistente sabe de ti e de si mesmo, guardado só neste PC
          {estado ? ` (${estado.pastaDados})` : ""}. Podes ver, corrigir e apagar quando quiseres.
          Senhas, códigos, chaves e cartões nunca são guardados.
        </small>
      </p>
      {erro ? (
        <p role="alert">
          <small>{erro}</small>
        </p>
      ) : null}
      {mensagem ? (
        <p>
          <small>{mensagem}</small>
        </p>
      ) : null}

      {estado ? (
        <div className="setting-row">
          <span>
            <strong>Identidade</strong>
            <small>Segue o nome e o tom definidos acima. É isto que ele carrega ao iniciar.</small>
          </span>
          <pre style={{ whiteSpace: "pre-wrap", margin: 0, flex: 1, minWidth: 0 }}>
            <small>{estado.identidade}</small>
          </pre>
        </div>
      ) : null}

      {CAMPOS.map((campo) => (
        <div key={campo.id} style={{ marginBottom: 16 }}>
          <p style={{ marginBottom: 4 }}>
            <strong>{campo.rotulo}</strong>
            <br />
            <small>{campo.ajuda}</small>
          </p>
          <textarea
            aria-label={campo.rotulo}
            rows={6}
            style={{ width: "100%", boxSizing: "border-box" }}
            value={textos[campo.id] ?? ""}
            onChange={(event) =>
              setTextos((atual) => ({ ...atual, [campo.id]: event.target.value }))
            }
          />
          <span style={{ display: "flex", gap: 8, marginTop: 6 }}>
            <Button
              size="sm"
              onClick={() =>
                desktop
                  .guardarMemoriaRapida(campo.id, textos[campo.id] ?? "")
                  .then(() => {
                    setErro(null);
                    setMensagem(`${campo.rotulo}: guardado.`);
                    recarregar();
                  })
                  .catch(mostrarErro)
              }
            >
              Guardar
            </Button>
            {confirmarApagar === campo.id ? (
              <>
                <Button
                  size="sm"
                  onClick={() =>
                    desktop
                      .apagarMemoriaRapida(campo.id, true)
                      .then(() => {
                        setConfirmarApagar(null);
                        setErro(null);
                        setMensagem(`${campo.rotulo}: apagado. Esquecer é esquecer.`);
                        recarregar();
                      })
                      .catch(mostrarErro)
                  }
                >
                  Confirmar apagar
                </Button>
                <Button size="sm" onClick={() => setConfirmarApagar(null)}>
                  Cancelar
                </Button>
              </>
            ) : (
              <Button size="sm" onClick={() => setConfirmarApagar(campo.id)}>
                Apagar
              </Button>
            )}
          </span>
        </div>
      ))}

      <div style={{ marginBottom: 16 }}>
        <p style={{ marginBottom: 4 }}>
          <strong>O que ficou a meio</strong>
          <br />
          <small>
            Resumo da última sessão, para retomar sem começar do zero. Só o resumo — nunca a
            conversa inteira.
          </small>
        </p>
        <textarea
          aria-label="Resumo da última sessão"
          rows={3}
          style={{ width: "100%", boxSizing: "border-box" }}
          value={resumo}
          onChange={(event) => setResumo(event.target.value)}
        />
        <span style={{ display: "flex", gap: 8, marginTop: 6 }}>
          <Button
            size="sm"
            onClick={() =>
              desktop
                .guardarResumoSessao(resumo)
                .then(() => {
                  setErro(null);
                  setMensagem("Resumo guardado — retoma daqui na próxima sessão.");
                })
                .catch(mostrarErro)
            }
          >
            Guardar resumo
          </Button>
        </span>
      </div>

      <div>
        <p style={{ marginBottom: 4 }}>
          <strong>Memória de longo prazo</strong>
          <br />
          <small>
            {estado ? `${estado.totalVetorial} facto(s) guardados. ` : ""}
            {estado && !estado.temChave
              ? "Falta a chave do provedor, acima, para guardar factos novos."
              : "Só é consultada quando pedes."}
          </small>
        </p>
        <span style={{ display: "flex", gap: 8, marginBottom: 8 }}>
          <input
            aria-label="Facto para guardar na memória de longo prazo"
            placeholder="Um facto para ele lembrar…"
            style={{ flex: 1, minWidth: 0 }}
            value={novoFacto}
            onChange={(event) => setNovoFacto(event.target.value)}
          />
          <Button
            size="sm"
            onClick={() =>
              desktop
                .guardarMemoriaVetorial(novoFacto)
                .then(() => {
                  setNovoFacto("");
                  setErro(null);
                  setMensagem("Facto guardado na memória de longo prazo.");
                  recarregar();
                })
                .catch(mostrarErro)
            }
          >
            Guardar facto
          </Button>
        </span>
        <span style={{ display: "flex", gap: 8 }}>
          <input
            aria-label="Pesquisar na memória"
            placeholder="Pesquisar na memória…"
            style={{ flex: 1, minWidth: 0 }}
            value={consulta}
            onChange={(event) => setConsulta(event.target.value)}
          />
          <Button
            size="sm"
            onClick={() =>
              desktop
                .pesquisarMemoriaVetorial(consulta, 5)
                .then((lista) => {
                  setResultados(lista);
                  setErro(null);
                })
                .catch(mostrarErro)
            }
          >
            Pesquisar
          </Button>
        </span>
        {resultados !== null ? (
          resultados.length === 0 ? (
            <p>
              <small>Nada encontrado na memória com isso.</small>
            </p>
          ) : (
            <ul className="configuracoes-lista">
              {resultados.map((resultado) => (
                <li key={`${resultado.criadoEm}-${resultado.texto}`}>
                  {resultado.texto}
                  <small>
                    {" "}
                    — {resultado.categoria}, {resultado.criadoEm}
                    {resultado.semelhanca > 0
                      ? `, semelhança ${Math.round(resultado.semelhanca * 100)}%`
                      : ""}
                  </small>
                </li>
              ))}
            </ul>
          )
        ) : null}
      </div>
    </section>
  );
}

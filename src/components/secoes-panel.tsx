import { openUrl } from "@tauri-apps/plugin-opener";
import {
  BookOpen,
  CheckCircle2,
  Download,
  Lightbulb,
  Newspaper,
  Play,
  Plus,
  Search,
  Sparkles,
  Target,
  Trash2,
} from "lucide-react";
import { useCallback, useEffect, useState } from "react";

import { desktop } from "@/lib/bridge";
import { abrirConfiguracoes } from "@/lib/modo-programador";
import type {
  EstadoFeed,
  Ideia,
  InstalacaoBiblioteca,
  ItemLoja,
  NoticiaFeed,
  Objetivo,
  VideoYoutube,
} from "@/lib/types";
import { appStore } from "@/stores/app-store";

function errorText(error: unknown): string {
  return error instanceof Error ? error.message : String(error);
}

/** Confirmação em dois passos para apagar (DEFINICAO.md 1.15). */
function BotaoApagar({
  rotulo,
  confirmar,
  onConfirmar,
  onCancelar,
  onPedir,
}: {
  rotulo: string;
  confirmar: boolean;
  onConfirmar: () => void;
  onCancelar: () => void;
  onPedir: () => void;
}) {
  if (confirmar) {
    return (
      <span className="tarefa-confirmar">
        <button type="button" onClick={onConfirmar}>
          Apagar mesmo
        </button>
        <button type="button" onClick={onCancelar}>
          Cancelar
        </button>
      </span>
    );
  }
  return (
    <button type="button" className="tarefa-apagar" aria-label={rotulo} onClick={onPedir}>
      <Trash2 size={18} aria-hidden />
    </button>
  );
}

// ------------------------------------------------------------------
// Objetivos
// ------------------------------------------------------------------

export function ObjetivosPanel() {
  const [objetivos, setObjetivos] = useState<Objetivo[] | null>(null);
  const [titulo, setTitulo] = useState("");
  const [erro, setErro] = useState<string | null>(null);
  const [confirmarApagar, setConfirmarApagar] = useState<string | null>(null);

  const carregar = useCallback(async () => {
    try {
      setObjetivos(await desktop.listarObjetivos());
      setErro(null);
    } catch (error) {
      setErro(errorText(error));
    }
  }, []);

  useEffect(() => {
    void carregar();
  }, [carregar]);

  async function adicionar() {
    if (!titulo.trim()) return;
    try {
      await desktop.criarObjetivo({ titulo: titulo.trim() });
      setTitulo("");
      await carregar();
    } catch (error) {
      setErro(errorText(error));
    }
  }

  async function progresso(objetivo: Objetivo, valor: number) {
    try {
      await desktop.definirProgressoObjetivo(objetivo.id, valor);
      await carregar();
    } catch (error) {
      setErro(errorText(error));
    }
  }

  const ativos = (objetivos ?? []).filter((item) => !item.concluido);
  const concluidos = (objetivos ?? []).filter((item) => item.concluido);

  function cartao(objetivo: Objetivo) {
    return (
      <li key={objetivo.id} className="seccao-cartao" data-feita={objetivo.concluido || undefined}>
        <div className="seccao-cartao-topo">
          <Target size={22} aria-hidden />
          <strong>{objetivo.titulo}</strong>
          <span className="seccao-progresso-num">{objetivo.progresso}%</span>
          <BotaoApagar
            rotulo={`Apagar objetivo ${objetivo.titulo}`}
            confirmar={confirmarApagar === objetivo.id}
            onPedir={() => setConfirmarApagar(objetivo.id)}
            onCancelar={() => setConfirmarApagar(null)}
            onConfirmar={() => {
              void desktop
                .apagarObjetivo(objetivo.id)
                .then(carregar)
                .catch((error: unknown) => setErro(errorText(error)));
              setConfirmarApagar(null);
            }}
          />
        </div>
        {objetivo.descricao && objetivo.descricao !== objetivo.titulo && (
          <p className="seccao-descricao">{objetivo.descricao}</p>
        )}
        <div className="seccao-barra" aria-hidden>
          <span style={{ width: `${objetivo.progresso}%` }} />
        </div>
        <div className="seccao-acoes">
          {[0, 25, 50, 75, 100].map((valor) => (
            <button
              key={valor}
              type="button"
              data-on={objetivo.progresso === valor || undefined}
              onClick={() => void progresso(objetivo, valor)}
            >
              {valor === 100 ? "Concluir" : `${valor}%`}
            </button>
          ))}
        </div>
      </li>
    );
  }

  return (
    <div className="seccao">
      <h1>Objetivos</h1>
      <p className="seccao-intro">O que queres alcançar, com o progresso de cada um.</p>
      {erro && <p className="assistente-panel-erro">{erro}</p>}
      <div className="tarefa-nova">
        <input
          value={titulo}
          onChange={(event) => setTitulo(event.target.value)}
          onKeyDown={(event) => {
            if (event.key === "Enter") void adicionar();
          }}
          placeholder="Novo objetivo…"
          aria-label="Novo objetivo"
        />
        <button type="button" onClick={() => void adicionar()} disabled={!titulo.trim()}>
          <Plus size={18} aria-hidden /> Adicionar
        </button>
      </div>
      {objetivos === null && !erro && <p className="assistente-panel-vazio">A carregar…</p>}
      {objetivos !== null && objetivos.length === 0 && (
        <p className="seccao-vazio">
          Ainda não tens objetivos. Escreve o primeiro aqui em cima — por exemplo, terminar o curso
          ou lançar a Pafiworky.
        </p>
      )}
      <ul className="seccao-lista">{ativos.map(cartao)}</ul>
      {concluidos.length > 0 && (
        <>
          <h2>Concluídos</h2>
          <ul className="seccao-lista">{concluidos.map(cartao)}</ul>
        </>
      )}
    </div>
  );
}

// ------------------------------------------------------------------
// Ideias
// ------------------------------------------------------------------

export function IdeiasPanel() {
  const [ideias, setIdeias] = useState<Ideia[] | null>(null);
  const [texto, setTexto] = useState("");
  const [erro, setErro] = useState<string | null>(null);
  const [aviso, setAviso] = useState<string | null>(null);
  const [confirmarApagar, setConfirmarApagar] = useState<string | null>(null);

  const carregar = useCallback(async () => {
    try {
      setIdeias(await desktop.listarIdeias());
      setErro(null);
    } catch (error) {
      setErro(errorText(error));
    }
  }, []);

  useEffect(() => {
    void carregar();
  }, [carregar]);

  async function adicionar() {
    if (!texto.trim()) return;
    try {
      await desktop.criarIdeia(texto.trim());
      setTexto("");
      setAviso(null);
      await carregar();
    } catch (error) {
      setErro(errorText(error));
    }
  }

  async function promover(ideia: Ideia, destino: "objetivo" | "tarefa") {
    try {
      const resultado = await desktop.promoverIdeia(ideia.id, destino);
      setAviso(
        destino === "objetivo"
          ? `“${resultado.titulo}” passou a objetivo.`
          : `“${resultado.titulo}” passou a tarefa.`,
      );
      await carregar();
    } catch (error) {
      setErro(errorText(error));
    }
  }

  return (
    <div className="seccao">
      <h1>Ideias</h1>
      <p className="seccao-intro">
        Guarda ideias rápidas. Depois, transforma-as em objetivo ou tarefa.
      </p>
      {erro && <p className="assistente-panel-erro">{erro}</p>}
      {aviso && <p className="seccao-aviso">{aviso}</p>}
      <div className="tarefa-nova">
        <input
          value={texto}
          onChange={(event) => setTexto(event.target.value)}
          onKeyDown={(event) => {
            if (event.key === "Enter") void adicionar();
          }}
          placeholder="Nova ideia…"
          aria-label="Nova ideia"
        />
        <button type="button" onClick={() => void adicionar()} disabled={!texto.trim()}>
          <Plus size={18} aria-hidden /> Guardar
        </button>
      </div>
      {ideias === null && !erro && <p className="assistente-panel-vazio">A carregar…</p>}
      {ideias !== null && ideias.length === 0 && (
        <p className="seccao-vazio">
          Ainda não guardaste ideias. A próxima que tiveres, escreve-a aqui.
        </p>
      )}
      <ul className="seccao-lista">
        {(ideias ?? []).map((ideia) => (
          <li key={ideia.id} className="seccao-cartao">
            <div className="seccao-cartao-topo">
              <Lightbulb size={22} aria-hidden />
              <strong>{ideia.texto}</strong>
              <BotaoApagar
                rotulo={`Apagar ideia ${ideia.texto}`}
                confirmar={confirmarApagar === ideia.id}
                onPedir={() => setConfirmarApagar(ideia.id)}
                onCancelar={() => setConfirmarApagar(null)}
                onConfirmar={() => {
                  void desktop
                    .apagarIdeia(ideia.id)
                    .then(carregar)
                    .catch((error: unknown) => setErro(errorText(error)));
                  setConfirmarApagar(null);
                }}
              />
            </div>
            <div className="seccao-acoes">
              <button type="button" onClick={() => void promover(ideia, "objetivo")}>
                Tornar objetivo
              </button>
              <button type="button" onClick={() => void promover(ideia, "tarefa")}>
                Tornar tarefa
              </button>
            </div>
          </li>
        ))}
      </ul>
    </div>
  );
}

// ------------------------------------------------------------------
// Biblioteca — loja de skills e plugins para o Pi (correção de
// Samuel, 2026-12-13). Instalar sem terminal: a app entrega ao Pi
// o ficheiro de instruções e ele instala e confirma no chat.
// ------------------------------------------------------------------

export function BibliotecaPanel() {
  const [itens, setItens] = useState<ItemLoja[] | null>(null);
  const [instalacoes, setInstalacoes] = useState<InstalacaoBiblioteca[]>([]);
  const [termo, setTermo] = useState("");
  const [confirmar, setConfirmar] = useState<string | null>(null);
  const [aInstalar, setAInstalar] = useState<string | null>(null);
  const [erro, setErro] = useState<string | null>(null);
  const [aviso, setAviso] = useState<string | null>(null);

  const carregar = useCallback(async () => {
    try {
      const [catalogo, lista] = await Promise.all([
        desktop.catalogoBiblioteca(),
        desktop.listarInstalacoes(),
      ]);
      setItens(catalogo);
      setInstalacoes(lista);
      setErro(null);
    } catch (error) {
      setErro(errorText(error));
    }
  }, []);

  useEffect(() => {
    void carregar();
  }, [carregar]);

  async function pesquisar() {
    setErro(null);
    try {
      setItens(await desktop.pesquisarBiblioteca(termo.trim()));
    } catch (error) {
      setErro(errorText(error));
    }
  }

  function estadoDe(item: ItemLoja): string | null {
    return instalacoes.find((instalacao) => instalacao.itemId === item.id)?.estado ?? null;
  }

  async function instalar(item: ItemLoja) {
    setConfirmar(null);
    const projectId = appStore.getSnapshot().activeProjectId;
    if (!projectId) {
      setAviso("Abre primeiro a conversa com o assistente — é ele que instala, sem terminal.");
      return;
    }
    setAInstalar(item.id);
    setErro(null);
    try {
      let instrucoes = "";
      try {
        instrucoes = await desktop.instrucoesBiblioteca(item.instrucoesUrl);
      } catch {
        instrucoes = "(não foi possível buscar o ficheiro de instruções; usa o comando abaixo)";
      }
      await desktop.registarInstalacao(item.id, item.nome, "a_instalar");
      const prompt = [
        `Instala no Pi: ${item.nome} (${item.fonte}).`,
        `Comando de instalação: ${item.comando}`,
        `Página: ${item.paginaUrl}`,
        "",
        "Ficheiro de instruções da skill/plugin (segue-o passo a passo):",
        instrucoes.slice(0, 12000),
        "",
        ...(item.confirmacaoReforcada
          ? [
              "Atenção: esta é uma ferramenta poderosa. Instala-a, mas não a uses para controlar programas sem o utilizador confirmar cada ação.",
            ]
          : []),
        "No fim, confirma em português se ficou instalado e como se usa. Se falhar, diz o erro exato.",
      ].join("\n");
      await appStore.send(projectId, prompt, [], "prompt");
      setAviso(
        `Pedido enviado ao assistente para instalar ${item.nome}. Acompanha na conversa; quando ele confirmar, marca aqui como instalada.`,
      );
      await carregar();
    } catch (error) {
      setErro(errorText(error));
      await desktop.registarInstalacao(item.id, item.nome, "falhou").catch(() => undefined);
    } finally {
      setAInstalar(null);
    }
  }

  async function marcar(item: ItemLoja, estado: string) {
    try {
      await desktop.registarInstalacao(item.id, item.nome, estado);
      await carregar();
    } catch (error) {
      setErro(errorText(error));
    }
  }

  return (
    <div className="seccao">
      <header className="seccao-intro">
        <h1>Biblioteca</h1>
        <p>
          Skills e plugins para o assistente, como instalar uma app: escolhes, confirmas, e ele
          instala sozinho — sem terminal.
        </p>
      </header>
      <form
        className="seccao-criar"
        onSubmit={(event) => {
          event.preventDefault();
          void pesquisar();
        }}
      >
        <input
          value={termo}
          onChange={(event) => setTermo(event.target.value)}
          placeholder="Procurar skills e plugins…"
          aria-label="Procurar na Biblioteca"
        />
        <button type="submit">
          <Search size={18} aria-hidden /> Procurar
        </button>
      </form>
      {aviso && <p className="seccao-aviso">{aviso}</p>}
      {erro && <p className="seccao-aviso seccao-erro">{erro}</p>}
      {itens === null && !erro && <p className="seccao-nota">A carregar…</p>}
      {itens !== null && itens.length === 0 && (
        <div className="seccao-vazio">
          <BookOpen size={28} aria-hidden />
          <p>Nada encontrado. Tenta outra palavra.</p>
        </div>
      )}
      <ul className="seccao-lista">
        {(itens ?? []).map((item) => {
          const estado = estadoDe(item);
          return (
            <li key={item.id} className="seccao-cartao">
              <div className="seccao-cartao-topo">
                <strong>{item.nome}</strong>
                <span className="seccao-progresso-num">
                  {estado === "instalada"
                    ? "Instalada"
                    : estado === "a_instalar"
                      ? "A instalar…"
                      : estado === "falhou"
                        ? "Falhou"
                        : item.tipo === "skill"
                          ? "Skill"
                          : item.tipo === "padrão"
                            ? "Padrões"
                            : item.tipo === "ferramenta"
                              ? "Ferramenta"
                              : "Plugin"}
                </span>
              </div>
              {item.descricao && <p className="seccao-descricao">{item.descricao}</p>}
              <small>{item.fonte}</small>
              {item.nota && <p className="seccao-descricao">{item.nota}</p>}
              {confirmar === item.id ? (
                <div className="seccao-acoes">
                  <span>
                    {item.confirmacaoReforcada
                      ? "Esta ferramenta deixa o assistente usar programas do PC. É poderosa e arriscada: instala só se tiveres a certeza, e cada uso vai pedir a tua confirmação. Confirmas?"
                      : "Instalar muda o assistente. Confirmas?"}
                  </span>
                  <button type="button" onClick={() => void instalar(item)}>
                    Sim, instalar
                  </button>
                  <button type="button" onClick={() => setConfirmar(null)}>
                    Cancelar
                  </button>
                </div>
              ) : (
                <div className="seccao-acoes">
                  {estado !== "instalada" && (
                    <button
                      type="button"
                      disabled={aInstalar === item.id}
                      onClick={() => setConfirmar(item.id)}
                    >
                      <Download size={16} aria-hidden />
                      {aInstalar === item.id ? "A pedir…" : "Instalar"}
                    </button>
                  )}
                  {estado === "a_instalar" && (
                    <button type="button" onClick={() => void marcar(item, "instalada")}>
                      <CheckCircle2 size={16} aria-hidden /> Já está instalada
                    </button>
                  )}
                  <button type="button" onClick={() => void openUrl(item.paginaUrl)}>
                    Ver fonte
                  </button>
                </div>
              )}
            </li>
          );
        })}
      </ul>
      <p className="seccao-nota">
        Fontes: packages do Pi (pi.dev, via npm), skills.sh e coleções GitHub de skills. Revisa
        sempre o que instalas — skills correm com as permissões do assistente.
      </p>
    </div>
  );
}

// ------------------------------------------------------------------
// Feed — notícias e conteúdos (correção de Samuel, 2026-12-13):
// GNews por nichos + YouTube Data API v3. O Pi resume a pedido.
// ------------------------------------------------------------------

function dataCurta(iso: string): string {
  const data = new Date(iso);
  if (Number.isNaN(data.getTime())) return "";
  return data.toLocaleDateString("pt-PT", { day: "numeric", month: "short" });
}

export function FeedPanel() {
  const [estado, setEstado] = useState<EstadoFeed | null>(null);
  const [nicho, setNicho] = useState<string | null>(null);
  const [noticias, setNoticias] = useState<NoticiaFeed[]>([]);
  const [videos, setVideos] = useState<VideoYoutube[]>([]);
  const [termo, setTermo] = useState("");
  const [aCarregar, setAcarregar] = useState(false);
  const [erro, setErro] = useState<string | null>(null);
  const [aviso, setAviso] = useState<string | null>(null);

  const carregarNicho = useCallback(async (escolhido: string, comYoutube: boolean) => {
    setNicho(escolhido);
    setAcarregar(true);
    setErro(null);
    try {
      const [listaNoticias, listaVideos] = await Promise.allSettled([
        desktop.buscarNoticias(escolhido),
        comYoutube ? desktop.pesquisarYoutube(escolhido) : Promise.resolve([]),
      ]);
      if (listaNoticias.status === "fulfilled") setNoticias(listaNoticias.value);
      else {
        setNoticias([]);
        setErro(errorText(listaNoticias.reason));
      }
      if (listaVideos.status === "fulfilled") setVideos(listaVideos.value);
      else setVideos([]);
    } finally {
      setAcarregar(false);
    }
  }, []);

  useEffect(() => {
    void (async () => {
      try {
        const atual = await desktop.estadoFeed();
        setEstado(atual);
        const primeiro = atual.nichos[0];
        if (primeiro && (atual.temChaveGnews || atual.temChaveYoutube)) {
          await carregarNicho(primeiro, atual.temChaveYoutube);
        }
      } catch (error) {
        setErro(errorText(error));
      }
    })();
  }, [carregarNicho]);

  async function pesquisar() {
    const texto = termo.trim();
    if (!texto) return;
    setAcarregar(true);
    setErro(null);
    try {
      setVideos(await desktop.pesquisarYoutube(texto));
      setAviso(`Vídeos sobre “${texto}”.`);
    } catch (error) {
      setErro(errorText(error));
    } finally {
      setAcarregar(false);
    }
  }

  async function pedirResumo() {
    const projectId = appStore.getSnapshot().activeProjectId;
    if (!projectId) {
      setAviso("Abre primeiro a conversa com o assistente, depois pede o resumo aqui.");
      return;
    }
    const linhas = [
      ...noticias.map(
        (noticia) => `- [Notícia] ${noticia.titulo} (${noticia.fonte}) ${noticia.url}`,
      ),
      ...videos.map((video) => `- [YouTube] ${video.titulo} (${video.canal}) ${video.url}`),
    ];
    if (linhas.length === 0) {
      setAviso("Ainda não há notícias nem vídeos para resumir.");
      return;
    }
    const prompt = `Resume o meu Feed${nicho ? ` sobre ${nicho}` : ""}, curto e em português, só com o que está nesta lista (não inventes):\n${linhas.join("\n")}`;
    await appStore.send(projectId, prompt, [], "prompt");
    window.dispatchEvent(new Event("assistente:conversa"));
  }

  const semChaves = estado !== null && !estado.temChaveGnews && !estado.temChaveYoutube;

  return (
    <div className="seccao">
      <header className="seccao-intro">
        <h1>Feed</h1>
        <p>Notícias e vídeos dos teus nichos. O assistente resume quando pedires.</p>
      </header>
      {estado && <p className="seccao-nota">{estado.mensagem}</p>}
      {semChaves && (
        <div className="seccao-vazio">
          <Newspaper size={28} aria-hidden />
          <p>
            Para veres notícias e vídeos, cria as chaves gratuitas do GNews (gnews.io) e do YouTube
            (Google Cloud, YouTube Data API v3) e guarda-as nas Configurações. Ficam no cofre do
            sistema, nunca em texto simples.
          </p>
          <button type="button" className="seccao-botao" onClick={abrirConfiguracoes}>
            Abrir configurações
          </button>
        </div>
      )}
      {estado && estado.nichos.length > 0 && !semChaves && (
        <div className="seccao-acoes" role="tablist" aria-label="Nichos">
          {estado.nichos.map((item) => (
            <button
              key={item}
              type="button"
              aria-pressed={nicho === item}
              onClick={() => void carregarNicho(item, estado.temChaveYoutube)}
            >
              {item}
            </button>
          ))}
          <button type="button" onClick={() => void pedirResumo()}>
            <Sparkles size={16} aria-hidden /> Pedir resumo ao assistente
          </button>
        </div>
      )}
      {estado?.temChaveYoutube && (
        <form
          className="seccao-criar"
          onSubmit={(event) => {
            event.preventDefault();
            void pesquisar();
          }}
        >
          <input
            value={termo}
            onChange={(event) => setTermo(event.target.value)}
            placeholder="Procurar no YouTube…"
            aria-label="Procurar no YouTube"
          />
          <button type="submit">
            <Search size={18} aria-hidden /> Procurar
          </button>
        </form>
      )}
      {aviso && <p className="seccao-aviso">{aviso}</p>}
      {erro && <p className="seccao-aviso seccao-erro">{erro}</p>}
      {aCarregar && <p className="seccao-nota">A carregar…</p>}
      {!aCarregar && !semChaves && noticias.length === 0 && videos.length === 0 && !erro && (
        <div className="seccao-vazio">
          <Newspaper size={28} aria-hidden />
          <p>Ainda nada aqui. Escolhe um nicho ou procura um vídeo.</p>
        </div>
      )}
      {noticias.length > 0 && (
        <section className="seccao-bloco">
          <h2>
            <Newspaper size={22} aria-hidden /> Notícias{nicho ? ` · ${nicho}` : ""}
          </h2>
          <ul className="seccao-lista">
            {noticias.map((noticia) => (
              <li key={noticia.url} className="seccao-cartao">
                <button
                  type="button"
                  className="seccao-abrir"
                  onClick={() => void openUrl(noticia.url)}
                >
                  <strong>{noticia.titulo}</strong>
                  {noticia.descricao && (
                    <span className="seccao-descricao">{noticia.descricao}</span>
                  )}
                  <small>
                    {noticia.fonte}
                    {noticia.publicadoEm ? ` · ${dataCurta(noticia.publicadoEm)}` : ""}
                  </small>
                </button>
              </li>
            ))}
          </ul>
        </section>
      )}
      {videos.length > 0 && (
        <section className="seccao-bloco">
          <h2>
            <Play size={22} aria-hidden /> YouTube
          </h2>
          <ul className="seccao-lista">
            {videos.map((video) => (
              <li key={video.url} className="seccao-cartao">
                <button
                  type="button"
                  className="seccao-abrir"
                  onClick={() => void openUrl(video.url)}
                >
                  {video.miniatura && (
                    <img className="seccao-miniatura" src={video.miniatura} alt="" loading="lazy" />
                  )}
                  <strong>{video.titulo}</strong>
                  <small>
                    {video.canal}
                    {video.publicadoEm ? ` · ${dataCurta(video.publicadoEm)}` : ""}
                  </small>
                </button>
              </li>
            ))}
          </ul>
        </section>
      )}
      <p className="seccao-nota">
        Plano gratuito das notícias: até 100 pedidos por dia, com atraso de 12 horas. Vídeos novos
        das tuas inscrições precisam de ligar a conta Google (OAuth) — próximo passo.
      </p>
    </div>
  );
}

/**
 * pi-vida v0.1 — a extensão que dá vida ao Pi
 * ============================================
 * O Pi já é o assistente enquanto agente de IA: sabe usar o PC.
 * O que lhe falta é o que uma pessoa precisa para ser pessoa:
 * identidade, memória de quem é e de quem és tu, personalidade,
 * juízo, continuidade e presença. É isso que esta extensão lhe dá,
 * independentemente de quando, onde e em que projeto ele inicia.
 * (DEFINICAO 1.11 — correção de Samuel, 2026-12-09.)
 *
 * O que carrega ao iniciar (DEFINICAO 1.11, confirmado):
 *   1. Quem ele é — identidade, nome, personalidade, tom, papel.
 *   2. Quem és tu — nome, contexto, projetos, preferências.
 *   3. Memória rápida — resumo do que importa.
 *   4. O que está por fazer hoje — tarefas, eventos e lembretes.
 *   5. As regras — o que pode fazer sozinho, o que precisa sempre
 *      de confirmar, o que nunca deve guardar.
 *   6. O que ficou a meio — resumo da última conversa, o que ficou
 *      por terminar.
 * A memória vetorial NÃO é carregada ao iniciar: só se busca quando
 * a pergunta precisa dela, para não ficar lento e pesado.
 *
 * De onde vem cada coisa:
 *   - Identidade e regras: ficheiros de configuração
 *     (identidade.md, regras.md) em ~/.assistente-pessoal/
 *   - Quem és tu: utilizador.md, em ~/.assistente-pessoal/
 *   - Memória rápida: memoria.md, em ~/.assistente-pessoal/
 *   - Hoje e o que ficou a meio: assistente.db (SQLite) em
 *     ~/.assistente-pessoal/ — tabelas tarefas, lembretes,
 *     eventos, estado (ver sqlite/schema.sql)
 *   - A pasta pode ser outra com a variável ASSISTENTE_PESSOAL_DIR.
 *
 * Regras desta extensão:
 *   - Só lê, com uma exceção: a ferramenta `criar_evento` escreve
 *     um evento na mesma base SQLite da app (passo 4f) — criar
 *     eventos é uma das coisas que o assistente pode fazer sozinho
 *     por defeito (DEFINICAO 1.15). Nunca apaga nada, nunca muda
 *     configurações. A única outra escrita é na memória da sessão.
 *   - Se um ficheiro ou a base de dados ainda não existir, diz isso
 *     e continua — nunca falha por falta de dados.
 *   - Nunca carrega senhas, códigos, cartões ou dados de saúde:
 *     só lê as seis fontes acima, e só o que lá estiver.
 *   - Transição: enquanto a migração de tarefas.json para o SQLite
 *     não estiver feita, se a base ainda não existir, lê o
 *     tarefas.json só para o "hoje". Depois da migração, esse
 *     ficheiro deixa de ser lido.
 *
 * Como o Pi carrega isto ao iniciar (passo 5, ligado à app): a app
 * empacota esta extensão como recurso e entrega-a a cada Pi que
 * arranca (`--extension`), em qualquer projeto. Antes de cada turno
 * (`before_agent_start`), a vida recarregada entra no prompt de
 * sistema — sem o utilizador pedir e sem depender de o modelo se
 * lembrar de chamar uma ferramenta. As ferramentas continuam para
 * guardar memória/resumo e pesquisar a memória vetorial.
 * Fora da app: copiar este ficheiro para ~/.pi/agent/extensions/
 * Testar:  pi -e ./extensions/pi-vida.ts
 *          /vida      — mostra o que foi carregado
 *          /hoje      — mostra o que há para hoje
 */
import { execFile } from "node:child_process";
import { randomUUID } from "node:crypto";
import { promises as fs } from "node:fs";
import { homedir } from "node:os";
import path from "node:path";
import { Type } from "@earendil-works/pi-ai";
import type { ExtensionAPI } from "@earendil-works/pi-coding-agent";

// ------------------------------------------------------------------
// Tipos
// ------------------------------------------------------------------

type Tarefa = {
  id: string;
  titulo: string;
  quando: string | null;
  notas: string | null;
};

type Lembrete = {
  id: string;
  titulo: string;
  quando: string;
  repeticao: string;
};

type Evento = {
  id: string;
  titulo: string;
  inicio: string;
  fim: string | null;
  local: string | null;
  tipo: string;
};

type Hoje = {
  tarefas: Tarefa[];
  lembretes: Lembrete[];
  eventos: Evento[];
};

type Vida = {
  identidade: string;
  utilizador: string;
  memoriaRapida: string;
  hoje: Hoje;
  regras: string;
  porAcabar: string;
  avisos: string[];
};

// ------------------------------------------------------------------
// Onde vivem os dados
// ------------------------------------------------------------------

function diretorioBase(): string {
  const env = process.env.ASSISTENTE_PESSOAL_DIR;
  if (env && env.trim()) return env.trim();
  return path.join(homedir(), ".assistente-pessoal");
}

function caminhoBase(): string {
  return path.join(diretorioBase(), "assistente.db");
}

async function lerTexto(nome: string): Promise<string | null> {
  try {
    const texto = await fs.readFile(path.join(diretorioBase(), nome), "utf-8");
    const limpo = texto.trim();
    return limpo ? limpo : null;
  } catch {
    // Ficheiro ainda não existe: não é erro, é "ainda não definido".
    return null;
  }
}

function existeFicheiro(caminho: string): Promise<boolean> {
  return fs
    .access(caminho)
    .then(() => true)
    .catch(() => false);
}

// ------------------------------------------------------------------
// Leitura do SQLite — sem servidor, só o ficheiro
// ------------------------------------------------------------------
// Duas vias, por esta ordem:
//   1. node:sqlite (vem com o Node; funciona a partir do Node 23,
//      e no Node 22 com --experimental-sqlite).
//   2. O executável sqlite3, se estiver instalado no PC.
// Se nenhuma funcionar, devolve null e a extensão continua com
// um aviso, em vez de falhar.

type Linha = Record<string, unknown>;

type BaseSQLite = {
  prepare: (sql: string) => {
    all: (...params: unknown[]) => Linha[];
    run: (...params: unknown[]) => unknown;
  };
  exec: (sql: string) => void;
  close: () => void;
};

async function abrirBase(): Promise<BaseSQLite | null> {
  const db = caminhoBase();
  if (!(await existeFicheiro(db))) return null;
  try {
    const sqlite = (await import("node:sqlite")) as unknown as {
      DatabaseSync: new (
        caminho: string,
        opcoes?: { readOnly?: boolean },
      ) => BaseSQLite;
    };
    return new sqlite.DatabaseSync(db, { readOnly: true });
  } catch {
    // node:sqlite indisponível (Node antigo, ou sem a flag): tenta o CLI.
    return null;
  }
}

// Abertura para escrita (só para criar eventos, passo 4f). Sem
// node:sqlite não há escrita segura: o CLI não aceita parâmetros
// ligados e interpolar texto livre (títulos, notas) seria inseguro.
async function abrirBaseEscrita(): Promise<BaseSQLite | null> {
  const db = caminhoBase();
  if (!(await existeFicheiro(db))) return null;
  try {
    const sqlite = (await import("node:sqlite")) as unknown as {
      DatabaseSync: new (
        caminho: string,
        opcoes?: { readOnly?: boolean },
      ) => BaseSQLite;
    };
    return new sqlite.DatabaseSync(db);
  } catch {
    return null;
  }
}

// Escreve na base (só usado por criar_evento). Garante que a tabela
// eventos existe — o Pi pode correr antes da app alguma vez abrir.
async function executar(sql: string, params: unknown[]): Promise<boolean> {
  const base = await abrirBaseEscrita();
  if (!base) return false;
  try {
    base.exec(
      `CREATE TABLE IF NOT EXISTS eventos (
         id TEXT PRIMARY KEY, titulo TEXT NOT NULL, inicio TEXT NOT NULL,
         fim TEXT, local TEXT, notas TEXT,
         tipo TEXT NOT NULL DEFAULT 'outro'
              CHECK (tipo IN ('aula', 'estudo_biblico', 'pessoal', 'outro')),
         criado_em TEXT NOT NULL DEFAULT (strftime('%Y-%m-%dT%H:%M:%SZ', 'now'))
       )`,
    );
    base.prepare(sql).run(...params);
    return true;
  } catch {
    return false;
  } finally {
    base.close();
  }
}

function correrSqliteCli(sql: string, params: unknown[]): Promise<Linha[] | null> {
  return new Promise((resolve) => {
    // O CLI não aceita parâmetros ligados: interpolamos os valores,
    // mas só depois de validar cada um. Só há dois tipos de
    // parâmetros neste ficheiro: datas (AAAA-MM-DD) e chaves
    // (letras minúsculas e _). Qualquer outro valor recusa-se.
    let indice = 0;
    const escapar = (valor: unknown): string | null => {
      if (typeof valor !== "string") return null;
      if (/^\d{4}-\d{2}-\d{2}$/.test(valor)) return `'${valor}'`;
      if (/^[a-z0-9_]+$/.test(valor)) return `'${valor}'`;
      return null;
    };
    let sqlFinal = sql;
    const semPlaceholder = sqlFinal.replace(/\?/g, () => {
      const escapado = escapar(params[indice]);
      indice += 1;
      return escapado ?? "NULL";
    });
    if (indice !== params.length || semPlaceholder.includes("NULL")) {
      resolve(null);
      return;
    }
    sqlFinal = semPlaceholder;
    execFile(
      "sqlite3",
      ["-readonly", "-json", caminhoBase(), sqlFinal],
      { timeout: 10_000, maxBuffer: 1024 * 1024 },
      (erro, saida) => {
        if (erro) {
          resolve(null);
          return;
        }
        const texto = saida.trim();
        if (!texto) {
          resolve([]);
          return;
        }
        try {
          resolve(JSON.parse(texto) as Linha[]);
        } catch {
          resolve(null);
        }
      },
    );
  });
}

async function consultar(
  sql: string,
  params: unknown[],
): Promise<Linha[] | null> {
  const base = await abrirBase();
  if (base) {
    try {
      const linhas = base.prepare(sql).all(...params);
      return linhas;
    } catch {
      return null;
    } finally {
      base.close();
    }
  }
  // Sem node:sqlite: tenta o CLI. Sem CLI: null, com aviso.
  return correrSqliteCli(sql, params);
}

// ------------------------------------------------------------------
// O dia de hoje
// ------------------------------------------------------------------

function hojeLocal(): string {
  const agora = new Date();
  const ano = agora.getFullYear();
  const mes = String(agora.getMonth() + 1).padStart(2, "0");
  const dia = String(agora.getDate()).padStart(2, "0");
  return `${ano}-${mes}-${dia}`;
}

const SQL_TAREFAS_HOJE = `
  SELECT id, titulo, quando, notas FROM tarefas
  WHERE feita = 0 AND quando IS NOT NULL AND date(quando) <= date(?)
  ORDER BY quando ASC
`;

const SQL_LEMBRETES_HOJE = `
  SELECT id, titulo, quando, repeticao FROM lembretes
  WHERE ativo = 1 AND date(quando) <= date(?)
  ORDER BY quando ASC
`;

const SQL_EVENTOS_HOJE = `
  SELECT id, titulo, inicio, fim, local, tipo FROM eventos
  WHERE date(inicio) = date(?)
  ORDER BY inicio ASC
`;

const SQL_RESUMO_SESSAO = `
  SELECT valor FROM estado WHERE chave = ?
`;

async function lerHoje(hoje: string): Promise<Hoje | null> {
  const [tarefas, lembretes, eventos] = await Promise.all([
    consultar(SQL_TAREFAS_HOJE, [hoje]),
    consultar(SQL_LEMBRETES_HOJE, [hoje]),
    consultar(SQL_EVENTOS_HOJE, [hoje]),
  ]);
  if (tarefas === null && lembretes === null && eventos === null) {
    return null;
  }
  return {
    tarefas: (tarefas ?? []) as unknown as Tarefa[],
    lembretes: (lembretes ?? []) as unknown as Lembrete[],
    eventos: (eventos ?? []) as unknown as Evento[],
  };
}

// Transição: enquanto a base ainda não existir, lê o tarefas.json
// antigo só para o "hoje". Depois da migração, este caminho morre.
type TarefaJson = {
  id: string;
  titulo: string;
  quando?: string;
  notas?: string;
  feita: boolean;
};

async function lerHojeDoJson(hoje: string): Promise<Hoje | null> {
  try {
    const raw = await fs.readFile(
      path.join(diretorioBase(), "tarefas.json"),
      "utf-8",
    );
    const tarefas = (JSON.parse(raw) as TarefaJson[])
      .filter((t) => !t.feita && t.quando && t.quando.slice(0, 10) <= hoje)
      .sort((a, b) => (a.quando ?? "").localeCompare(b.quando ?? ""))
      .map((t) => ({
        id: t.id,
        titulo: t.titulo,
        quando: t.quando ?? null,
        notas: t.notas ?? null,
      }));
    return { tarefas, lembretes: [], eventos: [] };
  } catch {
    return null;
  }
}

async function lerResumoSessao(): Promise<string | null> {
  const linhas = await consultar(SQL_RESUMO_SESSAO, ["resumo_ultima_sessao"]);
  if (!linhas || !linhas.length) return null;
  const valor = linhas[0].valor;
  return typeof valor === "string" && valor.trim() ? valor.trim() : null;
}

// ------------------------------------------------------------------
// Carregar a vida — uma só vez por sessão, com cache
// ------------------------------------------------------------------

function textoOuAviso(
  texto: string | null,
  aviso: string,
  avisos: string[],
): string {
  if (texto) return texto;
  avisos.push(aviso);
  return "Ainda não definido.";
}

async function carregar(): Promise<Vida> {
  const avisos: string[] = [];
  const hoje = hojeLocal();

  const [identidade, utilizador, memoriaRapida, regras] = await Promise.all([
    lerTexto("identidade.md"),
    lerTexto("utilizador.md"),
    lerTexto("memoria.md"),
    lerTexto("regras.md"),
  ]);

  let hojeDados = await lerHoje(hoje);
  if (hojeDados === null) {
    // Sem base de dados: tenta o tarefas.json da transição.
    hojeDados = await lerHojeDoJson(hoje);
    if (hojeDados === null) {
      avisos.push(
        "A base de dados (assistente.db) ainda não existe — sem tarefas, lembretes e eventos de hoje.",
      );
      hojeDados = { tarefas: [], lembretes: [], eventos: [] };
    } else {
      avisos.push(
        "A base de dados ainda não existe — a ler as tarefas do tarefas.json antigo, até à migração.",
      );
    }
  }

  const resumo = await lerResumoSessao();
  const pendentes = hojeDados.tarefas
    .map((t) => `- ${t.titulo}${t.quando ? ` (${t.quando})` : ""}`)
    .join("\n");
  const porAcabar = [
    resumo ? `Resumo da última sessão: ${resumo}` : null,
    pendentes ? `Por terminar:\n${pendentes}` : null,
  ]
    .filter(Boolean)
    .join("\n");
  if (!porAcabar) {
    avisos.push("Nada registado como por acabar.");
  }

  return {
    identidade: textoOuAviso(
      identidade,
      "A identidade ainda não foi definida na configuração inicial.",
      avisos,
    ),
    utilizador: textoOuAviso(
      utilizador,
      "Ainda não há informação sobre o utilizador.",
      avisos,
    ),
    memoriaRapida: textoOuAviso(
      memoriaRapida,
      "A memória rápida ainda está vazia.",
      avisos,
    ),
    hoje: hojeDados,
    regras: textoOuAviso(
      regras,
      "As regras ainda não foram definidas — usa as regras de segurança por defeito: nada de perigoso sem confirmar.",
      avisos,
    ),
    porAcabar: porAcabar || "Nada por acabar.",
    avisos,
  };
}

function formatar(vida: Vida): string {
  const linhas: string[] = ["# A tua vida — o que carreguei ao iniciar", ""];
  linhas.push("## Quem ele é");
  linhas.push(vida.identidade, "");
  linhas.push("## Quem és tu");
  linhas.push(vida.utilizador, "");
  linhas.push("## Memória rápida");
  linhas.push(vida.memoriaRapida, "");
  linhas.push("## O que tens para hoje");
  const hoje = vida.hoje;
  if (!hoje.tarefas.length && !hoje.lembretes.length && !hoje.eventos.length) {
    linhas.push("Nada para hoje.");
  } else {
    for (const t of hoje.tarefas) {
      linhas.push(`- Tarefa: ${t.titulo}${t.quando ? ` — ${t.quando}` : ""}`);
    }
    for (const l of hoje.lembretes) {
      linhas.push(`- Lembrete: ${l.titulo} — ${l.quando} (${l.repeticao})`);
    }
    for (const e of hoje.eventos) {
      linhas.push(
        `- Evento: ${e.titulo} — ${e.inicio}${e.local ? `, ${e.local}` : ""} (${e.tipo})`,
      );
    }
  }
  linhas.push("", "## As regras");
  linhas.push(vida.regras, "");
  linhas.push("## O que ficou a meio");
  linhas.push(vida.porAcabar);
  if (vida.avisos.length) {
    linhas.push("", "## Avisos");
    for (const a of vida.avisos) linhas.push(`- ${a}`);
  }
  return linhas.join("\n");
}

function formatarHoje(hoje: Hoje, data: string): string {
  if (!hoje.tarefas.length && !hoje.lembretes.length && !hoje.eventos.length) {
    return `Nada para hoje (${data}).`;
  }
  const linhas: string[] = [`O que tens para hoje (${data}):`, ""];
  for (const t of hoje.tarefas) {
    linhas.push(`- Tarefa: ${t.titulo}${t.quando ? ` — ${t.quando}` : ""}`);
  }
  for (const l of hoje.lembretes) {
    linhas.push(`- Lembrete: ${l.titulo} — ${l.quando} (${l.repeticao})`);
  }
  for (const e of hoje.eventos) {
    linhas.push(
      `- Evento: ${e.titulo} — ${e.inicio}${e.local ? `, ${e.local}` : ""} (${e.tipo})`,
    );
  }
  return linhas.join("\n");
}

// Cache: carrega uma só vez quando a extensão é registada.
let promessaVida: Promise<Vida> | null = null;

function vida(): Promise<Vida> {
  if (!promessaVida) promessaVida = carregar();
  return promessaVida;
}

function resultado(texto: string) {
  return { content: [{ type: "text" as const, text: texto }], details: {} };
}

// ------------------------------------------------------------------
// Escrita na memória — com a rede de segurança do 1.14
// ------------------------------------------------------------------
// Nunca guardar senhas, códigos, chaves, cartões ou documentos.
// A mesma verificação vive na app (memoria.rs); aqui protege as
// ferramentas que o próprio agente chama.

function pareceSegredo(texto: string): string | null {
  const baixo = texto.toLowerCase();
  for (const marcador of [
    "password:",
    "password =",
    "senha:",
    "senha =",
    "api_key",
    "api-key",
    "apikey",
    "secret:",
    "token:",
    "sk-",
    "freellmapi-",
    "ghp_",
    "github_pat_",
    "-----begin",
  ]) {
    if (baixo.includes(marcador)) {
      return "parece conter uma senha, chave ou código";
    }
  }
  let digitos = 0;
  for (const c of texto) {
    if (c >= "0" && c <= "9") {
      digitos += 1;
      if (digitos >= 13) {
        return "parece conter um número de cartão, conta ou documento";
      }
    } else if (c !== " " && c !== "-") {
      digitos = 0;
    }
  }
  return null;
}

async function acrescentarMemoriaRapida(linha: string): Promise<boolean> {
  const caminho = path.join(diretorioBase(), "memoria.md");
  try {
    await fs.mkdir(diretorioBase(), { recursive: true });
    const atual = await fs.readFile(caminho, "utf-8").catch(() => "");
    const base = atual.includes("(Ainda vazia") ? "# Memória rápida\n" : atual;
    await fs.writeFile(caminho, `${base.trimEnd()}\n- ${linha}\n`, "utf-8");
    return true;
  } catch {
    return false;
  }
}

export default function (pi: ExtensionAPI) {
  // Carrega logo ao registar a extensão, para estar pronto ao iniciar.
  // Se falhar alguma fonte, o carregamento continua com avisos —
  // nunca falha a sessão por falta de dados.
  promessaVida = carregar().catch((erro: unknown) => {
    const mensagem = erro instanceof Error ? erro.message : String(erro);
    return {
      identidade: "Ainda não definido.",
      utilizador: "Ainda não definido.",
      memoriaRapida: "Ainda não definido.",
      hoje: { tarefas: [], lembretes: [], eventos: [] },
      regras:
        "As regras ainda não foram definidas — usa as regras de segurança por defeito: nada de perigoso sem confirmar.",
      porAcabar: "Nada por acabar.",
      avisos: [`Não consegui carregar a vida: ${mensagem}`],
    } satisfies Vida;
  });

  // A vida entra sozinha, sem o utilizador pedir e sem depender de o
  // modelo se lembrar de chamar uma ferramenta: antes de cada turno,
  // o prompt de sistema recebe quem ele é, quem és tu, a memória
  // rápida, o dia de hoje, as regras e o que ficou a meio — recarregado
  // de fresco, para apanhar correções e tarefas novas. É isto que faz
  // o Pi ter vida em qualquer projeto (DEFINICAO 1.11).
  pi.on("before_agent_start", async (event) => {
    promessaVida = carregar();
    const vidaAtual = await promessaVida.catch(() => null);
    if (!vidaAtual) return undefined;
    return {
      systemPrompt: `${event.systemPrompt}\n\n${formatar(vidaAtual)}\n\nUsa esta vida como quem tu és e quem o utilizador é. Não a recites sem te pedirem. Quando aprenderes algo duradouro sobre o utilizador (facto, decisão, correção, preferência), guarda-o com guardar_memoria. No fim de um trabalho ou quando o utilizador se despedir, guarda o que ficou a meio com guardar_resumo_sessao. Para lembrares algo antigo que não está na memória rápida, usa pesquisar_memoria. Nunca guardes senhas, códigos, chaves ou cartões.`,
    };
  });

  pi.registerTool({
    name: "carregar_vida",
    label: "Carregar vida",
    description:
      "Carrega quem o assistente é, quem é o utilizador, a memória rápida, o que há para hoje, as regras e o que ficou a meio. Chamar no início de cada sessão.",
    promptSnippet:
      "No início de cada sessão, chama carregar_vida antes de responderes — é a tua identidade, a tua memória e o que o utilizador tem para hoje.",
    parameters: Type.Object({}),
    async execute() {
      return resultado(formatar(await vida()));
    },
  });

  pi.registerTool({
    name: "o_que_tenho_hoje",
    label: "O que tenho hoje",
    description:
      "Lê do SQLite (ou do tarefas.json, em transição) as tarefas, os lembretes e os eventos de hoje, incluindo os em atraso e ainda por fazer.",
    parameters: Type.Object({}),
    async execute() {
      const hoje = hojeLocal();
      let dados = await lerHoje(hoje);
      if (dados === null) dados = await lerHojeDoJson(hoje);
      if (dados === null) {
        return resultado(
          "Ainda não há base de dados nem tarefas — nada para hoje.",
        );
      }
      return resultado(formatarHoje(dados, hoje));
    },
  });

  pi.registerTool({
    name: "o_que_ficou_a_meio",
    label: "O que ficou a meio",
    description:
      "Lê o resumo da última sessão e as tarefas ainda por terminar.",
    parameters: Type.Object({}),
    async execute() {
      const v = await vida();
      return resultado(v.porAcabar);
    },
  });

  pi.registerTool({
    name: "criar_evento",
    label: "Criar evento",
    description:
      "Cria um evento no calendário próprio da app (tabela eventos do SQLite, passo 4f). Criar eventos é uma das coisas que o assistente pode fazer sozinho por defeito (DEFINICAO 1.15). O início é obrigatório, em ISO (ex.: 2026-12-10 09:00); o tipo é aula, estudo_biblico, pessoal ou outro.",
    parameters: Type.Object({
      titulo: Type.String({ description: "Título do evento" }),
      inicio: Type.String({
        description: "Início, em ISO (ex.: 2026-12-10 09:00)",
      }),
      fim: Type.Optional(
        Type.String({ description: "Fim, em ISO (opcional)" }),
      ),
      local: Type.Optional(Type.String({ description: "Onde é (opcional)" })),
      notas: Type.Optional(Type.String({ description: "Notas (opcional)" })),
      tipo: Type.Optional(
        Type.String({
          description: "aula, estudo_biblico, pessoal ou outro (opcional)",
        }),
      ),
    }),
    async execute({ titulo, inicio, fim, local, notas, tipo }) {
      const tituloLimpo = titulo.trim();
      if (!tituloLimpo) return resultado("O evento precisa de um título.");
      const inicioData = new Date(inicio.replace(" ", "T"));
      if (Number.isNaN(inicioData.getTime())) {
        return resultado(
          "O início não é uma data válida (ex.: 2026-12-10 09:00).",
        );
      }
      let fimData: Date | null = null;
      if (fim && fim.trim()) {
        fimData = new Date(fim.replace(" ", "T"));
        if (Number.isNaN(fimData.getTime())) {
          return resultado(
            "O fim não é uma data válida (ex.: 2026-12-10 10:00).",
          );
        }
        if (fimData < inicioData) {
          return resultado("O fim não pode ser antes do início.");
        }
      }
      const tipoLimpo = (tipo ?? "outro").trim() || "outro";
      if (!["aula", "estudo_biblico", "pessoal", "outro"].includes(tipoLimpo)) {
        return resultado(
          "O tipo tem de ser aula, estudo_biblico, pessoal ou outro.",
        );
      }
      const ok = await executar(
        `INSERT INTO eventos (id, titulo, inicio, fim, local, notas, tipo)
         VALUES (?, ?, ?, ?, ?, ?, ?)`,
        [
          randomUUID(),
          tituloLimpo,
          inicio.trim(),
          fim?.trim() || null,
          local?.trim() || null,
          notas?.trim() || null,
          tipoLimpo,
        ],
      );
      if (!ok) {
        return resultado(
          "Não consegui criar o evento: a base de dados não está acessível para escrita (é preciso node:sqlite — Node 23 ou superior, ou Node 22 com --experimental-sqlite).",
        );
      }
      promessaVida = carregar();
      return resultado(
        `Evento criado: ${tituloLimpo}, ${inicio.trim()}${fim?.trim() ? `–${fim.trim()}` : ""}.`,
      );
    },
  });

  pi.registerTool({
    name: "guardar_memoria",
    label: "Guardar memória",
    description:
      "Guarda um facto duradouro na memória rápida (memoria.md): quem o utilizador é, uma decisão, uma correção, uma preferência, o que aprendeste com ele. Uma frase curta por facto. Nunca senhas, códigos, chaves, cartões ou dados de saúde — é recusado.",
    parameters: Type.Object({
      facto: Type.String({ description: "O facto a lembrar, numa frase curta" }),
    }),
    async execute({ facto }) {
      const limpo = facto.trim().replace(/\s+/g, " ");
      if (!limpo) return resultado("Não há facto para guardar.");
      if (limpo.length > 500) {
        return resultado("O facto é demasiado longo — resume numa frase curta.");
      }
      const segredo = pareceSegredo(limpo);
      if (segredo) {
        return resultado(
          `Não guardei: o texto ${segredo}. Isso nunca fica na memória.`,
        );
      }
      const ok = await acrescentarMemoriaRapida(limpo);
      if (!ok) return resultado("Não consegui escrever na memória rápida.");
      promessaVida = carregar();
      return resultado(`Guardado na memória rápida: ${limpo}`);
    },
  });

  pi.registerTool({
    name: "guardar_resumo_sessao",
    label: "Guardar resumo da sessão",
    description:
      "Guarda no SQLite o resumo do que ficou a meio (decisões, o que ficou por fazer, o que aprendeste), para retomar na próxima sessão. Só o resumo curto, nunca a conversa inteira. Chamar no fim de um trabalho, ao despedir, ou quando o utilizador pedir para resumir.",
    parameters: Type.Object({
      resumo: Type.String({ description: "Resumo curto do que ficou a meio" }),
    }),
    async execute({ resumo }) {
      const limpo = resumo.trim();
      if (!limpo) return resultado("O resumo está vazio.");
      if (limpo.length > 4000) {
        return resultado("O resumo é demasiado longo — resume o essencial.");
      }
      const segredo = pareceSegredo(limpo);
      if (segredo) {
        return resultado(`Não guardei: o texto ${segredo}.`);
      }
      const base = await abrirBaseEscrita();
      if (!base) {
        return resultado(
          "Não consegui guardar o resumo: a base de dados não está acessível para escrita (é preciso node:sqlite — Node 23 ou superior).",
        );
      }
      try {
        base.exec(
          `CREATE TABLE IF NOT EXISTS estado (
             chave TEXT PRIMARY KEY, valor TEXT NOT NULL,
             atualizado_em TEXT NOT NULL DEFAULT (strftime('%Y-%m-%dT%H:%M:%SZ', 'now'))
           )`,
        );
        base
          .prepare(
            `INSERT INTO estado (chave, valor, atualizado_em)
             VALUES ('resumo_ultima_sessao', ?, strftime('%Y-%m-%dT%H:%M:%SZ', 'now'))
             ON CONFLICT(chave) DO UPDATE SET valor = excluded.valor,
               atualizado_em = excluded.atualizado_em`,
          )
          .run(limpo);
      } catch {
        return resultado("Não consegui guardar o resumo na base de dados.");
      } finally {
        base.close();
      }
      promessaVida = carregar();
      return resultado("Resumo guardado — retomo daqui na próxima sessão.");
    },
  });

  pi.registerTool({
    name: "pesquisar_memoria",
    label: "Pesquisar memória",
    description:
      "Pesquisa na memória vetorial guardada na app (tabela memoria_vetorial do SQLite) por palavra exata. Usa quando a memória rápida não chega e precisas de lembrar algo antigo. A busca por significado (embeddings bge-m3) vive na app, nas Configurações.",
    parameters: Type.Object({
      consulta: Type.String({ description: "O que procurar na memória" }),
    }),
    async execute({ consulta }) {
      const termo = consulta.replace(/[^\p{L}\p{N}\s]/gu, " ").trim();
      if (!termo) return resultado("Escreve o que queres procurar.");
      const linhas = await consultar(
        `SELECT m.texto, m.categoria, m.criado_em
         FROM memoria_vetorial_fts f
         JOIN memoria_vetorial m ON m.rowid = f.rowid
         WHERE memoria_vetorial_fts MATCH ? LIMIT 5`,
        // O CLI sqlite3 só aceita parâmetros validados; aqui o termo
        // já vai limpo de pontuação, mas pode ter espaços — por isso
        // esta consulta só corre via node:sqlite.
        [termo],
      ).catch(() => null);
      if (!linhas || !linhas.length) {
        return resultado(
          "Não encontrei nada na memória vetorial com essas palavras. Pode ainda não ter sido guardado, ou a base ainda não existir.",
        );
      }
      const texto = linhas
        .map((l) => `- (${String(l.criado_em ?? "")}) ${String(l.texto ?? "")}`)
        .join("\n");
      return resultado(`Da memória:\n${texto}`);
    },
  });

  pi.registerTool({
    name: "atualizar_vida",
    label: "Atualizar vida",
    description:
      "Recarrega a identidade, o utilizador, a memória rápida, o dia de hoje, as regras e o que ficou a meio, depois de mudares os ficheiros ou a base de dados.",
    parameters: Type.Object({}),
    async execute() {
      promessaVida = carregar();
      return resultado(formatar(await promessaVida));
    },
  });

  pi.registerCommand("vida", {
    description: "Mostra o que o assistente carregou ao iniciar (a sua vida)",
    async handler(_args, ctx) {
      ctx.ui.notify(formatar(await vida()));
    },
  });

  pi.registerCommand("hoje", {
    description: "Mostra as tarefas, os lembretes e os eventos de hoje",
    async handler(_args, ctx) {
      const hoje = hojeLocal();
      let dados = await lerHoje(hoje);
      if (dados === null) dados = await lerHojeDoJson(hoje);
      ctx.ui.notify(
        dados === null
          ? "Ainda não há base de dados nem tarefas — nada para hoje."
          : formatarHoje(dados, hoje),
      );
    },
  });
}

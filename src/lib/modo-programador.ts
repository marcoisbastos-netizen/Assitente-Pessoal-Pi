/**
 * Reorganização de 2026-12-13 (pedido de Samuel): a cara da app é
 * para qualquer pessoa. As funcionalidades só para programadores que
 * vieram da base — Changes/diffs, Browser, Artifacts, terminal,
 * pacotes, conectores/MCP, runtime e as definições completas da
 * base — ficam escondidas por enquanto, sem apagar código nenhum.
 *
 * Para voltar a mostrá-las: mudar esta constante para `true` e
 * recompilar. Os componentes, comandos Rust e testes da base ficam
 * todos no sítio; só deixam de ser montados/alcançáveis pela cara.
 *
 * A aba Configurações visual fica sempre — é a forma de configurar
 * provedores, voz e permissões sem mexer em código.
 */
export const MODO_PROGRAMADOR = false;

/** Abre a aba Configurações a partir de qualquer sítio da cara. */
export function abrirConfiguracoes() {
  window.dispatchEvent(new Event("assistente:configuracoes"));
}

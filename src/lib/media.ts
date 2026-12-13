import type { FicheiroMedia } from "@/lib/types";

/** Modos de repetição do leitor de media (passo 4b, DEFINICAO.md 7.7). */
export type ModoRepeticao = "nenhuma" | "toda" | "uma";

/**
 * Índice seguinte da lista de reprodução. Com repetição "uma", fica no
 * mesmo; com "toda", volta ao início; sem repetição, devolve -1 no fim.
 * Com aleatório, escolhe outro índice qualquer (nunca o mesmo, se houver
 * mais de um).
 */
export function proximoIndice(
  atual: number,
  total: number,
  repeticao: ModoRepeticao,
  aleatorio: boolean,
): number {
  if (total <= 0) return -1;
  if (repeticao === "uma") return atual;
  if (aleatorio) {
    if (total === 1) return 0;
    let seguinte = atual;
    while (seguinte === atual) seguinte = Math.floor(Math.random() * total);
    return seguinte;
  }
  const seguinte = atual + 1;
  if (seguinte < total) return seguinte;
  return repeticao === "toda" ? 0 : -1;
}

export function indiceAnterior(atual: number, total: number): number {
  if (total <= 0) return -1;
  return atual <= 0 ? total - 1 : atual - 1;
}

/** "O que está a tocar": nome sem extensão, ou "Nada a tocar". */
export function aTocar(ficheiro: FicheiroMedia | null): string {
  if (!ficheiro) return "Nada a tocar";
  return ficheiro.nome.replace(/\.[^.]+$/, "");
}

/** Formata segundos como m:ss (ex.: 0:42, 3:15). */
export function formatarTempo(segundos: number): string {
  if (!Number.isFinite(segundos) || segundos < 0) return "0:00";
  const total = Math.floor(segundos);
  return `${Math.floor(total / 60)}:${String(total % 60).padStart(2, "0")}`;
}

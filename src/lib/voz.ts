/** Ajudas da voz live: texto limpo para ler em voz alta e conversão
 * de áudio entre Blob e base64 (a ponte com o Rust). */

const MAX_TEXTO_VOZ = 2000;

/** Remove markdown/código para a leitura não dizer "asterisco asterisco". */
export function textoParaVoz(texto: string): string {
  const limpo = texto
    .replace(/```[\s\S]*?```/g, " ")
    .replace(/`([^`]*)`/g, "$1")
    .replace(/!\[[^\]]*\]\([^)]*\)/g, " ")
    .replace(/\[([^\]]*)\]\([^)]*\)/g, "$1")
    .replace(/^#{1,6}\s+/gm, "")
    .replace(/(\*\*|__)(.*?)\1/g, "$2")
    .replace(/(\*|_)(.*?)\1/g, "$2")
    .replace(/^\s*[-*+]\s+/gm, "")
    .replace(/^\s*\d+[.)]\s+/gm, "")
    .replace(/\|/g, " ")
    .replace(/\s+/g, " ")
    .trim();
  return limpo.length > MAX_TEXTO_VOZ ? `${limpo.slice(0, MAX_TEXTO_VOZ)}…` : limpo;
}

export async function blobParaBase64(blob: Blob): Promise<string> {
  const bytes = new Uint8Array(await blob.arrayBuffer());
  let binario = "";
  const passo = 0x8000;
  for (let i = 0; i < bytes.length; i += passo) {
    binario += String.fromCharCode(...bytes.subarray(i, i + passo));
  }
  return btoa(binario);
}

export function audioDeBase64(base64: string, mime: string): Blob {
  const binario = atob(base64);
  const bytes = new Uint8Array(binario.length);
  for (let i = 0; i < binario.length; i += 1) bytes[i] = binario.charCodeAt(i);
  return new Blob([bytes], { type: mime || "audio/wav" });
}

/** Nível RMS (0..1) de amostras do analisador, para detetar fala/silêncio. */
export function nivelRms(amostras: Float32Array): number {
  if (amostras.length === 0) return 0;
  let soma = 0;
  for (const amostra of amostras) soma += amostra * amostra;
  return Math.sqrt(soma / amostras.length);
}

export const LIMIAR_FALA = 0.025;
export const LIMIAR_INTERROMPER = 0.09;

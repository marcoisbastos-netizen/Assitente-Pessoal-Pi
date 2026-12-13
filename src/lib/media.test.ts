import { describe, expect, it } from "vitest";
import { aTocar, formatarTempo, indiceAnterior, proximoIndice } from "@/lib/media";
import type { FicheiroMedia } from "@/lib/types";

function media(nome: string): FicheiroMedia {
  return { nome, caminho: `/casa/${nome}`, tipo: "audio", suportado: true, tamanhoBytes: 1 };
}

describe("leitor de media", () => {
  it("avança e volta ao início só com repetição de tudo", () => {
    expect(proximoIndice(0, 3, "nenhuma", false)).toBe(1);
    expect(proximoIndice(2, 3, "nenhuma", false)).toBe(-1);
    expect(proximoIndice(2, 3, "toda", false)).toBe(0);
    expect(proximoIndice(1, 3, "uma", false)).toBe(1);
    expect(indiceAnterior(0, 3)).toBe(2);
    expect(indiceAnterior(1, 3)).toBe(0);
  });

  it("o aleatório nunca repete o mesmo quando há mais de um", () => {
    for (let i = 0; i < 20; i += 1) {
      expect(proximoIndice(1, 3, "nenhuma", true)).not.toBe(1);
    }
  });

  it("diz o que está a tocar sem a extensão", () => {
    expect(aTocar(media("musica-favorita.mp3"))).toBe("musica-favorita");
    expect(aTocar(null)).toBe("Nada a tocar");
  });

  it("formata o tempo como m:ss", () => {
    expect(formatarTempo(42)).toBe("0:42");
    expect(formatarTempo(195)).toBe("3:15");
    expect(formatarTempo(Number.NaN)).toBe("0:00");
  });
});

import { describe, expect, it } from "vitest";

import { audioDeBase64, blobParaBase64, nivelRms, textoParaVoz } from "./voz";

describe("textoParaVoz", () => {
  it("remove markdown e código", () => {
    expect(textoParaVoz("**Hoje tens 3 coisas:**\n- Aula\n- `código`")).toBe(
      "Hoje tens 3 coisas: Aula código",
    );
    expect(textoParaVoz("Antes\n```js\nconst x = 1;\n```\nDepois")).toBe("Antes Depois");
  });
});

describe("base64 de áudio", () => {
  it("ida e volta", async () => {
    const blob = new Blob([new Uint8Array([1, 2, 3, 250])], { type: "audio/webm" });
    const base64 = await blobParaBase64(blob);
    const volta = audioDeBase64(base64, "audio/webm");
    expect(new Uint8Array(await volta.arrayBuffer())).toEqual(new Uint8Array([1, 2, 3, 250]));
  });
});

describe("nivelRms", () => {
  it("silêncio é zero e fala sobe", () => {
    expect(nivelRms(new Float32Array([0, 0, 0]))).toBe(0);
    expect(nivelRms(new Float32Array([0.5, -0.5]))).toBeCloseTo(0.5);
  });
});

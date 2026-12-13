import { render, screen } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { describe, expect, it, vi } from "vitest";

import { AssistenteNav } from "@/components/assistente-nav";
import { LiveCard } from "@/components/live-card";

describe("AssistenteNav (v6)", () => {
  it("mostra os separadores estilo Muse e muda de secção", async () => {
    const onSection = vi.fn();
    render(<AssistenteNav section="conversa" onSection={onSection} onNewChat={vi.fn()} />);
    for (const rotulo of [
      "Conversa",
      "Feed",
      "Ideias",
      "Objetivos",
      "Biblioteca",
      "Configurações",
      "Definições",
    ]) {
      expect(screen.getByRole("button", { name: new RegExp(rotulo) })).toBeTruthy();
    }
    await userEvent.click(screen.getByRole("button", { name: /Ideias/ }));
    expect(onSection).toHaveBeenCalledWith("ideias");
  });
});

describe("LiveCard (v6)", () => {
  it("abre com a mascote, botão Falar e termina ao clique", async () => {
    const onClose = vi.fn();
    render(<LiveCard open piWorking={false} onClose={onClose} onConversar={vi.fn()} />);
    expect(screen.getByAltText("Mascote do assistente")).toBeTruthy();
    expect(screen.getByRole("button", { name: /Falar/ })).toBeTruthy();
    await userEvent.click(screen.getByRole("button", { name: /Terminar chamada/ }));
    expect(onClose).toHaveBeenCalled();
  });

  it("reflete o Pi real a trabalhar", () => {
    render(<LiveCard open piWorking onClose={vi.fn()} onConversar={vi.fn()} />);
    expect(screen.getByText("A pensar…")).toBeTruthy();
  });
});

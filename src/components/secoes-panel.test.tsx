import { render, screen } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { afterEach, describe, expect, it, vi } from "vitest";

import { BibliotecaPanel, FeedPanel, IdeiasPanel, ObjetivosPanel } from "@/components/secoes-panel";
import { desktop } from "@/lib/bridge";

afterEach(() => {
  vi.restoreAllMocks();
});

describe("Secções v6 funcionais (2026-12-13)", () => {
  it("Objetivos: lista com progresso e cria novo", async () => {
    vi.spyOn(desktop, "listarObjetivos").mockResolvedValue([
      {
        id: "1",
        titulo: "Terminar o curso",
        descricao: null,
        progresso: 50,
        concluido: false,
        criadoEm: "2026-12-13T10:00:00Z",
      },
    ]);
    const criar = vi.spyOn(desktop, "criarObjetivo").mockResolvedValue({
      id: "2",
      titulo: "Lançar a Pafiworky",
      descricao: null,
      progresso: 0,
      concluido: false,
      criadoEm: "2026-12-13T10:00:00Z",
    });
    render(<ObjetivosPanel />);
    expect(await screen.findByText("Terminar o curso")).toBeTruthy();
    expect(screen.getAllByText("50%").length).toBeGreaterThanOrEqual(2);
    await userEvent.type(screen.getByLabelText("Novo objetivo"), "Lançar a Pafiworky");
    await userEvent.click(screen.getByRole("button", { name: /Adicionar/ }));
    expect(criar).toHaveBeenCalledWith({ titulo: "Lançar a Pafiworky" });
  });

  it("Ideias: promove a objetivo", async () => {
    vi.spyOn(desktop, "listarIdeias").mockResolvedValue([
      { id: "1", texto: "Vídeos de electrónica", criadaEm: "2026-12-13T10:00:00Z" },
    ]);
    const promover = vi
      .spyOn(desktop, "promoverIdeia")
      .mockResolvedValue({ destino: "objetivo", titulo: "Vídeos de electrónica" });
    render(<IdeiasPanel />);
    expect(await screen.findByText("Vídeos de electrónica")).toBeTruthy();
    await userEvent.click(screen.getByRole("button", { name: "Tornar objetivo" }));
    expect(promover).toHaveBeenCalledWith("1", "objetivo");
    expect(await screen.findByText(/passou a objetivo/)).toBeTruthy();
  });

  it("Biblioteca: loja com catálogo e confirmação antes de instalar", async () => {
    vi.spyOn(desktop, "catalogoBiblioteca").mockResolvedValue([
      {
        id: "npm:pi-code",
        nome: "pi-code",
        descricao: "Experiência Claude Code no Pi",
        fonte: "Packages do Pi · npm",
        tipo: "plugin",
        instrucoesUrl: "https://registry.npmjs.org/pi-code/latest",
        comando: "pi install npm:pi-code",
        paginaUrl: "https://pi.dev/packages?name=pi-code",
        nota: "",
        confirmacaoReforcada: false,
      },
      {
        id: "ferramenta:agent-desktop",
        nome: "agent-desktop",
        descricao: "Usar programas do PC",
        fonte: "GitHub · vercel-labs/agent-desktop",
        tipo: "ferramenta",
        instrucoesUrl: "https://raw.githubusercontent.com/vercel-labs/agent-desktop/main/README.md",
        comando: "npm install -g agent-desktop",
        paginaUrl: "https://github.com/vercel-labs/agent-desktop",
        nota: "Licença Apache-2.0. Só usar com confirmação em cada ação.",
        confirmacaoReforcada: true,
      },
      {
        id: "skill:education-agent-skills",
        nome: "Education Agent Skills",
        descricao: "Skills para ensinar melhor",
        fonte: "Skills · GitHub",
        tipo: "skill",
        instrucoesUrl:
          "https://raw.githubusercontent.com/GarethManning/education-agent-skills/main/README.md",
        comando: "npx skills add GarethManning/education-agent-skills -y",
        paginaUrl: "https://github.com/GarethManning/education-agent-skills",
        nota: "Licença CC BY-SA 4.0: adaptações têm de ser partilhadas nos mesmos termos.",
        confirmacaoReforcada: false,
      },
    ]);
    vi.spyOn(desktop, "listarInstalacoes").mockResolvedValue([]);
    render(<BibliotecaPanel />);
    expect(await screen.findByText("pi-code")).toBeTruthy();
    await userEvent.click(screen.getAllByRole("button", { name: /Instalar/ })[0]);
    expect(await screen.findByText(/Instalar muda o assistente/)).toBeTruthy();
    await userEvent.click(screen.getByRole("button", { name: "Cancelar" }));
    expect(await screen.findByText(/CC BY-SA 4.0/)).toBeTruthy();
    const botoes = screen.getAllByRole("button", { name: /Instalar/ });
    await userEvent.click(botoes[1]);
    expect(await screen.findByText(/poderosa e arriscada/)).toBeTruthy();
  });

  it("Feed: sem chaves diz o que falta, sem inventar notícias", async () => {
    vi.spyOn(desktop, "estadoFeed").mockResolvedValue({
      temChaveGnews: false,
      temChaveYoutube: false,
      nichos: ["futebol", "inteligência artificial"],
      resumoAgendado: "nunca",
      mensagem: "Faltam as chaves gratuitas",
    });
    render(<FeedPanel />);
    expect(await screen.findByText(/cria as chaves gratuitas/)).toBeTruthy();
  });

  it("Feed: notícias do nicho com chave", async () => {
    vi.spyOn(desktop, "estadoFeed").mockResolvedValue({
      temChaveGnews: true,
      temChaveYoutube: false,
      nichos: ["futebol"],
      resumoAgendado: "diario",
      mensagem: "Notícias ligadas.",
    });
    vi.spyOn(desktop, "buscarNoticias").mockResolvedValue([
      {
        titulo: "Angola vence",
        descricao: "Resumo",
        url: "https://exemplo.ao/1",
        fonte: "Jornal Exemplo",
        publicadoEm: "2026-12-13T08:00:00Z",
        imagem: null,
      },
    ]);
    render(<FeedPanel />);
    expect(await screen.findByText("Angola vence")).toBeTruthy();
  });
});

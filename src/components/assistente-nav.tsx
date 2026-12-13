import { Library, Lightbulb, MessageSquare, Plus, Rss, Settings, Target } from "lucide-react";

import mascote from "@/assets/mascote.webp";
import { useAppStore } from "@/stores/app-store";

export type AssistenteSection =
  | "conversa"
  | "feed"
  | "ideias"
  | "objetivos"
  | "biblioteca"
  | "configuracoes";

const SECOES: { id: AssistenteSection; rotulo: string; Icone: typeof MessageSquare }[] = [
  { id: "conversa", rotulo: "Conversa", Icone: MessageSquare },
  { id: "feed", rotulo: "Feed", Icone: Rss },
  { id: "ideias", rotulo: "Ideias", Icone: Lightbulb },
  { id: "objetivos", rotulo: "Objetivos", Icone: Target },
  { id: "biblioteca", rotulo: "Biblioteca", Icone: Library },
  { id: "configuracoes", rotulo: "Configurações", Icone: Settings },
];

/**
 * Barra lateral da interface v6 (estilo Muse): Separadores e
 * Definições. Feed, Ideias, Objetivos e Biblioteca funcionam com
 * dados reais locais (2026-12-13). Espaços e Comunicar um problema
 * saíram na reorganização — eram da base, para programadores.
 */
export function AssistenteNav({
  section,
  onSection,
  onNewChat,
}: {
  section: AssistenteSection;
  onSection: (section: AssistenteSection) => void;
  onNewChat: () => void;
}) {
  const nome = useAppStore((snapshot) => snapshot.settings.nomeAssistente ?? "Assistente");
  const mostrarMascote = useAppStore((snapshot) => snapshot.settings.mostrarMascote !== false);
  return (
    <aside className="assistente-nav" aria-label="Navegação do assistente">
      <div className="assistente-brand">
        {mostrarMascote && <img src={mascote} alt="" className="assistente-brand-avatar" />}
        <span>{nome}</span>
      </div>
      <button type="button" className="assistente-new-chat" onClick={onNewChat}>
        <Plus size={18} aria-hidden /> Nova conversa
      </button>
      <div className="assistente-nav-label">Separadores</div>
      <nav>
        {SECOES.map(({ id, rotulo, Icone }) => (
          <button
            key={id}
            type="button"
            className="assistente-nav-item"
            data-on={section === id || undefined}
            aria-current={section === id ? "page" : undefined}
            onClick={() => onSection(id)}
          >
            <Icone size={22} aria-hidden />
            <span>{rotulo}</span>
          </button>
        ))}
      </nav>
      <div className="assistente-nav-spacer" />
      <button
        type="button"
        className="assistente-nav-item"
        data-on={section === "configuracoes" || undefined}
        onClick={() => onSection("configuracoes")}
      >
        <Settings size={22} aria-hidden />
        <span>Definições</span>
      </button>
    </aside>
  );
}

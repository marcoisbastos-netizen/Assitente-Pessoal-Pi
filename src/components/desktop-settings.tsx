import { useEffect, useState } from "react";

import { Button } from "@/components/ui/button";
import type { AppSettings } from "@/lib/types";
import { appStore } from "@/stores/app-store";

const DEFAULT_SHORTCUT = "Ctrl+Alt+P";

/** Windows shell preferences: completion toasts, tray behaviour and quick entry. */
export function DesktopSettings({ settings }: { settings: AppSettings }) {
  const notify = settings.notifyOnCompletion !== false;
  const tray = settings.minimizeToTray === true;
  const savedShortcut = settings.quickEntryShortcut ?? DEFAULT_SHORTCUT;
  const [shortcut, setShortcut] = useState(savedShortcut);

  useEffect(() => setShortcut(savedShortcut), [savedShortcut]);

  return (
    <section className="settings-section">
      <h3>Computador</h3>
      <div className="setting-row">
        <span>
          <strong>Avisar quando terminar</strong>
          <small>Mostra uma notificação quando o assistente terminar ou precisar de ti.</small>
        </span>
        <button
          type="button"
          className="switch"
          role="switch"
          aria-checked={notify}
          aria-label="Avisar quando terminar"
          data-on={notify}
          onClick={() => void appStore.updateSettings({ notifyOnCompletion: !notify })}
        >
          <span />
        </button>
      </div>
      <div className="setting-row">
        <span>
          <strong>Continuar em segundo plano</strong>
          <small>Fechar a janela esconde a app; sair é pelo ícone junto ao relógio.</small>
        </span>
        <button
          type="button"
          className="switch"
          role="switch"
          aria-checked={tray}
          aria-label="Continuar em segundo plano"
          data-on={tray}
          onClick={() => void appStore.updateSettings({ minimizeToTray: !tray })}
        >
          <span />
        </button>
      </div>
      <form
        className="setting-row"
        onSubmit={(event) => {
          event.preventDefault();
          void appStore.updateSettings({ quickEntryShortcut: shortcut.trim() });
        }}
      >
        <span>
          <strong>Atalho para falar depressa</strong>
          <small>Abre uma caixinha para escreveres de qualquer sítio. Vazio desliga.</small>
        </span>
        <span className="shortcut-input">
          <input
            aria-label="Atalho para falar depressa"
            value={shortcut}
            placeholder="Desligado"
            spellCheck={false}
            onChange={(event) => setShortcut(event.target.value)}
          />
          <Button size="sm" type="submit" disabled={shortcut.trim() === savedShortcut}>
            Guardar
          </Button>
        </span>
      </form>
    </section>
  );
}

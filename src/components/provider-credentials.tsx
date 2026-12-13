import { KeyRound } from "lucide-react";
import { useState } from "react";

import { Button } from "@/components/ui/button";
import { appStore, useAppStore } from "@/stores/app-store";

/** Chaves dos provedores de IA do Pi (Gemini, Groq, …). Reutiliza as
 * credenciais seguras da base: cofre do SO, injetadas só no Pi.
 * Nunca texto simples em ficheiros. */
export function ProviderCredentials() {
  const providers = useAppStore((snapshot) => snapshot.providers);
  const [providerId, setProviderId] = useState<string | null>(null);
  const [secret, setSecret] = useState("");

  return (
    <section className="settings-section">
      <div className="settings-heading">
        <div>
          <h3>Provedores de IA</h3>
          <p>
            Chaves que o Pi usa para falar com os modelos. Ficam no cofre seguro do sistema e só são
            entregues ao Pi — nunca em texto simples.
          </p>
        </div>
      </div>
      <div className="provider-list">
        {providers.map((provider) => (
          <div className="provider-row" key={provider.id}>
            <button
              type="button"
              className="provider-summary"
              onClick={() => {
                setProviderId(providerId === provider.id ? null : provider.id);
                setSecret("");
              }}
            >
              <span className="provider-icon">
                <KeyRound size={13} />
              </span>
              <span>
                <strong>{provider.name}</strong>
                <small>{provider.environmentVariable}</small>
              </span>
              <span
                className="credential-source"
                data-set={provider.configuredInApp || provider.configuredInPi}
              >
                {provider.configuredInPi
                  ? "No Pi"
                  : provider.configuredInApp
                    ? "Guardada"
                    : "Por definir"}
              </span>
            </button>
            {providerId === provider.id && (
              <div className="credential-editor">
                {provider.configuredInPi && (
                  <p>A credencial gerida pelo Pi tem prioridade sobre esta chave.</p>
                )}
                <input
                  className="field-input"
                  type="password"
                  autoComplete="off"
                  value={secret}
                  onChange={(event) => setSecret(event.target.value)}
                  placeholder="Cola a chave aqui"
                  aria-label={`Chave de ${provider.name}`}
                />
                <div>
                  <Button
                    size="sm"
                    disabled={!secret.trim()}
                    variant="primary"
                    onClick={() => {
                      void appStore.setProviderKey(provider.id, secret);
                      setSecret("");
                    }}
                  >
                    Guardar chave
                  </Button>
                  {provider.configuredInApp && (
                    <Button
                      size="sm"
                      variant="ghost"
                      onClick={() => void appStore.deleteProviderKey(provider.id)}
                    >
                      Apagar chave
                    </Button>
                  )}
                </div>
              </div>
            )}
          </div>
        ))}
      </div>
    </section>
  );
}

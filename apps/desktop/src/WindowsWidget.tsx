import type { DashboardSettings, DashboardState, Provider, Snapshot } from './contract';
import './windows-widget.css';

const providerNames: Record<Provider, string> = {
  codex: 'Codex',
  claude: 'Claude',
  gemini: 'Gemini',
};

interface WindowsWidgetViewProps {
  state: DashboardState;
  snapshot: Snapshot | null;
  settings: DashboardSettings;
  onRefresh?: () => void;
  onOpenSettings?: () => void;
  onOpenDashboard?: () => void;
  onQuit?: () => void;
}

export function WindowsWidgetView({
  state,
  snapshot,
  settings,
  onRefresh,
  onOpenSettings,
  onOpenDashboard,
  onQuit,
}: WindowsWidgetViewProps) {
  const providers = (snapshot?.providers ?? [])
    .filter((usage) => settings.visibleProviders.includes(usage.provider))
    .sort(
      (left, right) =>
        settings.providerOrder.indexOf(left.provider) -
        settings.providerOrder.indexOf(right.provider),
    );
  const sharedSeen = new Set<string>();
  const stale = Boolean(
    snapshot?.stale || state === 'error' || state === 'disconnected',
  );

  return (
    <main className="windows-widget" aria-label="QuotaBar sempre visível">
      <header className="windows-widget-header">
        <strong>QuotaBar</strong>
        {stale && snapshot && <span role="status">Dados desatualizados</span>}
        <nav aria-label="Ações do widget">
          {onRefresh && (
            <button onClick={onRefresh}>Atualizar agora</button>
          )}
          {onOpenSettings && (
            <button onClick={onOpenSettings}>Propriedades</button>
          )}
          {onOpenDashboard && (
            <button onClick={onOpenDashboard}>Abrir dashboard</button>
          )}
          {onQuit && <button onClick={onQuit}>Sair</button>}
        </nav>
      </header>
      {state === 'loading' && <p role="status">Conectando ao daemon…</p>}
      {(state === 'disconnected' || state === 'error') && (
        <p role="status">
          Daemon desconectado · últimas cotas preservadas quando disponíveis
        </p>
      )}
      {state === 'partial' && <p role="status">Alguns provedores estão indisponíveis</p>}
      <section className="windows-widget-providers" aria-label="Cotas por provedor">
        {providers.map((usage) => {
          const windows = usage.windows.filter((window) => {
            const setting = settings.visibleWindows.find(
              (item) =>
                item.provider === usage.provider && item.windowId === window.id,
            );
            if (setting?.visible === false) return false;
            if (!window.sharedQuotaId) return true;
            if (sharedSeen.has(window.sharedQuotaId)) return false;
            sharedSeen.add(window.sharedQuotaId);
            return true;
          });
          const name = providerNames[usage.provider];
          const status =
            usage.status === 'available'
              ? 'Conectado'
              : usage.status === 'authentication_required'
                ? 'Autenticação necessária'
                : usage.status === 'error'
                  ? 'Erro'
                  : 'Indisponível';
          return (
            <article
              className="windows-widget-provider"
              key={`${usage.provider}-${usage.source}`}
            >
              <h2>
                <span
                  className={`provider-icon ${usage.provider}`}
                  aria-hidden="true"
                >
                  {name[0]}
                </span>
                {name}
              </h2>
              <span className="windows-widget-status">{status}</span>
              {windows.length ? (
                windows.map((window) => {
                  const percent = settings.showRemaining
                    ? window.remainingPercent
                    : window.usedPercent;
                  const label = settings.showRemaining ? 'restante' : 'usado';
                  const valueLabel =
                    percent === null
                      ? 'N/D'
                      : `${formatPercent(percent)}% ${label}`;
                  const consumed = window.usedPercent;
                  const fillClass =
                    consumed === null
                      ? 'unknown'
                      : consumed >= 90
                        ? 'high'
                        : consumed >= 75
                          ? 'medium'
                          : '';
                  return (
                    <div className="windows-widget-window" key={window.id}>
                      <div className="windows-widget-window-label">
                        <span>{window.label}</span>
                        <strong>{valueLabel}</strong>
                      </div>
                      <div
                        className="windows-widget-track"
                        role="progressbar"
                        aria-label={`${name}, ${window.label}, usado`}
                        aria-valuemin={0}
                        aria-valuemax={100}
                        aria-valuenow={consumed ?? undefined}
                        aria-valuetext={
                          consumed === null
                            ? 'N/D'
                            : `${formatPercent(consumed)}% usado`
                        }
                      >
                        <span
                          className={fillClass}
                          style={{ width: `${consumed ?? 0}%` }}
                        />
                      </div>
                    </div>
                  );
                })
              ) : (
                <p className="windows-widget-empty">Cota N/D</p>
              )}
            </article>
          );
        })}
      </section>
    </main>
  );
}

function formatPercent(value: number): string {
  return Number.isInteger(value) ? `${value}` : value.toFixed(1);
}

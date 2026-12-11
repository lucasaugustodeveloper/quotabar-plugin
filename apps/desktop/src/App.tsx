import { useCallback, useEffect, useRef, useState } from 'react';
import brandIcon from '../../../assets/icons/quotabar.png';
import type {
  DashboardSettings,
  DashboardState,
  DashboardTab,
  Provider,
  ProviderUsage,
  Snapshot,
  UsageWindow,
} from './contract';
import { defaultSettings } from './contract';
import {
  getDashboardData,
  refreshDashboard,
  updateDashboardSettings,
} from './ipc';
import './dashboard.css';

const providerNames: Record<Provider, string> = {
  codex: 'Codex',
  claude: 'Claude',
  gemini: 'Gemini',
};

interface DashboardViewProps {
  state: DashboardState;
  snapshot: Snapshot | null;
  settings: DashboardSettings;
  activeTab: DashboardTab;
  page?: 'overview' | 'settings';
  onPageChange?: (page: 'overview' | 'settings') => void;
  onTabChange?: (tab: DashboardTab) => void;
  onRefresh?: () => void;
  onSettingsChange?: (patch: Partial<DashboardSettings>) => void;
  refreshing?: boolean;
}

export function DashboardView({
  state,
  snapshot,
  settings,
  activeTab,
  page = 'settings',
  onPageChange,
  onTabChange,
  onRefresh,
  onSettingsChange,
  refreshing = false,
}: DashboardViewProps) {
  const providers = (snapshot?.providers ?? [])
    .filter(
      (usage) =>
        page === 'settings' ||
        settings.visibleProviders.includes(usage.provider),
    )
    .filter(
      (usage) =>
        page === 'settings' ||
        activeTab === 'all' ||
        usage.source === activeTab,
    )
    .sort(
      (left, right) =>
        settings.providerOrder.indexOf(left.provider) -
        settings.providerOrder.indexOf(right.provider),
    );
  const message =
    state === 'loading'
      ? 'Conectando ao daemon…'
      : state === 'disconnected'
        ? 'Daemon desconectado. Inicie o serviço da QuotaBar para carregar cotas.'
        : state === 'error'
          ? 'Não foi possível carregar os dados do daemon.'
          : state === 'partial'
            ? 'Conectado; alguns provedores estão indisponíveis.'
            : null;
  const sharedSeen = new Set<string>();

  return (
    <main
      className={
        settings.compact ? 'dashboard-shell compact' : 'dashboard-shell'
      }
    >
      <header className="topbar">
        <div className="brand">
          <img className="brand-mark" src={brandIcon} alt="" />
          <div>
            <h1>QuotaBar</h1>
            <p>Configuração das cotas de IA</p>
          </div>
        </div>
        <button
          className="primary-button"
          type="button"
          onClick={onRefresh}
          disabled={refreshing || state === 'loading'}
        >
          {refreshing ? 'Atualizando…' : 'Atualizar agora'}
        </button>
      </header>

      <nav className="main-nav" aria-label="Navegação principal">
        <button
          type="button"
          className={
            page === 'overview' ? 'main-nav-item active' : 'main-nav-item'
          }
          aria-current={page === 'overview' ? 'page' : undefined}
          onClick={() => onPageChange?.('overview')}
        >
          Visão Geral
        </button>
        <button
          type="button"
          className={
            page === 'settings' ? 'main-nav-item active' : 'main-nav-item'
          }
          aria-current={page === 'settings' ? 'page' : undefined}
          onClick={() => onPageChange?.('settings')}
        >
          Configurações
        </button>
      </nav>

      {page === 'overview' && (
        <nav className="tabs" aria-label="Fontes de cotas">
          {(['cli', 'web', 'all'] as const).map((tab) => (
            <button
              key={tab}
              type="button"
              className={activeTab === tab ? 'tab active' : 'tab'}
              aria-pressed={activeTab === tab}
              onClick={() => onTabChange?.(tab)}
            >
              {tab === 'all' ? 'Geral' : tab.toUpperCase()}
            </button>
          ))}
          <span className="tab-spacer" />
          <label className="remaining-toggle">
            <input
              type="checkbox"
              checked={settings.showRemaining}
              onChange={(event) =>
                onSettingsChange?.({
                  showRemaining: event.currentTarget.checked,
                })
              }
            />
            Mostrar restante
          </label>
        </nav>
      )}

      {snapshot?.stale && (
        <div className="notice stale-notice" role="status">
          Dados desatualizados · último snapshot válido mantido
        </div>
      )}
      {message && (
        <div
          className={`notice ${state === 'error' ? 'error-notice' : ''}`}
          role="status"
        >
          {message}
        </div>
      )}
      {state === 'ready' && !message && providers.length === 0 && (
        <div className="empty-state">
          Nenhum provedor disponível para este filtro.
        </div>
      )}

      {page === 'settings' && (
        <section className="general-card" aria-labelledby="general-title">
          <h2 id="general-title">Configurações Gerais</h2>
          <p>Defina a apresentação e a atualização das cotas do QuotaBar.</p>
          <div className="general-controls">
            <label className="switch-setting">
              <input
                type="checkbox"
                checked={settings.compact}
                onChange={(event) =>
                  onSettingsChange?.({ compact: event.currentTarget.checked })
                }
              />
              <span>
                <strong>Modo compacto</strong>
                <small>Reduz os detalhes exibidos nos cartões.</small>
              </span>
            </label>
            <label className="switch-setting">
              <input
                type="checkbox"
                checked={settings.showRemaining}
                onChange={(event) =>
                  onSettingsChange?.({
                    showRemaining: event.currentTarget.checked,
                  })
                }
              />
              <span>
                <strong>Mostrar restante</strong>
                <small>Mostra a cota disponível em vez do consumo.</small>
              </span>
            </label>
            <label className="interval-setting">
              Intervalo de atualização
              <select
                value={settings.refreshIntervalSeconds}
                onChange={(event) =>
                  onSettingsChange?.({
                    refreshIntervalSeconds: Number(event.currentTarget.value),
                  })
                }
              >
                <option value={60}>1 minuto</option>
                <option value={300}>5 minutos</option>
                <option value={600}>10 minutos</option>
                <option value={1800}>30 minutos</option>
                <option value={3600}>60 minutos</option>
              </select>
            </label>
          </div>
        </section>
      )}

      <section
        className={
          page === 'settings'
            ? 'providers-section settings-providers'
            : 'providers-section'
        }
        aria-label="Cotas por provedor"
      >
        {page === 'settings' && (
          <div className="providers-heading">
            <h2>Provedores</h2>
            <p>Configure os provedores de IA que deseja monitorar.</p>
          </div>
        )}
        <div className="provider-grid">
          {providers.map((usage) => (
            <ProviderCard
              key={`${usage.provider}-${usage.source}`}
              usage={usage}
              settings={settings}
              onSettingsChange={onSettingsChange}
              sharedSeen={sharedSeen}
              showVisibility={page === 'settings'}
            />
          ))}
        </div>
      </section>

      {page === 'overview' && (
        <section className="preferences" aria-labelledby="preferences-title">
          <div className="section-heading">
            <div>
              <p className="eyebrow">PREFERÊNCIAS</p>
              <h2 id="preferences-title">Compartilhadas com o painel</h2>
            </div>
          </div>
          <div className="preference-row">
            <fieldset className="provider-visibility">
              <legend>Provedores visíveis</legend>
              {(['codex', 'claude', 'gemini'] as const).map((provider) => (
                <label key={provider}>
                  <input
                    type="checkbox"
                    checked={settings.visibleProviders.includes(provider)}
                    onChange={(event) => {
                      const visibleProviders = event.currentTarget.checked
                        ? [...settings.visibleProviders, provider]
                        : settings.visibleProviders.filter(
                            (item) => item !== provider,
                          );
                      onSettingsChange?.({ visibleProviders });
                    }}
                  />
                  {providerNames[provider]}
                </label>
              ))}
            </fieldset>
            <label className="compact-setting">
              <input
                type="checkbox"
                checked={settings.compact}
                onChange={(event) =>
                  onSettingsChange?.({ compact: event.currentTarget.checked })
                }
              />
              Modo compacto
            </label>
            <label className="interval-setting">
              Atualização automática
              <select
                value={settings.refreshIntervalSeconds}
                onChange={(event) =>
                  onSettingsChange?.({
                    refreshIntervalSeconds: Number(event.currentTarget.value),
                  })
                }
              >
                <option value={60}>1 minuto</option>
                <option value={300}>5 minutos</option>
                <option value={600}>10 minutos</option>
                <option value={1800}>30 minutos</option>
                <option value={3600}>60 minutos</option>
              </select>
            </label>
          </div>
          <p className="settings-hint">
            As alterações são salvas pelo daemon e também aparecem nas
            propriedades do plugin XFCE.
          </p>
        </section>
      )}

      <footer className="dashboard-footer">
        <span>
          {snapshot?.updatedAt
            ? `Última sincronização ${formatTimestamp(snapshot.updatedAt)}`
            : 'Aguardando primeira sincronização'}
        </span>
        <span className="connection-state">
          <i
            className={
              state === 'ready' || state === 'partial'
                ? 'status-dot online'
                : 'status-dot'
            }
          />
          {state === 'ready' || state === 'partial'
            ? 'Daemon local'
            : state === 'loading'
              ? 'Conectando'
              : 'Sem conexão'}
        </span>
      </footer>
    </main>
  );
}

function ProviderCard({
  usage,
  settings,
  onSettingsChange,
  sharedSeen,
  showVisibility,
}: {
  usage: ProviderUsage;
  settings: DashboardSettings;
  onSettingsChange?: (patch: Partial<DashboardSettings>) => void;
  sharedSeen: Set<string>;
  showVisibility: boolean;
}) {
  const visibleWindows = usage.windows
    .filter(
      (window) =>
        settings.visibleWindows.find(
          (item) =>
            item.provider === usage.provider && item.windowId === window.id,
        )?.visible !== false,
    )
    .filter((window) => {
      if (!window.sharedQuotaId) return true;
      if (sharedSeen.has(window.sharedQuotaId)) return false;
      sharedSeen.add(window.sharedQuotaId);
      return true;
    });
  const models = [
    ...new Set(
      usage.windows
        .map((window) => window.model)
        .filter((model): model is string => Boolean(model)),
    ),
  ];
  const selectedModel = settings.selectedModels.find(
    (item) => item.provider === usage.provider,
  )?.model;
  const selectedWindows = selectedModel
    ? visibleWindows.filter((window) => window.model === selectedModel)
    : visibleWindows;
  const statusLabel =
    usage.status === 'available'
      ? 'Disponível'
      : usage.status === 'authentication_required'
        ? 'Autenticação necessária'
        : usage.status === 'error'
          ? 'Erro de atualização'
          : 'Indisponível';

  return (
    <article className="provider-card">
      <header className="card-header">
        <span className={`provider-icon ${usage.provider}`} aria-hidden="true">
          {usage.provider.slice(0, 1).toUpperCase()}
        </span>
        <div className="provider-title">
          <h2>{providerNames[usage.provider]}</h2>
          <span>
            {usage.source.toUpperCase()}
            {usage.plan ? ` · ${usage.plan}` : ''}
          </span>
        </div>
        <span className={`provider-status ${usage.status}`}>
          <i className="status-dot" />
          {statusLabel}
        </span>
        {showVisibility && (
          <label className="provider-toggle">
            <input
              type="checkbox"
              checked={settings.visibleProviders.includes(usage.provider)}
              onChange={(event) => {
                const visibleProviders = event.currentTarget.checked
                  ? [...settings.visibleProviders, usage.provider]
                  : settings.visibleProviders.filter(
                      (item) => item !== usage.provider,
                    );
                onSettingsChange?.({ visibleProviders });
              }}
            />
            <span>Mostrar</span>
          </label>
        )}
      </header>
      {(usage.account || models.length > 1) && (
        <div className="account-row">
          {usage.account && <span>{usage.account}</span>}
          {models.length > 1 && (
            <label>
              Modelo
              <select
                value={selectedModel ?? ''}
                onChange={(event) => {
                  const selectedModels = settings.selectedModels.filter(
                    (item) => item.provider !== usage.provider,
                  );
                  if (event.currentTarget.value)
                    selectedModels.push({
                      provider: usage.provider,
                      model: event.currentTarget.value,
                    });
                  onSettingsChange?.({ selectedModels });
                }}
              >
                <option value="">Todos os modelos</option>
                {models.map((model) => (
                  <option key={model} value={model}>
                    {model}
                  </option>
                ))}
              </select>
            </label>
          )}
        </div>
      )}
      <div className="windows-list">
        {selectedWindows.length ? (
          selectedWindows.map((window) => (
            <UsageWindowRow
              key={window.id}
              usage={usage}
              window={window}
              settings={settings}
              onSettingsChange={onSettingsChange}
            />
          ))
        ) : (
          <div className="no-windows">
            {usage.windows.length
              ? 'Nenhuma janela visível'
              : 'Cota N/D · nenhuma janela disponível'}
          </div>
        )}
      </div>
      {usage.error && <p className="provider-error">{usage.error.message}</p>}
      <div className="card-footer">
        <span>Fonte: {usage.source.toUpperCase()}</span>
        <span>
          {usage.updatedAt
            ? formatTimestamp(usage.updatedAt)
            : 'Atualização N/D'}
        </span>
      </div>
    </article>
  );
}

function UsageWindowRow({
  usage,
  window,
  settings,
  onSettingsChange,
}: {
  usage: ProviderUsage;
  window: UsageWindow;
  settings: DashboardSettings;
  onSettingsChange?: (patch: Partial<DashboardSettings>) => void;
}) {
  const value = settings.showRemaining
    ? window.remainingPercent
    : window.usedPercent;
  const used = window.usedPercent;
  const label = settings.showRemaining ? 'restante' : 'usado';
  const percent = value === null ? 'N/D' : `${formatPercent(value)}%`;
  const configured = settings.visibleWindows.find(
    (item) => item.provider === usage.provider && item.windowId === window.id,
  );
  return (
    <div className="usage-window">
      <div className="window-heading">
        <div>
          <h3>{window.label}</h3>
          <span>
            {window.period === 'session'
              ? 'Sessão'
              : window.period === 'daily'
                ? 'Diário'
                : window.period === 'weekly'
                  ? 'Semanal'
                  : window.period === 'monthly'
                    ? 'Mensal'
                    : 'Personalizado'}
            {window.sharedQuotaId ? ' · Cota compartilhada' : ''}
          </span>
        </div>
        <div className="window-value">
          <strong>{percent}</strong>
          <span>{label}</span>
        </div>
      </div>
      <div className="usage-track" aria-hidden="true">
        <span
          className={
            used === null
              ? 'usage-fill unknown'
              : used >= 90
                ? 'usage-fill high'
                : used >= 75
                  ? 'usage-fill medium'
                  : 'usage-fill'
          }
          style={{ width: `${used ?? 0}%` }}
        />
      </div>
      <div className="window-meta">
        {window.model && <span>{window.model}</span>}
        <span>
          {window.resetsAt
            ? `Reset ${formatTimestamp(window.resetsAt)}`
            : 'Reset N/D'}
        </span>
      </div>
      {onSettingsChange && (
        <label className="window-visibility">
          <input
            type="checkbox"
            checked={configured?.visible !== false}
            onChange={(event) => {
              const visibleWindows = settings.visibleWindows.filter(
                (item) =>
                  !(
                    item.provider === usage.provider &&
                    item.windowId === window.id
                  ),
              );
              visibleWindows.push({
                provider: usage.provider,
                windowId: window.id,
                visible: event.currentTarget.checked,
              });
              onSettingsChange({ visibleWindows });
            }}
          />
          Mostrar janela
        </label>
      )}
    </div>
  );
}

export function App() {
  const [state, setState] = useState<DashboardState>('loading');
  const [snapshot, setSnapshot] = useState<Snapshot | null>(null);
  const [settings, setSettings] = useState(defaultSettings);
  const [activeTab, setActiveTab] = useState<DashboardTab>('all');
  const [page, setPage] = useState<'overview' | 'settings'>('settings');
  const [refreshing, setRefreshing] = useState(false);
  const hasSnapshot = useRef(false);

  const load = useCallback(async () => {
    try {
      const data = await getDashboardData();
      setSnapshot(data.snapshot);
      hasSnapshot.current = true;
      setSettings(data.settings);
      const available = data.snapshot.providers.some(
        (provider) => provider.status === 'available',
      );
      const unavailable = data.snapshot.providers.some(
        (provider) => provider.status !== 'available',
      );
      setState(available && unavailable ? 'partial' : 'ready');
    } catch {
      setState(hasSnapshot.current ? 'error' : 'disconnected');
    }
  }, []);

  useEffect(() => {
    void load();
    const timer = window.setInterval(() => void load(), 15_000);
    return () => window.clearInterval(timer);
  }, [load]);

  const onRefresh = async () => {
    setRefreshing(true);
    try {
      await refreshDashboard();
      await load();
    } catch {
      await load();
    } finally {
      setRefreshing(false);
    }
  };

  const onSettingsChange = async (patch: Partial<DashboardSettings>) => {
    const next = { ...settings, ...patch };
    setSettings(next);
    try {
      const saved = await updateDashboardSettings(patch);
      setSettings(saved);
    } catch {
      await load();
    }
  };

  return (
    <DashboardView
      state={state}
      snapshot={snapshot}
      settings={settings}
      activeTab={activeTab}
      page={page}
      onPageChange={setPage}
      onTabChange={setActiveTab}
      onRefresh={onRefresh}
      onSettingsChange={onSettingsChange}
      refreshing={refreshing}
    />
  );
}

function formatPercent(value: number): string {
  return Number.isInteger(value) ? `${value}` : value.toFixed(1);
}

function formatTimestamp(value: string): string {
  const date = new Date(value);
  if (Number.isNaN(date.getTime())) return 'N/D';
  return new Intl.DateTimeFormat('pt-BR', {
    dateStyle: 'short',
    timeStyle: 'short',
  }).format(date);
}

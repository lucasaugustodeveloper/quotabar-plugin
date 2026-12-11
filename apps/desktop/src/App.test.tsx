import { renderToStaticMarkup } from 'react-dom/server';
import { describe, expect, it } from 'vitest';
import { DashboardView } from './App';
import type { DashboardSettings, Snapshot } from './contract';

const settings: DashboardSettings = {
  compact: false,
  showRemaining: false,
  visibleProviders: ['codex', 'claude', 'gemini'],
  providerOrder: ['codex', 'claude', 'gemini'],
  visibleWindows: [],
  selectedModels: [],
  refreshIntervalSeconds: 300,
};

describe('dashboard', () => {
  it('opens the reference settings layout without a side menu or sample quotas', () => {
    const markup = renderToStaticMarkup(
      <DashboardView
        state="ready"
        snapshot={{ updatedAt: null, stale: false, providers: [] }}
        settings={settings}
        activeTab="all"
      />,
    );
    expect(markup).toContain('Configurações Gerais');
    expect(markup).toContain('Provedores');
    expect(markup).not.toContain('sidebar');
    expect(markup).not.toContain('65%');
  });
  it('shows a loading state without fabricating quota data', () => {
    const markup = renderToStaticMarkup(
      <DashboardView
        state="loading"
        snapshot={null}
        settings={settings}
        activeTab="all"
      />,
    );

    expect(markup).toContain('QuotaBar');
    expect(markup).toContain('Conectando ao daemon');
    expect(markup).not.toContain('%');
  });

  it('distinguishes disconnected, partial and error connection states', () => {
    const renderState = (state: 'disconnected' | 'partial' | 'error') =>
      renderToStaticMarkup(
        <DashboardView
          state={state}
          snapshot={null}
          settings={settings}
          activeTab="all"
        />,
      );
    expect(renderState('disconnected')).toContain('Daemon desconectado');
    expect(renderState('partial')).toContain(
      'alguns provedores estão indisponíveis',
    );
    expect(renderState('error')).toContain('Não foi possível carregar');
  });

  it('renders provider cards, real windows, source and unavailable values as N/D', () => {
    const snapshot: Snapshot = {
      updatedAt: '2026-12-10T10:00:00Z',
      stale: false,
      providers: [
        {
          provider: 'codex',
          source: 'cli',
          status: 'available',
          plan: null,
          account: null,
          updatedAt: '2026-12-10T10:00:00Z',
          error: null,
          windows: [
            {
              id: 'session',
              label: 'Sessão',
              period: 'session',
              durationSeconds: 18000,
              usedPercent: 42,
              remainingPercent: 58,
              resetsAt: '2026-12-10T12:00:00Z',
              model: 'gpt-5',
              sharedQuotaId: null,
            },
          ],
        },
        {
          provider: 'gemini',
          source: 'cli',
          status: 'unavailable',
          plan: null,
          account: null,
          updatedAt: null,
          error: null,
          windows: [],
        },
      ],
    };
    const markup = renderToStaticMarkup(
      <DashboardView
        state="ready"
        snapshot={snapshot}
        settings={settings}
        activeTab="all"
      />,
    );

    expect(markup).toContain('Codex');
    expect(markup).toContain('Gemini');
    expect(markup).toContain('42%');
    expect(markup).toContain('CLI');
    expect(markup).toContain('N/D');
    expect(markup).toContain('gpt-5');
  });

  it('shows remaining percent while keeping bar length and color based on actual consumption', () => {
    const snapshot: Snapshot = {
      updatedAt: null,
      stale: false,
      providers: [
        {
          provider: 'codex',
          source: 'cli',
          status: 'available',
          plan: null,
          account: null,
          updatedAt: null,
          error: null,
          windows: [
            {
              id: 'week',
              label: 'Semana',
              period: 'weekly',
              durationSeconds: null,
              usedPercent: 80,
              remainingPercent: 20,
              resetsAt: null,
              model: null,
              sharedQuotaId: null,
            },
          ],
        },
      ],
    };
    const markup = renderToStaticMarkup(
      <DashboardView
        state="ready"
        snapshot={snapshot}
        settings={{ ...settings, showRemaining: true }}
        activeTab="all"
      />,
    );
    expect(markup).toContain('>20%<');
    expect(markup).toContain('usage-fill medium" style="width:80%');
  });

  it('filters provider cards by source tab and hides providers from shared settings', () => {
    const snapshot: Snapshot = {
      updatedAt: null,
      stale: false,
      providers: [
        {
          provider: 'codex',
          source: 'cli',
          status: 'unavailable',
          plan: null,
          account: null,
          updatedAt: null,
          error: null,
          windows: [],
        },
        {
          provider: 'claude',
          source: 'web',
          status: 'unavailable',
          plan: null,
          account: null,
          updatedAt: null,
          error: null,
          windows: [],
        },
      ],
    };

    const cliMarkup = renderToStaticMarkup(
      <DashboardView
        state="ready"
        snapshot={snapshot}
        settings={{ ...settings, visibleProviders: ['codex'] }}
        activeTab="cli"
        page="overview"
      />,
    );
    expect(cliMarkup).toContain('Codex');
    expect(cliMarkup).not.toContain('provider-icon claude');
  });

  it('marks stale cache and renders available tabs and shared configuration controls', () => {
    const snapshot: Snapshot = {
      updatedAt: '2026-12-10T09:00:00Z',
      stale: true,
      providers: [],
    };
    const markup = renderToStaticMarkup(
      <DashboardView
        state="ready"
        snapshot={snapshot}
        settings={settings}
        activeTab="all"
        page="overview"
      />,
    );
    expect(markup).toContain('Dados desatualizados');
    expect(markup).toContain('CLI');
    expect(markup.toLowerCase()).toContain('web');
    expect(markup).toContain('Geral');
    expect(markup).toContain('Atualizar agora');
    expect(markup).toContain('Mostrar restante');
  });

  it('shows a shared quota once when providers return the same confirmed identity', () => {
    const sharedWindow = {
      id: 'shared',
      label: 'Limite compartilhado',
      period: 'weekly' as const,
      durationSeconds: null,
      usedPercent: 20,
      remainingPercent: 80,
      resetsAt: null,
      model: null,
      sharedQuotaId: 'quota-1',
    };
    const snapshot: Snapshot = {
      updatedAt: null,
      stale: false,
      providers: [
        {
          provider: 'codex',
          source: 'cli',
          status: 'available',
          plan: null,
          account: null,
          updatedAt: null,
          error: null,
          windows: [sharedWindow],
        },
        {
          provider: 'claude',
          source: 'cli',
          status: 'available',
          plan: null,
          account: null,
          updatedAt: null,
          error: null,
          windows: [{ ...sharedWindow, id: 'same-limit' }],
        },
      ],
    };
    const markup = renderToStaticMarkup(
      <DashboardView
        state="ready"
        snapshot={snapshot}
        settings={settings}
        activeTab="all"
      />,
    );
    expect(markup.match(/Cota compartilhada/g)).toHaveLength(1);
  });
});

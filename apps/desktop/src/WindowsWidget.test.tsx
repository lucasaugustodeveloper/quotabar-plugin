import { renderToStaticMarkup } from 'react-dom/server';
import { describe, expect, it } from 'vitest';
import { WindowsWidgetView } from './WindowsWidget';
import type { DashboardSettings, Snapshot } from './contract';

const settings: DashboardSettings = {
  compact: true,
  showRemaining: false,
  visibleProviders: ['codex', 'claude', 'gemini'],
  providerOrder: ['codex', 'claude', 'gemini'],
  visibleWindows: [],
  selectedModels: [],
  refreshIntervalSeconds: 300,
};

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
          id: 'session', label: 'Sessão', period: 'session', durationSeconds: 18000,
          usedPercent: 42, remainingPercent: 58, resetsAt: null, model: null, sharedQuotaId: null,
        },
        {
          id: 'week', label: 'Semana', period: 'weekly', durationSeconds: null,
          usedPercent: null, remainingPercent: null, resetsAt: null, model: null, sharedQuotaId: null,
        },
      ],
    },
  ],
};

describe('Windows widget projection', () => {
  it('keeps provider identity and every real selected window visible without interaction', () => {
    const markup = renderToStaticMarkup(
      <WindowsWidgetView state="ready" snapshot={snapshot} settings={settings} />,
    );
    expect(markup).toContain('Codex');
    expect(markup).toContain('Sessão');
    expect(markup).toContain('Semana');
    expect(markup).toContain('42%');
    expect(markup).toContain('N/D');
    expect(markup).toContain('role="progressbar"');
  });

  it('projects visible-window, provider and remaining preferences', () => {
    const markup = renderToStaticMarkup(
      <WindowsWidgetView
        state="ready"
        snapshot={snapshot}
        settings={{
          ...settings,
          showRemaining: true,
          visibleProviders: ['codex'],
          visibleWindows: [{ provider: 'codex', windowId: 'week', visible: false }],
        }}
      />,
    );
    expect(markup).toContain('58% restante');
    expect(markup).toContain('Sessão');
    expect(markup).not.toContain('Semana');
  });

  it('keeps stale snapshot data visible and labels it', () => {
    const markup = renderToStaticMarkup(
      <WindowsWidgetView
        state="ready"
        snapshot={{ ...snapshot, stale: true }}
        settings={settings}
      />,
    );
    expect(markup).toContain('Dados desatualizados');
    expect(markup).toContain('42%');
  });

  it('shows disconnected state when no snapshot is available', () => {
    const markup = renderToStaticMarkup(
      <WindowsWidgetView state="disconnected" snapshot={null} settings={settings} />,
    );
    expect(markup).toContain('Daemon desconectado');
    expect(markup).not.toContain('%');
  });
});

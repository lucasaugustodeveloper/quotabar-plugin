export type Provider = 'codex' | 'claude' | 'gemini';
export type Source = 'cli' | 'web';
export type DashboardTab = 'cli' | 'web' | 'all';
export type DashboardState =
  | 'loading'
  | 'disconnected'
  | 'partial'
  | 'ready'
  | 'error';

export interface UsageWindow {
  id: string;
  label: string;
  period: 'session' | 'daily' | 'weekly' | 'monthly' | 'custom';
  durationSeconds: number | null;
  usedPercent: number | null;
  remainingPercent: number | null;
  resetsAt: string | null;
  model: string | null;
  sharedQuotaId: string | null;
}

export interface ProviderUsage {
  provider: Provider;
  source: Source;
  status: 'available' | 'unavailable' | 'authentication_required' | 'error';
  plan: string | null;
  account: string | null;
  windows: UsageWindow[];
  updatedAt: string | null;
  error: { code: string; message: string } | null;
}

export interface Snapshot {
  providers: ProviderUsage[];
  updatedAt: string | null;
  stale: boolean;
}

export interface DashboardSettings {
  compact: boolean;
  showRemaining: boolean;
  visibleProviders: Provider[];
  providerOrder: Provider[];
  visibleWindows: Array<{
    provider: Provider;
    windowId: string;
    visible: boolean;
  }>;
  selectedModels: Array<{ provider: Provider; model: string }>;
  refreshIntervalSeconds: number;
}

export const defaultSettings: DashboardSettings = {
  compact: false,
  showRemaining: false,
  visibleProviders: ['codex', 'claude', 'gemini'],
  providerOrder: ['codex', 'claude', 'gemini'],
  visibleWindows: [],
  selectedModels: [],
  refreshIntervalSeconds: 300,
};

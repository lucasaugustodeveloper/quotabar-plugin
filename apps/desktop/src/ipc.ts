import type { DashboardSettings, Snapshot } from './contract';

declare global {
  interface Window {
    __TAURI_INTERNALS__?: {
      invoke<T>(command: string, args?: Record<string, unknown>): Promise<T>;
    };
  }
}

function invokeNative<T>(
  command: string,
  args?: Record<string, unknown>,
): Promise<T> {
  const internals = window.__TAURI_INTERNALS__;
  const invoke = internals?.invoke;
  if (!invoke)
    return Promise.reject(new Error('Aplicativo Tauri indisponível'));
  return internals.invoke<T>(command, args);
}

export function requestDaemon<T>(
  method: string,
  params: Record<string, unknown> = {},
): Promise<T> {
  return invokeNative<T>('ipc_request', { method, params });
}

export async function getDashboardData(): Promise<{
  snapshot: Snapshot;
  settings: DashboardSettings;
}> {
  const [snapshot, settings] = await Promise.all([
    requestDaemon<Snapshot>('get_snapshot'),
    requestDaemon<DashboardSettings>('get_settings'),
  ]);
  return { snapshot, settings };
}

export function refreshDashboard(): Promise<{ accepted: boolean }> {
  return requestDaemon('refresh');
}

export function updateDashboardSettings(
  patch: Partial<DashboardSettings>,
): Promise<DashboardSettings> {
  return requestDaemon('update_settings', toWirePatch(patch));
}

function toWirePatch(
  patch: Partial<DashboardSettings>,
): Record<string, unknown> {
  const wire: Record<string, unknown> = {};
  if (patch.compact !== undefined) wire.compact = patch.compact;
  if (patch.showRemaining !== undefined)
    wire.showRemaining = patch.showRemaining;
  if (patch.visibleProviders !== undefined)
    wire.visibleProviders = patch.visibleProviders;
  if (patch.providerOrder !== undefined)
    wire.providerOrder = patch.providerOrder;
  if (patch.visibleWindows !== undefined)
    wire.visibleWindows = patch.visibleWindows;
  if (patch.selectedModels !== undefined)
    wire.selectedModels = patch.selectedModels;
  if (patch.refreshIntervalSeconds !== undefined) {
    wire.refreshIntervalSeconds = patch.refreshIntervalSeconds;
  }
  return wire;
}

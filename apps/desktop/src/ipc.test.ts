import { beforeEach, describe, expect, it, vi } from 'vitest';
import {
  getDashboardData,
  refreshDashboard,
  updateDashboardSettings,
} from './ipc';

const invoke = vi.fn();

describe('dashboard IPC client', () => {
  beforeEach(() => {
    vi.clearAllMocks();
    Object.defineProperty(globalThis, 'window', {
      configurable: true,
      value: { __TAURI_INTERNALS__: { invoke } },
    });
  });

  it('loads snapshot and shared settings concurrently through the native IPC bridge', async () => {
    invoke.mockImplementation(async (command: string) => {
      if (command === 'ipc_request') {
        return { providers: [], updatedAt: null, stale: false };
      }
      if (command === 'get_settings') return {};
      throw new Error(`Unexpected command: ${command}`);
    });

    await getDashboardData();

    expect(invoke).toHaveBeenCalledWith('ipc_request', {
      method: 'get_snapshot',
      params: {},
    });
    expect(invoke).toHaveBeenCalledWith('ipc_request', {
      method: 'get_settings',
      params: {},
    });
  });

  it('sends refresh and settings patches to the daemon without exposing provider credentials', async () => {
    invoke.mockResolvedValue({ accepted: true });

    await refreshDashboard();

    expect(invoke).toHaveBeenCalledWith('ipc_request', {
      method: 'refresh',
      params: {},
    });

    await updateDashboardSettings({
      showRemaining: true,
      refreshIntervalSeconds: 600,
    });
    expect(invoke).toHaveBeenLastCalledWith('ipc_request', {
      method: 'update_settings',
      params: { showRemaining: true, refreshIntervalSeconds: 600 },
    });
  });
});

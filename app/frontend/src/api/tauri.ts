declare global {
  interface Window {
    __TAURI__?: {
      core: {
        invoke: <T = unknown>(cmd: string, args?: Record<string, unknown>) => Promise<T>;
      };
    };
  }
}

export function tauriInvoke<T = unknown>(cmd: string, args: Record<string, unknown> = {}): Promise<T> {
  const fn = window.__TAURI__?.core?.invoke;
  if (!fn) {
    return Promise.reject(new Error('Tauri IPC bridge unavailable'));
  }
  return fn<T>(cmd, args);
}

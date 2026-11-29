import { computed, ref, shallowRef } from 'vue';
import { tauriInvoke } from '../api/tauri';
import { I18N, MODULES } from '../data/modules';
import type {
  AppLogEntry,
  CronJob,
  FastStatusSnapshot,
  HttpServerStatus,
  InstalledVersion,
  LanguageProject,
  LaunchOptions,
  PersistedConfig,
  SetupConfig,
  SiteHost,
  StartupGroup,
} from '../types';

export interface ToastItem {
  id: number;
  message: string;
  kind: 'info' | 'success' | 'error';
}

const config = ref<PersistedConfig | null>(null);
const versions = ref<InstalledVersion[]>([]);
const runningModules = shallowRef<string[]>([]);
const modulePids = ref<Record<string, number>>({});
const httpStatuses = ref<HttpServerStatus[]>([]);
const launchOptions = ref<LaunchOptions>({ screenshotMode: false, platform: 'linux', configPath: '' });
const toasts = ref<ToastItem[]>([]);
const scanning = shallowRef(false);

let nextToastId = 1;
let initialized = false;
let pollTimer: number | null = null;

export function useAppStore() {
  const lang = computed(() => (config.value?.setup?.lang === 'id' ? 'id' : 'en'));

  function t(key: keyof typeof I18N.en): string {
    return I18N[lang.value][key] || I18N.en[key] || key;
  }

  function showToast(message: string, kind: 'info' | 'success' | 'error' = 'info') {
    const id = nextToastId++;
    toasts.value = [...toasts.value, { id, message, kind }];
    window.setTimeout(() => {
      toasts.value = toasts.value.filter((item) => item.id !== id);
    }, 2600);
  }

  function applyTheme() {
    const mode = config.value?.setup?.theme || 'light';
    let resolved = mode;
    if (mode === 'system') {
      resolved = window.matchMedia('(prefers-color-scheme: dark)').matches ? 'dark' : 'light';
    }
    document.documentElement.classList.remove('light', 'dark');
    document.documentElement.classList.add(resolved);
  }

  function isModuleRunning(moduleFlag: string): boolean {
    if (runningModules.value.includes(moduleFlag)) return true;
    if (moduleFlag === 'httpserver') {
      return httpStatuses.value.some((s) => s.running);
    }
    return false;
  }

  function hasModuleInstalled(moduleFlag: string): boolean {
    return versions.value.some((v) => v.module === moduleFlag);
  }

  async function pollStatusFast() {
    try {
      const [snap, httpSt] = await Promise.all([
        tauriInvoke<FastStatusSnapshot>('poll_fast_status_cmd'),
        tauriInvoke<HttpServerStatus[]>('http_serve_statuses'),
      ]);
      runningModules.value = snap.runningModules;
      modulePids.value = snap.modulePids;
      httpStatuses.value = httpSt;

      // Sync running flags on cached versions without replacing references unnecessarily
      versions.value = versions.value.map((v) => {
        const pid = snap.modulePids[v.module] ?? null;
        return { ...v, running: pid !== null, pid };
      });
    } catch {
      // Ignore transient poll errors
    }
  }

  async function refreshVersions(forceRescan = false) {
    scanning.value = true;
    try {
      const list = await tauriInvoke<InstalledVersion[]>(
        forceRescan ? 'rescan_versions' : 'get_installed_versions',
        forceRescan ? {} : { forceRescan: false },
      );
      versions.value = list;
      await pollStatusFast();
    } finally {
      scanning.value = false;
    }
  }

  async function init() {
    if (initialized) return;
    initialized = true;

    const [launch, cfg] = await Promise.all([
      tauriInvoke<LaunchOptions>('get_launch_options'),
      tauriInvoke<PersistedConfig>('get_app_state'),
    ]);
    launchOptions.value = launch;
    config.value = cfg;
    applyTheme();

    // Run non-blocking background scan in normal mode; await on screenshotMode so stats populate before capture
    if (launch.screenshotMode) {
      await refreshVersions(false).catch(() => {});
    } else {
      refreshVersions(false).catch(() => {});
    }

    if (!launch.screenshotMode) {
      pollTimer = window.setInterval(() => {
        pollStatusFast();
      }, 2500);
    }
  }

  function stopPolling() {
    if (pollTimer !== null) {
      window.clearInterval(pollTimer);
      pollTimer = null;
    }
  }

  async function toggleModuleService(moduleFlag: string, start: boolean, customCommand: string | null = null) {
    try {
      const msg = start
        ? await tauriInvoke<string>('start_service', { module: moduleFlag, customCommand })
        : await tauriInvoke<string>('stop_service', { module: moduleFlag });
      showToast(msg, start ? 'success' : 'info');
      await pollStatusFast();
    } catch (e) {
      showToast(String(e), 'error');
    }
  }

  async function setModuleEnv(moduleFlag: string, binPath: string, versionDir: string, enable: boolean) {
    try {
      versions.value = await tauriInvoke<InstalledVersion[]>('set_module_env_cmd', {
        module: moduleFlag,
        binPath,
        versionDir,
        enable,
      });
      showToast(
        enable ? `Env PATH updated to ${binPath}` : `Removed ${moduleFlag} from Env PATH`,
        'success',
      );
    } catch (e) {
      showToast(String(e), 'error');
    }
  }

  async function setVersionAlias(binPath: string, aliasName: string) {
    try {
      versions.value = await tauriInvoke<InstalledVersion[]>('set_version_alias_cmd', {
        binPath,
        aliasName,
      });
      showToast(aliasName ? `Alias "${aliasName}" saved` : 'Alias cleared', 'success');
    } catch (e) {
      showToast(String(e), 'error');
    }
  }

  async function addCustomDir(moduleFlag: string, dirPath: string) {
    try {
      versions.value = await tauriInvoke<InstalledVersion[]>('add_custom_dir', {
        module: moduleFlag,
        dirPath,
      });
      config.value = await tauriInvoke<PersistedConfig>('get_app_state');
      showToast('Custom directory added and scanned', 'success');
    } catch (e) {
      showToast(String(e), 'error');
    }
  }

  async function uninstallDownloaded(versionDir: string) {
    try {
      versions.value = await tauriInvoke<InstalledVersion[]>('uninstall_downloaded_version', {
        versionDir,
      });
      showToast('Version uninstalled', 'info');
    } catch (e) {
      showToast(String(e), 'error');
    }
  }

  async function toggleDefaultStartupGroup(start: boolean) {
    const groups = config.value?.startupGroups || [];
    const def = groups.find((g) => g.isDefault) || groups[0];
    if (!def) return;
    for (const item of def.items) {
      if (start) {
        await tauriInvoke('start_service', { module: item.module, customCommand: item.command || null }).catch(() => {});
      } else {
        await tauriInvoke('stop_service', { module: item.module }).catch(() => {});
      }
    }
    await pollStatusFast();
    showToast(start ? 'Default stack started' : 'Stopped active services', 'success');
  }

  async function saveStartupGroups(groups: StartupGroup[]) {
    const updated = await tauriInvoke<StartupGroup[]>('save_startup_groups', { groups });
    if (config.value) config.value = { ...config.value, startupGroups: updated };
  }

  async function saveHosts(hosts: SiteHost[]) {
    const updated = await tauriInvoke<SiteHost[]>('save_hosts', { hosts });
    if (config.value) config.value = { ...config.value, hosts: updated };
  }

  async function saveCronJobs(jobs: CronJob[]) {
    const updated = await tauriInvoke<CronJob[]>('save_cron_jobs', { jobs });
    if (config.value) config.value = { ...config.value, cronJobs: updated };
  }

  async function saveProjects(projects: LanguageProject[]) {
    const updated = await tauriInvoke<LanguageProject[]>('save_projects', { projects });
    if (config.value) config.value = { ...config.value, projects: updated };
  }

  async function updateSetup(setup: SetupConfig) {
    const updated = await tauriInvoke<SetupConfig>('update_setup_config', { setup });
    if (config.value) config.value = { ...config.value, setup: updated };
    applyTheme();
  }

  async function reloadConfig() {
    config.value = await tauriInvoke<PersistedConfig>('get_app_state');
  }

  async function fetchLogs(): Promise<AppLogEntry[]> {
    return tauriInvoke<AppLogEntry[]>('get_app_logs');
  }

  const anyServiceRunning = computed(() =>
    MODULES.some((m) => m.isService && isModuleRunning(m.typeFlag)),
  );

  return {
    config,
    versions,
    runningModules,
    modulePids,
    httpStatuses,
    launchOptions,
    toasts,
    scanning,
    lang,
    anyServiceRunning,
    t,
    showToast,
    applyTheme,
    isModuleRunning,
    hasModuleInstalled,
    pollStatusFast,
    refreshVersions,
    init,
    stopPolling,
    toggleModuleService,
    setModuleEnv,
    setVersionAlias,
    addCustomDir,
    uninstallDownloaded,
    toggleDefaultStartupGroup,
    saveStartupGroups,
    saveHosts,
    saveCronJobs,
    saveProjects,
    updateSetup,
    reloadConfig,
    fetchLogs,
  };
}

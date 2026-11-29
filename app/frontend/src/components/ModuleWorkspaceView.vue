<script setup lang="ts">
import { computed, onUnmounted, ref, shallowRef, watch } from 'vue';
import { tauriInvoke } from '../api/tauri';
import type { ModuleMeta } from '../data/modules';
import { useAppStore } from '../composables/useAppStore';
import type { DownloadTaskStatus, InstalledVersion, LanguageProject, OnlineVersion } from '../types';
import SvgIcon from './SvgIcon.vue';

const { mod } = defineProps<{
  mod: ModuleMeta;
}>();

const store = useAppStore();

const activeTab = shallowRef<'service' | 'version' | 'projects' | 'config' | 'logs'>('service');
const onlineVersions = ref<OnlineVersion[]>([]);
const loadingOnline = shallowRef(false);
const downloadTasks = ref<Record<string, DownloadTaskStatus>>({});
const openMenuId = shallowRef<string | null>(null);
const configPreview = shallowRef('');
const serviceLogs = ref<string[]>([]);
const projectSearch = shallowRef('');

// Modals
const aliasModalRow = ref<InstalledVersion | null>(null);
const aliasInput = shallowRef('');
const customDirOpen = shallowRef(false);
const customDirInput = shallowRef('');
const projectModalOpen = shallowRef(false);
const projPath = shallowRef('');
const projVersion = shallowRef('');
const projComment = shallowRef('');

let downloadPollTimer: number | null = null;

const installedList = computed(() =>
  store.versions.value.filter((v) => v.module === mod.typeFlag),
);

const moduleProjects = computed(() => {
  const q = projectSearch.value.trim().toLowerCase();
  return (store.config.value?.projects ?? [])
    .filter((p) => p.module === mod.typeFlag)
    .filter((p) => !q || p.path.toLowerCase().includes(q) || p.comment.toLowerCase().includes(q));
});

const availableTabs = computed(() => {
  const tabs: Array<{ id: 'service' | 'version' | 'projects' | 'config' | 'logs'; label: string }> = [
    { id: 'service', label: 'Service' },
  ];
  if (mod.hasVersionManager) {
    tabs.push({ id: 'version', label: 'Version' });
  }
  if (mod.isLanguage) {
    tabs.push({ id: 'projects', label: `${mod.label} Projects` });
  }
  tabs.push({ id: 'config', label: 'Config' });
  tabs.push({ id: 'logs', label: 'Logs' });
  return tabs;
});

async function loadOnlineVersions() {
  loadingOnline.value = true;
  try {
    onlineVersions.value = await tauriInvoke<OnlineVersion[]>('fetch_online_versions', {
      module: mod.typeFlag,
    });
  } catch (e) {
    store.showToast(String(e), 'error');
  } finally {
    loadingOnline.value = false;
  }
}

async function loadConfigPreview() {
  const host = store.config.value?.hosts[0] ?? {
    id: '1',
    name: 'localhost.test',
    alias: '',
    root: '/var/www/html',
    phpVersion: '8.3',
    port: 8080,
    ssl: false,
    sslPort: 8443,
    enabled: true,
    note: '',
  };
  const serverType = mod.typeFlag === 'apache' ? 'apache' : mod.typeFlag === 'caddy' ? 'caddy' : 'nginx';
  configPreview.value = await tauriInvoke<string>('preview_vhost', { host, serverType });
}

async function loadServiceLogs() {
  serviceLogs.value = await tauriInvoke<string[]>('get_service_logs', { module: mod.typeFlag });
}

function startDownloadPolling() {
  if (downloadPollTimer !== null) return;
  downloadPollTimer = window.setInterval(async () => {
    const tasks = await tauriInvoke<DownloadTaskStatus[]>('get_download_tasks');
    const nextMap: Record<string, DownloadTaskStatus> = {};
    let anyActive = false;
    for (const task of tasks) {
      nextMap[task.key] = task;
      if (task.state === 'downloading' || task.state === 'extracting') {
        anyActive = true;
      }
    }
    downloadTasks.value = nextMap;
    if (!anyActive && downloadPollTimer !== null) {
      window.clearInterval(downloadPollTimer);
      downloadPollTimer = null;
      await Promise.all([loadOnlineVersions(), store.refreshVersions(true)]);
    }
  }, 600);
}

async function handleInstallOnline(item: OnlineVersion) {
  const key = await tauriInvoke<string>('install_online_version', {
    module: mod.typeFlag,
    version: item.version,
    url: item.url,
    filename: item.filename,
  });
  downloadTasks.value = {
    ...downloadTasks.value,
    [key]: { key, state: 'downloading', progress: 10, message: 'Downloading...' },
  };
  startDownloadPolling();
}

function openAliasModal(row: InstalledVersion) {
  openMenuId.value = null;
  aliasModalRow.value = row;
  aliasInput.value = row.alias;
}

async function submitAlias() {
  if (!aliasModalRow.value) return;
  await store.setVersionAlias(aliasModalRow.value.binPath, aliasInput.value);
  aliasModalRow.value = null;
}

async function submitCustomDir() {
  await store.addCustomDir(mod.typeFlag, customDirInput.value);
  customDirInput.value = '';
  customDirOpen.value = false;
}

async function submitProject() {
  const path = projPath.value.trim();
  if (!path) {
    store.showToast('Project folder path is required', 'error');
    return;
  }
  const existing = store.config.value?.projects ?? [];
  const next: LanguageProject = {
    id: crypto.randomUUID(),
    module: mod.typeFlag,
    path,
    version: projVersion.value || installedList.value[0]?.version || 'System',
    comment: projComment.value.trim(),
  };
  await store.saveProjects([next, ...existing]);
  projectModalOpen.value = false;
  projPath.value = '';
  projComment.value = '';
  store.showToast('Project added', 'success');
}

async function deleteProject(id: string) {
  openMenuId.value = null;
  const existing = store.config.value?.projects ?? [];
  await store.saveProjects(existing.filter((p) => p.id !== id));
}

function copyText(text: string) {
  openMenuId.value = null;
  navigator.clipboard?.writeText(text).then(
    () => store.showToast('Copied to clipboard', 'success'),
    () => store.showToast(text, 'info'),
  );
}

async function openFolder(path: string) {
  openMenuId.value = null;
  await tauriInvoke('open_folder_path', { path }).catch((e) => store.showToast(String(e), 'error'));
}

async function openTerminal(path: string) {
  openMenuId.value = null;
  await tauriInvoke('open_in_terminal', { path }).catch((e) => store.showToast(String(e), 'error'));
}

async function openVscode(path: string) {
  openMenuId.value = null;
  await tauriInvoke('open_in_vscode', { path }).catch((e) => store.showToast(String(e), 'error'));
}

watch(
  () => mod.typeFlag,
  () => {
    activeTab.value = 'service';
    openMenuId.value = null;
    onlineVersions.value = [];
  },
);

watch(
  activeTab,
  (tab) => {
    openMenuId.value = null;
    if (tab === 'version' && onlineVersions.value.length === 0) {
      loadOnlineVersions();
    } else if (tab === 'config') {
      loadConfigPreview();
    } else if (tab === 'logs') {
      loadServiceLogs();
    }
  },
  { immediate: true },
);

onUnmounted(() => {
  if (downloadPollTimer !== null) {
    window.clearInterval(downloadPollTimer);
  }
});
</script>

<template>
  <div class="main-right-panel" @click="openMenuId = null">
    <div class="segmented-tabs">
      <button
        v-for="tab in availableTabs"
        :key="tab.id"
        :class="['seg-btn', { active: activeTab === tab.id }]"
        @click="activeTab = tab.id"
      >
        {{ tab.label }}
      </button>
    </div>

    <div class="panel-body">
      <!-- SERVICE TAB (matches reference picture-4 & picture-8) -->
      <div v-if="activeTab === 'service'" class="card">
        <div class="card-header">
          <div class="header-left">
            <strong class="module-heading">{{ mod.label }}</strong>
            <button
              class="btn-icon"
              title="Add custom version folder"
              @click="customDirOpen = true"
            >
              <SvgIcon name="folder-plus" :size="17" />
            </button>
          </div>
          <div class="panel-actions">
            <button
              class="btn-icon"
              :title="store.t('refresh')"
              @click="store.refreshVersions(true)"
            >
              <SvgIcon name="refresh" :size="17" />
            </button>
          </div>
        </div>

        <table class="data-table">
          <thead>
            <tr>
              <th>Version</th>
              <th>Path</th>
              <th class="col-center">Env</th>
              <th>Alias</th>
              <th v-if="mod.isService" class="col-center">Service</th>
              <th class="col-right">Operation</th>
            </tr>
          </thead>
          <tbody>
            <tr v-for="row in installedList" :key="row.id">
              <td>
                <strong>{{ row.version }}</strong>
                <span class="badge badge-muted source-pill">{{ row.source }}</span>
              </td>
              <td class="mono path-cell" :title="row.binPath">{{ row.binPath }}</td>
              <td class="col-center">
                <button
                  type="button"
                  :class="['env-check-btn', { active: row.inEnv }]"
                  :title="row.inEnv ? 'Active in system PATH (click to unset)' : 'Click to set this version in system PATH'"
                  @click="store.setModuleEnv(mod.typeFlag, row.binPath, row.versionDir, !row.inEnv)"
                >
                  <SvgIcon name="check" :size="16" />
                </button>
              </td>
              <td>
                <button class="alias-pill" @click="openAliasModal(row)">
                  {{ row.alias || 'Set alias' }}
                </button>
              </td>
              <td v-if="mod.isService" class="col-center">
                <div class="svc-controls">
                  <button
                    class="btn-icon svc-btn"
                    :class="{ 'svc-running': row.running }"
                    :title="row.running ? 'Stop' : 'Start'"
                    @click="store.toggleModuleService(mod.typeFlag, !row.running, row.binPath)"
                  >
                    <SvgIcon :name="row.running ? 'pause' : 'play'" :size="16" />
                  </button>
                  <button
                    v-if="row.running"
                    class="btn-icon"
                    title="Restart"
                    @click="store.toggleModuleService(mod.typeFlag, true, row.binPath)"
                  >
                    <SvgIcon name="refresh" :size="15" />
                  </button>
                </div>
              </td>
              <td class="col-right op-cell">
                <button
                  class="btn-icon"
                  @click.stop="openMenuId = openMenuId === row.id ? null : row.id"
                >
                  <SvgIcon name="more" :size="16" />
                </button>
                <div v-if="openMenuId === row.id" class="op-dropdown" @click.stop>
                  <button
                    class="op-item"
                    @click="
                      openMenuId = null;
                      store.setModuleEnv(mod.typeFlag, row.binPath, row.versionDir, !row.inEnv);
                    "
                  >
                    {{ row.inEnv ? 'Unset System Env' : 'Set as System Env' }}
                  </button>
                  <button class="op-item" @click="openAliasModal(row)">Set Alias</button>
                  <button class="op-item" @click="copyText(row.binPath)">Copy Binary Path</button>
                  <button class="op-item" @click="openFolder(row.versionDir)">Open Folder</button>
                  <button class="op-item" @click="openTerminal(row.versionDir)">Open In Terminal</button>
                  <button
                    v-if="row.downloaded"
                    class="op-item danger"
                    @click="
                      openMenuId = null;
                      store.uninstallDownloaded(row.versionDir);
                    "
                  >
                    Uninstall
                  </button>
                </div>
              </td>
            </tr>
            <tr v-if="installedList.length === 0">
              <td :colspan="mod.isService ? 6 : 5" class="empty-row">
                No installed version found locally. Switch to the <strong>Version</strong> tab to download an installer, or click the folder icon above to add an existing path.
              </td>
            </tr>
          </tbody>
        </table>
      </div>

      <!-- VERSION TAB (Available installers to download) -->
      <div v-else-if="activeTab === 'version'" class="card">
        <div class="card-header">
          <div class="header-left">
            <strong class="module-heading">{{ mod.label }} · Available Installers</strong>
            <span class="badge badge-primary">{{ onlineVersions.length }} version(s)</span>
          </div>
          <button class="btn btn-sm" :disabled="loadingOnline" @click="loadOnlineVersions">
            <SvgIcon name="refresh" :size="14" />
            <span>{{ loadingOnline ? 'Loading...' : store.t('refresh') }}</span>
          </button>
        </div>

        <table class="data-table">
          <thead>
            <tr>
              <th>Version</th>
              <th>Release / Source</th>
              <th class="col-center">Downloaded</th>
              <th class="col-center">Installed</th>
              <th class="col-right">Operation</th>
            </tr>
          </thead>
          <tbody>
            <tr v-for="item in onlineVersions" :key="item.version">
              <td><strong>{{ item.version }}</strong></td>
              <td>
                <div>{{ item.name }}</div>
                <div class="mono sub-source">{{ item.source }}</div>
              </td>
              <td class="col-center">
                <span :class="['badge', item.downloaded ? 'badge-success' : 'badge-muted']">
                  {{ item.downloaded ? 'Yes' : 'No' }}
                </span>
              </td>
              <td class="col-center">
                <span :class="['badge', item.installed ? 'badge-success' : 'badge-muted']">
                  {{ item.installed ? 'Installed' : 'Not Installed' }}
                </span>
              </td>
              <td class="col-right">
                <template v-if="downloadTasks[`${mod.typeFlag}:${item.version}`]?.state === 'downloading' || downloadTasks[`${mod.typeFlag}:${item.version}`]?.state === 'extracting'">
                  <span class="badge badge-primary">
                    {{ downloadTasks[`${mod.typeFlag}:${item.version}`].message }}
                  </span>
                </template>
                <template v-else-if="item.installed">
                  <div class="panel-actions justify-end">
                    <button class="btn btn-sm" @click="openFolder(item.appDir)">Open Folder</button>
                    <button
                      class="btn btn-sm btn-danger"
                      @click="store.uninstallDownloaded(item.appDir).then(loadOnlineVersions)"
                    >
                      Uninstall
                    </button>
                  </div>
                </template>
                <template v-else>
                  <button class="btn btn-sm btn-primary" @click="handleInstallOnline(item)">
                    <SvgIcon name="download" :size="14" />
                    <span>{{ item.downloaded ? 'Install' : 'Download & Install' }}</span>
                  </button>
                </template>
              </td>
            </tr>
            <tr v-if="!loadingOnline && onlineVersions.length === 0">
              <td colspan="5" class="empty-row">
                No online installer package catalog is available for {{ mod.label }}. Use system package manager or add a custom folder in the Service tab.
              </td>
            </tr>
          </tbody>
        </table>
      </div>

      <!-- PROJECTS TAB (matches reference picture-5) -->
      <div v-else-if="activeTab === 'projects'" class="card">
        <div class="card-header">
          <div class="header-left">
            <strong class="module-heading">{{ mod.label }} Projects</strong>
            <input
              v-model="projectSearch"
              class="input search-box"
              placeholder="Search projects..."
            />
          </div>
          <button class="btn btn-primary btn-sm" @click="projectModalOpen = true">
            + Add Project
          </button>
        </div>
        <table class="data-table">
          <thead>
            <tr>
              <th>Path</th>
              <th>Version</th>
              <th>Comment</th>
              <th class="col-right">Operation</th>
            </tr>
          </thead>
          <tbody>
            <tr v-for="proj in moduleProjects" :key="proj.id">
              <td class="mono">{{ proj.path }}</td>
              <td>{{ proj.version }}</td>
              <td>{{ proj.comment || '-' }}</td>
              <td class="col-right op-cell">
                <button
                  class="btn-icon"
                  @click.stop="openMenuId = openMenuId === proj.id ? null : proj.id"
                >
                  <SvgIcon name="more" :size="16" />
                </button>
                <div v-if="openMenuId === proj.id" class="op-dropdown" @click.stop>
                  <button class="op-item" @click="copyText(proj.path)">Copy Project Folder Path</button>
                  <button class="op-item" @click="openTerminal(proj.path)">Open In Terminal</button>
                  <button class="op-item" @click="openVscode(proj.path)">Open In Visual Studio Code</button>
                  <button class="op-item" @click="openFolder(proj.path)">Open Folder</button>
                  <button class="op-item danger" @click="deleteProject(proj.id)">Delete</button>
                </div>
              </td>
            </tr>
            <tr v-if="moduleProjects.length === 0">
              <td colspan="4" class="empty-row">No {{ mod.label }} projects added yet.</td>
            </tr>
          </tbody>
        </table>
      </div>

      <!-- CONFIG TAB -->
      <div v-else-if="activeTab === 'config'" class="card">
        <div class="card-header">
          <strong>Configuration Template · {{ mod.label }}</strong>
          <button class="btn btn-sm" @click="copyText(configPreview)">Copy</button>
        </div>
        <div class="card-body">
          <pre class="code-block">{{ configPreview || 'Loading...' }}</pre>
        </div>
      </div>

      <!-- LOGS TAB -->
      <div v-else class="card">
        <div class="card-header">
          <strong>Process Output Logs · {{ mod.label }}</strong>
          <button class="btn btn-sm" @click="loadServiceLogs">{{ store.t('refresh') }}</button>
        </div>
        <div class="card-body">
          <pre class="code-block log-pre">{{
            serviceLogs.length ? serviceLogs.join('\n') : 'No captured output for this managed service yet.'
          }}</pre>
        </div>
      </div>
    </div>

    <!-- Alias Modal -->
    <div v-if="aliasModalRow" class="modal-backdrop" @click.self="aliasModalRow = null">
      <div class="modal-card modal-sm">
        <div class="modal-header">
          <span>Set Terminal Alias ({{ aliasModalRow.version }})</span>
          <button class="btn btn-sm" @click="aliasModalRow = null">✕</button>
        </div>
        <div class="modal-body">
          <div class="form-field">
            <span class="form-label">Alias command name (e.g. php83, node22)</span>
            <input v-model="aliasInput" class="input mono" placeholder="Leave empty to clear alias" />
          </div>
        </div>
        <div class="modal-footer">
          <button class="btn" @click="aliasModalRow = null">{{ store.t('cancel') }}</button>
          <button class="btn btn-primary" @click="submitAlias">{{ store.t('save') }}</button>
        </div>
      </div>
    </div>

    <!-- Custom Directory Modal -->
    <div v-if="customDirOpen" class="modal-backdrop" @click.self="customDirOpen = false">
      <div class="modal-card modal-sm">
        <div class="modal-header">
          <span>Add Custom Version Directory</span>
          <button class="btn btn-sm" @click="customDirOpen = false">✕</button>
        </div>
        <div class="modal-body">
          <div class="form-field">
            <span class="form-label">Directory Path containing binary or bin/</span>
            <input v-model="customDirInput" class="input mono" placeholder="/opt/php-8.3" />
          </div>
        </div>
        <div class="modal-footer">
          <button class="btn" @click="customDirOpen = false">{{ store.t('cancel') }}</button>
          <button class="btn btn-primary" @click="submitCustomDir">{{ store.t('save') }}</button>
        </div>
      </div>
    </div>

    <!-- Add Project Modal -->
    <div v-if="projectModalOpen" class="modal-backdrop" @click.self="projectModalOpen = false">
      <div class="modal-card modal-sm">
        <div class="modal-header">
          <span>Add {{ mod.label }} Project</span>
          <button class="btn btn-sm" @click="projectModalOpen = false">✕</button>
        </div>
        <div class="modal-body form-grid">
          <div class="form-field full">
            <span class="form-label">Project Folder Path</span>
            <input v-model="projPath" class="input mono" placeholder="/home/user/projects/my-app" />
          </div>
          <div class="form-field">
            <span class="form-label">Preferred Version</span>
            <select v-model="projVersion" class="select">
              <option value="">Default / System</option>
              <option v-for="v in installedList" :key="v.id" :value="v.version">
                {{ v.version }} ({{ v.source }})
              </option>
            </select>
          </div>
          <div class="form-field">
            <span class="form-label">Comment</span>
            <input v-model="projComment" class="input" placeholder="Optional note" />
          </div>
        </div>
        <div class="modal-footer">
          <button class="btn" @click="projectModalOpen = false">{{ store.t('cancel') }}</button>
          <button class="btn btn-primary" @click="submitProject">{{ store.t('save') }}</button>
        </div>
      </div>
    </div>
  </div>
</template>

<style scoped>
.header-left {
  display: flex;
  align-items: center;
  gap: 10px;
}

.module-heading {
  font-size: 15px;
}

.source-pill {
  margin-left: 6px;
  font-size: 10.5px;
}

.path-cell {
  max-width: 280px;
  overflow: hidden;
  text-overflow: ellipsis;
  white-space: nowrap;
  color: var(--text-muted);
}

.col-center {
  text-align: center;
}

.col-right {
  text-align: right;
}

.justify-end {
  justify-content: flex-end;
}

.env-check-btn {
  width: 28px;
  height: 28px;
  border-radius: 6px;
  border: 1px solid transparent;
  background: transparent;
  color: var(--text-faint);
  display: inline-flex;
  align-items: center;
  justify-content: center;
  cursor: pointer;
  transition: all 0.14s;
}

.env-check-btn:hover {
  border-color: var(--primary);
  color: var(--primary);
  background: var(--primary-soft);
}

.env-check-btn.active {
  color: var(--primary);
  background: var(--primary-soft);
  border-color: rgba(21, 115, 230, 0.3);
}

.alias-pill {
  border: 1px dashed var(--border-color);
  background: transparent;
  color: var(--text-muted);
  border-radius: 5px;
  padding: 2px 8px;
  font-size: 12px;
  cursor: pointer;
}

.alias-pill:hover {
  border-color: var(--primary);
  color: var(--primary);
}

.svc-controls {
  display: inline-flex;
  align-items: center;
  gap: 4px;
}

.svc-btn.svc-running {
  color: var(--flyenv-color-success);
}

.op-cell {
  position: relative;
}

.op-dropdown {
  position: absolute;
  right: 12px;
  top: 38px;
  min-width: 205px;
  background: #4b5563;
  color: #ffffff;
  border-radius: 8px;
  padding: 6px 0;
  box-shadow: 0 10px 25px rgba(0, 0, 0, 0.25);
  z-index: 40;
  text-align: left;
}

.op-item {
  width: 100%;
  text-align: left;
  background: transparent;
  border: none;
  color: #f3f4f6;
  padding: 7px 14px;
  font-size: 12.5px;
  cursor: pointer;
  display: block;
}

.op-item:hover {
  background: rgba(255, 255, 255, 0.12);
}

.op-item.danger {
  color: #fca5a5;
}

.empty-row {
  text-align: center;
  color: var(--text-muted);
  padding: 28px 16px;
}

.sub-source {
  font-size: 11px;
  color: var(--text-muted);
}

.search-box {
  width: 220px;
  padding: 5px 10px;
}

.log-pre {
  min-height: 220px;
}

.modal-sm {
  max-width: 480px;
}
</style>

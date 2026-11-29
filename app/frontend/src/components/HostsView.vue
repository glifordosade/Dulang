<script setup lang="ts">
import { computed, ref, shallowRef } from 'vue';
import { tauriInvoke } from '../api/tauri';
import { useAppStore } from '../composables/useAppStore';
import type { SiteHost } from '../types';

const store = useAppStore();

const search = shallowRef('');
const sysHostsModalOpen = shallowRef(false);
const sysHostsTab = shallowRef<'merged' | 'raw'>('merged');
const mergedHostsText = shallowRef('');
const rawHostsText = shallowRef('');

const vhostModalTitle = shallowRef('');
const vhostModalOpen = shallowRef(false);
const vhostServerType = shallowRef<'nginx' | 'apache' | 'caddy'>('nginx');
const vhostText = shallowRef('');
const vhostTargetHost = ref<SiteHost | null>(null);

const editModalOpen = shallowRef(false);
const editingHost = ref<SiteHost | null>(null);
const hName = shallowRef('');
const hAlias = shallowRef('');
const hRoot = shallowRef('/var/www/html');
const hPort = shallowRef(8080);
const hPhp = shallowRef('Static / System');
const hSsl = shallowRef(false);
const hSslPort = shallowRef(8443);

const hosts = computed(() => store.config.value?.hosts ?? []);
const filteredHosts = computed(() => {
  const q = search.value.trim().toLowerCase();
  return hosts.value.filter(
    (h) => !q || h.name.toLowerCase().includes(q) || h.root.toLowerCase().includes(q),
  );
});

async function openSysHosts() {
  const [raw, merged] = await Promise.all([
    tauriInvoke<string>('get_system_hosts'),
    tauriInvoke<string>('preview_merged_hosts').catch((e) => String(e)),
  ]);
  rawHostsText.value = raw;
  mergedHostsText.value = merged;
  sysHostsTab.value = 'merged';
  sysHostsModalOpen.value = true;
}

async function openVhost(host: SiteHost) {
  vhostTargetHost.value = host;
  vhostModalTitle.value = `VHost Config · ${host.name}`;
  vhostServerType.value = 'nginx';
  vhostText.value = await tauriInvoke<string>('preview_vhost', { host, serverType: 'nginx' });
  vhostModalOpen.value = true;
}

async function switchVhostType(tp: 'nginx' | 'apache' | 'caddy') {
  vhostServerType.value = tp;
  if (!vhostTargetHost.value) return;
  vhostText.value = await tauriInvoke<string>('preview_vhost', {
    host: vhostTargetHost.value,
    serverType: tp,
  });
}

function openHostEdit(host: SiteHost | null) {
  editingHost.value = host;
  hName.value = host?.name ?? '';
  hAlias.value = host?.alias ?? '';
  hRoot.value = host?.root ?? '/var/www/html';
  hPort.value = host?.port ?? 8080;
  hPhp.value = host?.phpVersion ?? 'Static / System';
  hSsl.value = host?.ssl ?? false;
  hSslPort.value = host?.sslPort ?? 8443;
  editModalOpen.value = true;
}

async function saveHostEdit() {
  const name = hName.value.trim();
  if (!name) {
    store.showToast('Domain name is required', 'error');
    return;
  }
  const next: SiteHost = {
    id: editingHost.value?.id ?? crypto.randomUUID(),
    name,
    alias: hAlias.value.trim(),
    root: hRoot.value.trim() || '/var/www/html',
    phpVersion: hPhp.value.trim() || 'Static / System',
    port: Number(hPort.value) || 8080,
    ssl: hSsl.value,
    sslPort: Number(hSslPort.value) || 8443,
    enabled: editingHost.value ? editingHost.value.enabled : true,
    note: editingHost.value?.note ?? '',
  };
  const list = [...hosts.value];
  const idx = list.findIndex((x) => x.id === next.id);
  if (idx >= 0) list[idx] = next;
  else list.unshift(next);
  await store.saveHosts(list);
  editModalOpen.value = false;
  store.showToast('Site saved', 'success');
}

async function removeHost(id: string) {
  await store.saveHosts(hosts.value.filter((h) => h.id !== id));
}
</script>

<template>
  <div class="main-right-panel">
    <div class="panel-header">
      <div class="panel-title-group">
        <h1 class="panel-title">Sites & Virtual Hosts</h1>
        <span class="badge badge-primary">{{ hosts.length }} site(s)</span>
      </div>
      <div class="panel-actions">
        <input v-model="search" class="input host-search" placeholder="Filter domain or path..." />
        <button class="btn" @click="openSysHosts">{{ store.t('viewSystemHosts') }}</button>
        <button class="btn btn-primary" @click="openHostEdit(null)">+ {{ store.t('addSite') }}</button>
      </div>
    </div>

    <div class="panel-body">
      <div class="card">
        <table class="data-table">
          <thead>
            <tr>
              <th>Domain</th>
              <th>Document Root</th>
              <th>Port</th>
              <th>PHP / Runtime</th>
              <th>SSL</th>
              <th>Status</th>
              <th>Actions</th>
            </tr>
          </thead>
          <tbody>
            <tr v-for="host in filteredHosts" :key="host.id">
              <td>
                <strong>{{ host.name }}</strong>
                <div v-if="host.alias" class="alias-sub">{{ host.alias }}</div>
              </td>
              <td class="mono">{{ host.root }}</td>
              <td class="mono">{{ host.port }}</td>
              <td>{{ host.phpVersion || 'Static' }}</td>
              <td>
                <span v-if="host.ssl" class="badge badge-success">HTTPS :{{ host.sslPort }}</span>
                <span v-else class="badge badge-muted">HTTP</span>
              </td>
              <td>
                <span :class="['badge', host.enabled ? 'badge-success' : 'badge-muted']">
                  {{ host.enabled ? 'Active' : 'Disabled' }}
                </span>
              </td>
              <td>
                <div class="panel-actions">
                  <button class="btn btn-sm" @click="openVhost(host)">VHost Config</button>
                  <button class="btn btn-sm" @click="openHostEdit(host)">{{ store.t('edit') }}</button>
                  <button class="btn btn-sm btn-danger" @click="removeHost(host.id)">{{ store.t('delete') }}</button>
                </div>
              </td>
            </tr>
            <tr v-if="filteredHosts.length === 0">
              <td colspan="7" class="empty-row">No sites configured</td>
            </tr>
          </tbody>
        </table>
      </div>
    </div>

    <!-- System Hosts Modal -->
    <div v-if="sysHostsModalOpen" class="modal-backdrop" @click.self="sysHostsModalOpen = false">
      <div class="modal-card">
        <div class="modal-header">
          <span>/etc/hosts</span>
          <button class="btn btn-sm" @click="sysHostsModalOpen = false">✕</button>
        </div>
        <div class="modal-body">
          <div class="segmented-tabs">
            <button
              :class="['seg-btn', { active: sysHostsTab === 'merged' }]"
              @click="sysHostsTab = 'merged'"
            >
              Managed Block Preview (#X-HOSTS-BEGIN#)
            </button>
            <button
              :class="['seg-btn', { active: sysHostsTab === 'raw' }]"
              @click="sysHostsTab = 'raw'"
            >
              Current /etc/hosts
            </button>
          </div>
          <pre class="code-block hosts-pre">{{
            sysHostsTab === 'merged' ? mergedHostsText : rawHostsText
          }}</pre>
        </div>
      </div>
    </div>

    <!-- VHost Preview Modal -->
    <div v-if="vhostModalOpen" class="modal-backdrop" @click.self="vhostModalOpen = false">
      <div class="modal-card">
        <div class="modal-header">
          <span>{{ vhostModalTitle }}</span>
          <button class="btn btn-sm" @click="vhostModalOpen = false">✕</button>
        </div>
        <div class="modal-body">
          <div class="segmented-tabs">
            <button
              v-for="tp in (['nginx', 'apache', 'caddy'] as const)"
              :key="tp"
              :class="['seg-btn', { active: vhostServerType === tp }]"
              @click="switchVhostType(tp)"
            >
              {{ tp.toUpperCase() }}
            </button>
          </div>
          <pre class="code-block hosts-pre">{{ vhostText }}</pre>
        </div>
      </div>
    </div>

    <!-- Edit Site Modal -->
    <div v-if="editModalOpen" class="modal-backdrop" @click.self="editModalOpen = false">
      <div class="modal-card">
        <div class="modal-header">
          <span>{{ editingHost ? 'Edit Site' : 'Add Site' }}</span>
          <button class="btn btn-sm" @click="editModalOpen = false">✕</button>
        </div>
        <div class="modal-body form-grid">
          <div class="form-field">
            <span class="form-label">Domain Name</span>
            <input v-model="hName" class="input" placeholder="myapp.test" />
          </div>
          <div class="form-field">
            <span class="form-label">Domain Aliases</span>
            <input v-model="hAlias" class="input" placeholder="www.myapp.test" />
          </div>
          <div class="form-field full">
            <span class="form-label">Document Root</span>
            <input v-model="hRoot" class="input mono" />
          </div>
          <div class="form-field">
            <span class="form-label">HTTP Port</span>
            <input v-model.number="hPort" type="number" class="input" />
          </div>
          <div class="form-field">
            <span class="form-label">PHP / Runtime</span>
            <input v-model="hPhp" class="input" />
          </div>
          <div class="form-field">
            <span class="form-label">Enable SSL</span>
            <select v-model="hSsl" class="select">
              <option :value="false">No</option>
              <option :value="true">Yes</option>
            </select>
          </div>
          <div class="form-field">
            <span class="form-label">SSL Port</span>
            <input v-model.number="hSslPort" type="number" class="input" />
          </div>
        </div>
        <div class="modal-footer">
          <button class="btn" @click="editModalOpen = false">{{ store.t('cancel') }}</button>
          <button class="btn btn-primary" @click="saveHostEdit">{{ store.t('save') }}</button>
        </div>
      </div>
    </div>
  </div>
</template>

<style scoped>
.host-search {
  width: 200px;
}

.alias-sub {
  font-size: 11.5px;
  color: var(--text-muted);
}

.empty-row {
  text-align: center;
  color: var(--text-muted);
  padding: 24px;
}

.hosts-pre {
  max-height: 380px;
}
</style>

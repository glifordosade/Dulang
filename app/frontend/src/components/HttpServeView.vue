<script setup lang="ts">
import { computed, shallowRef } from 'vue';
import { tauriInvoke } from '../api/tauri';
import { useAppStore } from '../composables/useAppStore';

const store = useAppStore();

const dirPath = shallowRef('');
const port = shallowRef(8080);

const dirs = computed(() => store.config.value?.httpServeDirs ?? []);
const statusMap = computed(() => {
  const m = new Map<string, { running: boolean; port: number; url: string }>();
  for (const s of store.httpStatuses.value) {
    m.set(s.id, s);
  }
  return m;
});

async function addDirectory() {
  const p = dirPath.value.trim();
  if (!p) {
    store.showToast('Enter a valid directory path', 'error');
    return;
  }
  try {
    await tauriInvoke('http_serve_add', { path: p, port: Number(port.value) || 8080 });
    await Promise.all([store.reloadConfig(), store.pollStatusFast()]);
    dirPath.value = '';
    store.showToast('HTTP server started', 'success');
  } catch (e) {
    store.showToast(String(e), 'error');
  }
}

async function toggleServer(id: string, start: boolean) {
  try {
    await tauriInvoke('http_serve_toggle', { id, start });
    await store.pollStatusFast();
  } catch (e) {
    store.showToast(String(e), 'error');
  }
}

async function removeServer(id: string) {
  await tauriInvoke('http_serve_remove', { id });
  await Promise.all([store.reloadConfig(), store.pollStatusFast()]);
}
</script>

<template>
  <div class="main-right-panel">
    <div class="panel-header">
      <div class="panel-title-group">
        <h1 class="panel-title">HTTP Static Server</h1>
        <span class="badge badge-primary">Built-in Rust Server</span>
      </div>
      <div class="panel-actions">
        <input v-model="dirPath" class="input mono path-input" placeholder="/path/to/folder" />
        <input v-model.number="port" type="number" class="input port-input" />
        <button class="btn btn-primary" @click="addDirectory">+ {{ store.t('addDir') }}</button>
      </div>
    </div>

    <div class="panel-body">
      <div class="card">
        <table class="data-table">
          <thead>
            <tr>
              <th>Directory</th>
              <th>Port</th>
              <th>URL</th>
              <th>Status</th>
              <th>Actions</th>
            </tr>
          </thead>
          <tbody>
            <tr v-for="entry in dirs" :key="entry.id">
              <td class="mono">{{ entry.path }}</td>
              <td class="mono">{{ statusMap.get(entry.id)?.port ?? entry.port }}</td>
              <td class="mono">
                <a
                  v-if="statusMap.get(entry.id)?.running"
                  :href="statusMap.get(entry.id)?.url"
                  target="_blank"
                  class="serve-link"
                >
                  {{ statusMap.get(entry.id)?.url }}
                </a>
                <span v-else>-</span>
              </td>
              <td>
                <span :class="['badge', statusMap.get(entry.id)?.running ? 'badge-success' : 'badge-muted']">
                  {{ statusMap.get(entry.id)?.running ? store.t('running') : store.t('stopped') }}
                </span>
              </td>
              <td>
                <div class="panel-actions">
                  <button
                    :class="['btn btn-sm', statusMap.get(entry.id)?.running ? 'btn-danger' : 'btn-success']"
                    @click="toggleServer(entry.id, !statusMap.get(entry.id)?.running)"
                  >
                    {{ statusMap.get(entry.id)?.running ? store.t('stop') : store.t('start') }}
                  </button>
                  <button class="btn btn-sm" @click="removeServer(entry.id)">
                    {{ store.t('delete') }}
                  </button>
                </div>
              </td>
            </tr>
            <tr v-if="dirs.length === 0">
              <td colspan="5" class="empty-row">
                Add any local directory to start an instant HTTP static file server.
              </td>
            </tr>
          </tbody>
        </table>
      </div>
    </div>
  </div>
</template>

<style scoped>
.path-input {
  width: 260px;
}

.port-input {
  width: 90px;
}

.serve-link {
  color: var(--primary);
}

.empty-row {
  text-align: center;
  color: var(--text-muted);
  padding: 24px;
}
</style>

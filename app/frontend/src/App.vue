<script setup lang="ts">
import { computed, onMounted, onUnmounted, ref, shallowRef } from 'vue';
import { tauriInvoke } from './api/tauri';
import { MODULES } from './data/modules';
import { useAppStore } from './composables/useAppStore';
import type { AppLogEntry } from './types';
import AppSidebar from './components/AppSidebar.vue';
import CronView from './components/CronView.vue';
import HostsView from './components/HostsView.vue';
import HttpServeView from './components/HttpServeView.vue';
import ModuleWorkspaceView from './components/ModuleWorkspaceView.vue';
import SettingsView from './components/SettingsView.vue';
import StartupGroupsView from './components/StartupGroupsView.vue';
import ToolsView from './components/ToolsView.vue';

const store = useAppStore();

const activeRoute = shallowRef('startup-group');
const asideExpanded = shallowRef(window.innerWidth >= 960);
const logsModalOpen = shallowRef(false);
const appLogs = ref<AppLogEntry[]>([]);

const currentModuleMeta = computed(
  () => MODULES.find((m) => m.typeFlag === activeRoute.value) ?? MODULES[0],
);

async function openLogsModal() {
  appLogs.value = await store.fetchLogs();
  logsModalOpen.value = true;
}

async function clearLogs() {
  await tauriInvoke('clear_app_logs');
  appLogs.value = [];
  store.showToast('Logs cleared', 'info');
}

function exitApp() {
  tauriInvoke('exit_app');
}

function handleResize() {
  if (window.innerWidth < 960 && asideExpanded.value) {
    asideExpanded.value = false;
  }
}

function scheduleScreenshotCapture() {
  let frames = 0;
  let captured = false;
  const finish = async () => {
    if (captured) return;
    captured = true;
    await tauriInvoke('capture_screenshot_and_exit').catch(() => {});
  };
  const tick = () => {
    frames += 1;
    if (frames >= 120) finish();
    else requestAnimationFrame(tick);
  };
  requestAnimationFrame(tick);

  const fallback = window.setInterval(() => {
    frames += 1;
    if (frames >= 120) {
      window.clearInterval(fallback);
      finish();
    }
  }, 16);
}

onMounted(async () => {
  window.addEventListener('resize', handleResize);
  await store.init();
  if (store.launchOptions.value.screenshotMode) {
    scheduleScreenshotCapture();
  }
});

onUnmounted(() => {
  window.removeEventListener('resize', handleResize);
  store.stopPolling();
});
</script>

<template>
  <div v-if="store.config.value" class="app-container">
    <AppSidebar
      :active-route="activeRoute"
      :expanded="asideExpanded"
      @navigate="activeRoute = $event"
      @toggle-expand="asideExpanded = !asideExpanded"
      @open-logs="openLogsModal"
      @exit-app="exitApp"
    />

    <StartupGroupsView v-if="activeRoute === 'startup-group'" />
    <HostsView v-else-if="activeRoute === 'hosts'" />
    <HttpServeView v-else-if="activeRoute === 'httpserver'" />
    <CronView v-else-if="activeRoute === 'cron'" />
    <ToolsView v-else-if="activeRoute === 'tools'" />
    <SettingsView v-else-if="activeRoute === 'setup'" />
    <ModuleWorkspaceView v-else :mod="currentModuleMeta" />

    <div v-if="logsModalOpen" class="modal-backdrop" @click.self="logsModalOpen = false">
      <div class="modal-card">
        <div class="modal-header">
          <span>{{ store.t('appLog') }}</span>
          <button class="btn btn-sm" @click="logsModalOpen = false">✕</button>
        </div>
        <div class="modal-body">
          <pre class="code-block app-log-pre">{{
            appLogs.map((l) => `[${l.timestamp}] [${l.level}] (${l.source}) ${l.message}`).join('\n') || 'No logs yet.'
          }}</pre>
        </div>
        <div class="modal-footer">
          <button class="btn" @click="clearLogs">{{ store.t('clear') }}</button>
        </div>
      </div>
    </div>

    <div class="toast-container">
      <div v-for="item in store.toasts.value" :key="item.id" :class="['toast', item.kind]">
        {{ item.message }}
      </div>
    </div>
  </div>
</template>

<style scoped>
.app-log-pre {
  max-height: 420px;
}
</style>

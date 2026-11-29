<script setup lang="ts">
import { computed, shallowRef } from 'vue';
import { MODULES } from '../data/modules';
import { useAppStore } from '../composables/useAppStore';

const store = useAppStore();

const activeTab = shallowRef<'base' | 'modules' | 'about'>('base');

const setup = computed(() => store.config.value?.setup);

async function updateField<K extends 'theme' | 'lang' | 'editorFontSize' | 'autoStartService'>(
  key: K,
  value: NonNullable<typeof setup.value>[K],
) {
  if (!setup.value) return;
  await store.updateSetup({ ...setup.value, [key]: value });
  store.showToast('Settings saved', 'success');
}

async function toggleModuleVisibility(typeFlag: string, visible: boolean) {
  if (!setup.value) return;
  await store.updateSetup({
    ...setup.value,
    showItem: { ...setup.value.showItem, [typeFlag]: visible },
  });
}
</script>

<template>
  <div v-if="setup" class="main-right-panel">
    <div class="panel-header">
      <div class="panel-title-group">
        <h1 class="panel-title">{{ store.t('settings') }}</h1>
        <span class="badge badge-success">{{ store.t('unlockedBadge') }}</span>
      </div>
    </div>

    <div class="segmented-tabs">
      <button
        :class="['seg-btn', { active: activeTab === 'base' }]"
        @click="activeTab = 'base'"
      >
        General
      </button>
      <button
        :class="['seg-btn', { active: activeTab === 'modules' }]"
        @click="activeTab = 'modules'"
      >
        Modules
      </button>
      <button
        :class="['seg-btn', { active: activeTab === 'about' }]"
        @click="activeTab = 'about'"
      >
        About
      </button>
    </div>

    <div class="panel-body">
      <div v-if="activeTab === 'base'" class="card">
        <div class="card-header"><strong>General Preferences</strong></div>
        <div class="card-body form-grid">
          <div class="form-field">
            <span class="form-label">Theme</span>
            <select
              :value="setup.theme"
              class="select"
              @change="updateField('theme', ($event.target as HTMLSelectElement).value as 'light' | 'dark' | 'system')"
            >
              <option value="light">Light</option>
              <option value="dark">Dark</option>
              <option value="system">Follow System</option>
            </select>
          </div>
          <div class="form-field">
            <span class="form-label">Language</span>
            <select
              :value="setup.lang"
              class="select"
              @change="updateField('lang', ($event.target as HTMLSelectElement).value as 'en' | 'id')"
            >
              <option value="en">English</option>
              <option value="id">Bahasa Indonesia</option>
            </select>
          </div>
          <div class="form-field">
            <span class="form-label">Code Font Size (px)</span>
            <input
              :value="setup.editorFontSize"
              type="number"
              min="11"
              max="22"
              class="input"
              @change="updateField('editorFontSize', Number(($event.target as HTMLInputElement).value) || 14)"
            />
          </div>
          <div class="form-field">
            <span class="form-label">Auto Start Default Stack on Launch</span>
            <select
              :value="String(setup.autoStartService)"
              class="select"
              @change="updateField('autoStartService', ($event.target as HTMLSelectElement).value === 'true')"
            >
              <option value="false">Disabled</option>
              <option value="true">Enabled</option>
            </select>
          </div>
          <div class="form-field full">
            <span class="form-label">Configuration File Path</span>
            <input class="input mono" readonly :value="store.launchOptions.value.configPath" />
          </div>
        </div>
      </div>

      <div v-else-if="activeTab === 'modules'" class="card">
        <div class="card-header">
          <strong>Sidebar Module Visibility</strong>
          <span class="panel-subtitle">Choose which services appear in the navigation bar</span>
        </div>
        <div class="card-body mod-grid">
          <label v-for="mod in MODULES" :key="mod.typeFlag" class="mod-toggle">
            <span>{{ mod.label }}</span>
            <input
              type="checkbox"
              :checked="setup.showItem[mod.typeFlag] !== false"
              @change="toggleModuleVisibility(mod.typeFlag, ($event.target as HTMLInputElement).checked)"
            />
          </label>
        </div>
      </div>

      <div v-else class="card">
        <div class="card-header">
          <strong>MyEnv · Vue 3 + Tauri + Rust Edition</strong>
          <span class="badge badge-success">Open · No License Key</span>
        </div>
        <div class="card-body about-body">
          <p class="about-p">
            Native local full-stack development environment manager built with
            <strong>Vue 3, TypeScript, Tauri v2 & Rust</strong>.
          </p>
          <p class="about-p muted">
            All features—including installer downloads in the Version tab, one-click Env PATH
            activation in the Service tab, Startup Groups, Virtual Hosts, Built-in HTTP Static
            Server, Cron Jobs, and Developer Utilities—are completely unlocked with zero license keys
            or trial limits.
          </p>
        </div>
      </div>
    </div>
  </div>
</template>

<style scoped>
.mod-grid {
  display: grid;
  grid-template-columns: repeat(auto-fill, minmax(200px, 1fr));
  gap: 10px;
}

.mod-toggle {
  display: flex;
  align-items: center;
  justify-content: space-between;
  padding: 8px 10px;
  border: 1px solid var(--border-light);
  border-radius: 8px;
  background: var(--surface-muted);
  cursor: pointer;
}

.about-body {
  display: flex;
  flex-direction: column;
  gap: 10px;
}

.about-p {
  margin: 0;
}

.about-p.muted {
  color: var(--text-muted);
}
</style>

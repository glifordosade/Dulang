<script setup lang="ts">
import { computed, ref, shallowRef } from 'vue';
import { MODULES } from '../data/modules';
import { useAppStore } from '../composables/useAppStore';
import type { StartupGroup } from '../types';

const store = useAppStore();

const modalOpen = shallowRef(false);
const editingGroup = ref<StartupGroup | null>(null);
const formName = shallowRef('');
const formDesc = shallowRef('');
const formColor = shallowRef('#1573e6');
const formSelectedMods = ref<string[]>([]);

const serviceModules = computed(() => MODULES.filter((m) => m.isService));
const groups = computed(() => store.config.value?.startupGroups ?? []);
const runningCount = computed(
  () =>
    store.runningModules.value.length +
    store.httpStatuses.value.filter((s) => s.running).length,
);

function openModal(group: StartupGroup | null) {
  editingGroup.value = group;
  formName.value = group?.name ?? '';
  formDesc.value = group?.description ?? '';
  formColor.value = group?.color ?? '#1573e6';
  formSelectedMods.value = group ? group.items.map((i) => i.module) : [];
  modalOpen.value = true;
}

function toggleFormModule(flag: string) {
  if (formSelectedMods.value.includes(flag)) {
    formSelectedMods.value = formSelectedMods.value.filter((x) => x !== flag);
  } else {
    formSelectedMods.value = [...formSelectedMods.value, flag];
  }
}

async function saveGroupModal() {
  const name = formName.value.trim();
  if (!name) {
    store.showToast('Group name is required', 'error');
    return;
  }
  const items = formSelectedMods.value.map((flag) => {
    const mod = serviceModules.value.find((m) => m.typeFlag === flag);
    const bin = store.versions.value.find((v) => v.module === flag);
    return {
      id: crypto.randomUUID(),
      module: flag,
      label: mod?.label ?? flag,
      path: bin?.binPath ?? flag,
      command: flag,
    };
  });

  const next: StartupGroup = {
    id: editingGroup.value?.id ?? crypto.randomUUID(),
    name,
    description: formDesc.value.trim(),
    color: formColor.value,
    isDefault: editingGroup.value?.isDefault ?? groups.value.length === 0,
    items,
  };

  const list = [...groups.value];
  const idx = list.findIndex((g) => g.id === next.id);
  if (idx >= 0) list[idx] = next;
  else list.push(next);

  await store.saveStartupGroups(list);
  modalOpen.value = false;
  store.showToast('Startup group saved', 'success');
}

async function toggleGroup(group: StartupGroup) {
  const isRunning = group.items.some((m) => store.isModuleRunning(m.module));
  for (const member of group.items) {
    await store.toggleModuleService(member.module, !isRunning, member.command || null);
  }
}

async function setDefaultGroup(group: StartupGroup) {
  const updated = groups.value.map((g) => ({ ...g, isDefault: g.id === group.id }));
  await store.saveStartupGroups(updated);
}

async function deleteGroup(group: StartupGroup) {
  await store.saveStartupGroups(groups.value.filter((g) => g.id !== group.id));
}
</script>

<template>
  <div class="main-right-panel">
    <div class="panel-header">
      <div class="panel-title-group">
        <h1 class="panel-title">Startup Groups</h1>
        <span class="badge badge-success">{{ store.t('unlockedBadge') }}</span>
      </div>
      <div class="panel-actions">
        <button class="btn" @click="store.toggleDefaultStartupGroup(false)">
          {{ store.t('stopAll') }}
        </button>
        <button class="btn btn-success" @click="store.toggleDefaultStartupGroup(true)">
          {{ store.t('startAll') }}
        </button>
        <button class="btn btn-primary" @click="openModal(null)">
          + {{ store.t('newGroup') }}
        </button>
      </div>
    </div>

    <div class="panel-body">
      <div class="summary-strip">
        <div class="summary-stat">
          <div class="summary-stat-label">Installed Versions</div>
          <div class="summary-stat-val">{{ store.versions.value.length }}</div>
        </div>
        <div class="summary-stat">
          <div class="summary-stat-label">Running Services</div>
          <div class="summary-stat-val running-val">{{ runningCount }}</div>
        </div>
        <div class="summary-stat">
          <div class="summary-stat-label">Local Sites</div>
          <div class="summary-stat-val">{{ store.config.value?.hosts.length ?? 0 }}</div>
        </div>
        <div class="summary-stat">
          <div class="summary-stat-label">Cron Jobs</div>
          <div class="summary-stat-val">{{ store.config.value?.cronJobs.length ?? 0 }}</div>
        </div>
      </div>

      <div class="grid-cards">
        <div v-for="group in groups" :key="group.id" class="card">
          <div class="card-header">
            <div class="group-meta">
              <div class="group-title-row">
                <span class="group-dot" :style="{ backgroundColor: group.color || '#1573e6' }" />
                <strong>{{ group.name }}</strong>
                <span v-if="group.isDefault" class="badge badge-primary">
                  {{ store.t('setDefault') }}
                </span>
              </div>
              <div class="panel-subtitle">{{ group.description }}</div>
            </div>
            <button
              type="button"
              :class="['mini-switch', { on: group.items.some((m) => store.isModuleRunning(m.module)) }]"
              @click="toggleGroup(group)"
            />
          </div>

          <div class="card-body group-members-body">
            <template v-if="group.items.length">
              <div v-for="member in group.items" :key="member.id" class="member-row">
                <div class="member-left">
                  <span :class="['status-dot', { run: store.isModuleRunning(member.module) }]" />
                  <div class="member-text">
                    <div class="member-label">{{ member.label }}</div>
                    <div class="mono member-cmd">{{ member.command || member.path }}</div>
                  </div>
                </div>
                <button
                  type="button"
                  :class="['mini-switch', { on: store.isModuleRunning(member.module) }]"
                  @click="
                    store.toggleModuleService(
                      member.module,
                      !store.isModuleRunning(member.module),
                      member.command || null,
                    )
                  "
                />
              </div>
            </template>
            <div v-else class="empty-note">
              No services in this group yet. Click Edit to add members.
            </div>
          </div>

          <div class="card-footer">
            <button
              class="btn btn-sm"
              :disabled="group.isDefault"
              @click="setDefaultGroup(group)"
            >
              {{ group.isDefault ? store.t('setDefault') : store.t('makeDefault') }}
            </button>
            <div class="panel-actions">
              <button class="btn btn-sm" @click="openModal(group)">{{ store.t('edit') }}</button>
              <button class="btn btn-sm btn-danger" @click="deleteGroup(group)">
                {{ store.t('delete') }}
              </button>
            </div>
          </div>
        </div>
      </div>
    </div>

    <div v-if="modalOpen" class="modal-backdrop" @click.self="modalOpen = false">
      <div class="modal-card">
        <div class="modal-header">
          <span>{{ editingGroup ? 'Edit Startup Group' : 'New Startup Group' }}</span>
          <button class="btn btn-sm" @click="modalOpen = false">✕</button>
        </div>
        <div class="modal-body form-grid">
          <div class="form-field">
            <span class="form-label">Group Name</span>
            <input v-model="formName" class="input" placeholder="Web Stack" />
          </div>
          <div class="form-field">
            <span class="form-label">Color</span>
            <input v-model="formColor" type="color" class="input color-input" />
          </div>
          <div class="form-field full">
            <span class="form-label">Description</span>
            <input v-model="formDesc" class="input" placeholder="Services to launch together" />
          </div>
          <div class="form-field full">
            <span class="form-label">Included Services</span>
            <div class="checkbox-grid">
              <label
                v-for="mod in serviceModules"
                :key="mod.typeFlag"
                class="checkbox-item"
              >
                <input
                  type="checkbox"
                  :checked="formSelectedMods.includes(mod.typeFlag)"
                  @change="toggleFormModule(mod.typeFlag)"
                />
                <span>{{ mod.label }}</span>
              </label>
            </div>
          </div>
        </div>
        <div class="modal-footer">
          <button class="btn" @click="modalOpen = false">{{ store.t('cancel') }}</button>
          <button class="btn btn-primary" @click="saveGroupModal">{{ store.t('save') }}</button>
        </div>
      </div>
    </div>
  </div>
</template>

<style scoped>
.summary-strip {
  display: grid;
  grid-template-columns: repeat(4, minmax(0, 1fr));
  gap: 10px;
  margin-bottom: 14px;
}

.summary-stat {
  background: var(--surface-bg);
  border: 1px solid var(--border-color);
  border-radius: 10px;
  padding: 10px 14px;
  box-shadow: var(--shadow-sm);
}

.summary-stat-label {
  font-size: 11.5px;
  color: var(--text-muted);
  font-weight: 600;
}

.summary-stat-val {
  font-size: 20px;
  font-weight: 700;
  margin-top: 2px;
}

.running-val {
  color: var(--flyenv-color-success);
}

.grid-cards {
  display: grid;
  grid-template-columns: repeat(auto-fill, minmax(340px, 1fr));
  gap: 14px;
}

.group-meta {
  min-width: 0;
}

.group-title-row {
  display: flex;
  align-items: center;
  gap: 8px;
}

.group-dot {
  width: 11px;
  height: 11px;
  border-radius: 50%;
  display: inline-block;
}

.group-members-body {
  min-height: 140px;
}

.member-row {
  display: flex;
  align-items: center;
  justify-content: space-between;
  gap: 10px;
  padding: 8px 10px;
  border-radius: 7px;
  background: var(--surface-muted);
  border: 1px solid var(--border-light);
}

.member-row + .member-row {
  margin-top: 8px;
}

.member-left {
  min-width: 0;
  display: flex;
  align-items: center;
  gap: 8px;
}

.member-text {
  min-width: 0;
}

.member-label {
  font-weight: 600;
  font-size: 13px;
}

.member-cmd {
  font-size: 11.5px;
  color: var(--text-muted);
  overflow: hidden;
  text-overflow: ellipsis;
  white-space: nowrap;
}

.status-dot {
  width: 8px;
  height: 8px;
  border-radius: 50%;
  display: inline-block;
  background: var(--text-faint);
  flex-shrink: 0;
}

.status-dot.run {
  background: var(--flyenv-color-success);
  box-shadow: 0 0 0 3px rgba(1, 204, 116, 0.2);
}

.empty-note {
  color: var(--text-muted);
  font-size: 13px;
}

.color-input {
  height: 36px;
  padding: 2px;
}

.checkbox-grid {
  display: grid;
  grid-template-columns: repeat(3, minmax(0, 1fr));
  gap: 8px;
  max-height: 200px;
  overflow: auto;
  padding: 8px;
  border: 1px solid var(--border-color);
  border-radius: 8px;
}

.checkbox-item {
  display: flex;
  align-items: center;
  gap: 6px;
  font-size: 12.5px;
  cursor: pointer;
}
</style>

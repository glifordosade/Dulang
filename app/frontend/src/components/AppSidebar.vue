<script setup lang="ts">
import { computed } from 'vue';
import { MODULE_CATEGORIES, MODULES } from '../data/modules';
import { useAppStore } from '../composables/useAppStore';
import SvgIcon from './SvgIcon.vue';

const { activeRoute, expanded } = defineProps<{
  activeRoute: string;
  expanded: boolean;
}>();

const emit = defineEmits<{
  navigate: [route: string];
  toggleExpand: [];
  openLogs: [];
  exitApp: [];
}>();

const store = useAppStore();

const groupedModules = computed(() => {
  const showMap = store.config.value?.setup?.showItem ?? {};
  const lang = store.lang.value;
  return MODULE_CATEGORIES.map((cat) => ({
    id: cat.id,
    label: lang === 'id' ? cat.idText : cat.en,
    items: MODULES.filter((m) => m.moduleType === cat.id && showMap[m.typeFlag] !== false),
  })).filter((g) => g.items.length > 0);
});
</script>

<template>
  <aside :class="['aside', expanded ? 'expanded' : 'fold']">
    <div class="aside-inner">
      <ul class="top-tool">
        <li class="tool-icon-btn" :title="store.t('exitApp')" @click="emit('exitApp')">
          <SvgIcon name="exit" :size="17" />
        </li>
        <li class="tool-icon-btn" :title="store.t('appLog')" @click="emit('openLogs')">
          <SvgIcon name="log" :size="17" />
        </li>
        <li
          :class="['tool-icon-btn', { 'power-on': store.anyServiceRunning.value }]"
          :title="store.anyServiceRunning.value ? store.t('stopAll') : store.t('startAll')"
          @click="store.toggleDefaultStartupGroup(!store.anyServiceRunning.value)"
        >
          <SvgIcon name="power" :size="20" />
        </li>
        <li class="tool-icon-btn" title="Toggle Sidebar" @click="emit('toggleExpand')">
          <SvgIcon :name="expanded ? 'fold' : 'expand'" :size="19" />
        </li>
      </ul>

      <div class="menu-scroll">
        <ul class="top-menu">
          <template v-for="(group, idx) in groupedModules" :key="group.id">
            <div class="module-type" :style="idx === 0 ? { marginTop: '4px' } : undefined">
              <span>{{ group.label }}</span>
              <span class="module-type-line" />
            </div>

            <li
              v-for="mod in group.items"
              :key="mod.typeFlag"
              :class="['menu-item', { active: activeRoute === mod.typeFlag }]"
              :title="store.lang.value === 'id' && mod.labelId ? mod.labelId : mod.label"
              @click="emit('navigate', mod.typeFlag)"
            >
              <div class="menu-item-left">
                <div :class="['icon-block', { run: store.isModuleRunning(mod.typeFlag) }]">
                  <SvgIcon :name="mod.icon" :size="18" />
                </div>
                <span class="menu-title">
                  {{ store.lang.value === 'id' && mod.labelId ? mod.labelId : mod.label }}
                </span>
              </div>

              <button
                v-if="mod.isService"
                type="button"
                :class="['mini-switch', { on: store.isModuleRunning(mod.typeFlag) }]"
                :disabled="!store.hasModuleInstalled(mod.typeFlag) && !store.isModuleRunning(mod.typeFlag)"
                :title="store.isModuleRunning(mod.typeFlag) ? store.t('stop') : store.t('start')"
                @click.stop="store.toggleModuleService(mod.typeFlag, !store.isModuleRunning(mod.typeFlag))"
              />
            </li>
          </template>
        </ul>
      </div>

      <ul class="setup-menu">
        <li
          :class="['menu-item', { active: activeRoute === 'setup' }]"
          @click="emit('navigate', 'setup')"
        >
          <div class="menu-item-left">
            <div class="icon-block">
              <SvgIcon name="settings" :size="19" />
            </div>
            <span class="menu-title">{{ store.t('settings') }}</span>
          </div>
        </li>
      </ul>
    </div>
  </aside>
</template>

<style scoped>
.aside {
  width: 280px;
  flex-shrink: 0;
  height: 100%;
  background: var(--sidebar-bg);
  border-right: 1px solid var(--border-color);
  display: flex;
  flex-direction: column;
  transition: width 0.2s ease;
  user-select: none;
}

.aside.fold {
  width: 48px;
}

.aside-inner {
  display: flex;
  flex-direction: column;
  height: 100%;
  overflow: hidden;
}

.top-tool {
  display: flex;
  align-items: center;
  justify-content: space-around;
  padding: 14px 12px 12px;
  margin: 0;
  list-style: none;
  border-bottom: 1px solid var(--border-light);
  flex-shrink: 0;
}

.aside.fold .top-tool {
  flex-direction: column;
  gap: 10px;
  padding: 14px 0 10px;
}

.tool-icon-btn {
  width: 30px;
  height: 30px;
  display: inline-flex;
  align-items: center;
  justify-content: center;
  border-radius: 6px;
  cursor: pointer;
  color: var(--text-muted);
  transition: color 0.14s, background 0.14s;
}

.tool-icon-btn:hover {
  color: var(--tool-hover);
  background: var(--surface-hover);
}

.tool-icon-btn.power-on {
  color: var(--flyenv-color-success);
}

.menu-scroll {
  flex: 1;
  overflow-y: auto;
  overflow-x: hidden;
  padding: 4px 0 8px;
}

.menu-scroll::-webkit-scrollbar {
  width: 5px;
}

.menu-scroll::-webkit-scrollbar-thumb {
  background: var(--border-color);
  border-radius: 99px;
}

.aside.fold .menu-scroll::-webkit-scrollbar {
  display: none;
}

.top-menu {
  list-style: none;
  margin: 0;
  padding: 0 12px;
}

.aside.fold .top-menu {
  padding: 0;
}

.module-type {
  display: flex;
  align-items: center;
  gap: 10px;
  padding: 10px 4px 6px;
  font-size: 12px;
  font-weight: 600;
  color: var(--text-muted);
}

.module-type-line {
  flex: 1;
  height: 1px;
  background: var(--sidebar-divider);
}

.aside.fold .module-type {
  display: none;
}

.menu-item {
  display: flex;
  align-items: center;
  justify-content: space-between;
  padding: 7px 12px;
  margin-bottom: 2px;
  border-radius: 6px;
  cursor: pointer;
  color: var(--text-primary);
  min-height: 38px;
  transition: background 0.14s, color 0.14s;
}

.menu-item:hover {
  background: var(--surface-hover);
}

.menu-item.active {
  background: var(--primary-soft);
  color: var(--primary);
  font-weight: 600;
}

html.dark .menu-item.active {
  color: #ffffff;
}

.aside.fold .menu-item {
  padding: 6px 0;
  border-radius: 0;
  justify-content: center;
}

.menu-item-left {
  display: flex;
  align-items: center;
  gap: 10px;
  min-width: 0;
  flex: 1;
}

.aside.fold .menu-item-left {
  justify-content: center;
}

.icon-block {
  width: 26px;
  height: 26px;
  display: inline-flex;
  align-items: center;
  justify-content: center;
  flex-shrink: 0;
  border-radius: 6px;
  color: var(--text-muted);
}

.menu-item.active .icon-block {
  color: var(--primary);
}

html.dark .menu-item.active .icon-block {
  color: #ffffff;
}

.icon-block.run {
  color: var(--flyenv-color-success) !important;
}

.menu-title {
  white-space: nowrap;
  overflow: hidden;
  text-overflow: ellipsis;
  font-size: 13.5px;
}

.aside.fold .menu-title,
.aside.fold .mini-switch {
  display: none;
}

.setup-menu {
  list-style: none;
  margin: 0;
  padding: 8px 12px 10px;
  border-top: 1px solid var(--sidebar-divider);
  flex-shrink: 0;
}

.aside.fold .setup-menu {
  padding: 6px 0;
}
</style>

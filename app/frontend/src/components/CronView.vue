<script setup lang="ts">
import { computed, ref, shallowRef, watch } from 'vue';
import { tauriInvoke } from '../api/tauri';
import { useAppStore } from '../composables/useAppStore';
import type { CronJob, CronValidation } from '../types';

const store = useAppStore();

const modalOpen = shallowRef(false);
const editingJob = ref<CronJob | null>(null);
const cName = shallowRef('');
const cSched = shallowRef('*/15 * * * *');
const cCmd = shallowRef('echo ok');
const cDesc = shallowRef('');
const previewText = shallowRef('');

const jobs = computed(() => store.config.value?.cronJobs ?? []);

function openModal(job: CronJob | null) {
  editingJob.value = job;
  cName.value = job?.name ?? '';
  cSched.value = job?.schedule ?? '*/15 * * * *';
  cCmd.value = job?.command ?? 'echo ok';
  cDesc.value = job?.description ?? '';
  modalOpen.value = true;
}

watch(
  [modalOpen, cSched],
  async ([open, expr]) => {
    if (!open) return;
    const val = await tauriInvoke<CronValidation>('validate_cron', { expression: expr });
    previewText.value = val.valid
      ? `${val.summary}\nNext: ${val.nextRuns.slice(0, 3).join(' | ')}`
      : `Invalid: ${val.summary}`;
  },
  { immediate: true },
);

async function saveJob() {
  const name = cName.value.trim();
  const command = cCmd.value.trim();
  if (!name || !command) {
    store.showToast('Name and command are required', 'error');
    return;
  }
  const next: CronJob = {
    id: editingJob.value?.id ?? crypto.randomUUID(),
    name,
    schedule: cSched.value.trim() || '* * * * *',
    command,
    description: cDesc.value.trim(),
    enabled: editingJob.value ? editingJob.value.enabled : true,
    lastRun: editingJob.value?.lastRun ?? null,
    lastStatus: editingJob.value?.lastStatus ?? null,
    lastOutput: editingJob.value?.lastOutput ?? null,
  };
  const list = [...jobs.value];
  const idx = list.findIndex((x) => x.id === next.id);
  if (idx >= 0) list[idx] = next;
  else list.unshift(next);
  await store.saveCronJobs(list);
  modalOpen.value = false;
  store.showToast('Cron job saved', 'success');
}

async function runNow(jobId: string) {
  try {
    const updated = await tauriInvoke<CronJob>('run_cron_job_now', { jobId });
    await store.reloadConfig();
    store.showToast(`Executed: ${updated.lastOutput || updated.lastStatus}`, 'success');
  } catch (e) {
    store.showToast(String(e), 'error');
  }
}

async function deleteJob(id: string) {
  await store.saveCronJobs(jobs.value.filter((j) => j.id !== id));
}
</script>

<template>
  <div class="main-right-panel">
    <div class="panel-header">
      <div class="panel-title-group">
        <h1 class="panel-title">Cron Jobs</h1>
        <span class="badge badge-primary">{{ jobs.length }} job(s)</span>
      </div>
      <div class="panel-actions">
        <button class="btn btn-primary" @click="openModal(null)">+ {{ store.t('addCron') }}</button>
      </div>
    </div>

    <div class="panel-body">
      <div class="card">
        <table class="data-table">
          <thead>
            <tr>
              <th>Name</th>
              <th>Schedule</th>
              <th>Command</th>
              <th>Last Run</th>
              <th>Status</th>
              <th>Actions</th>
            </tr>
          </thead>
          <tbody>
            <tr v-for="job in jobs" :key="job.id">
              <td>
                <strong>{{ job.name }}</strong>
                <div class="job-desc">{{ job.description }}</div>
              </td>
              <td class="mono">{{ job.schedule }}</td>
              <td class="mono">{{ job.command }}</td>
              <td class="mono">{{ job.lastRun || 'Never' }}</td>
              <td>
                <span
                  v-if="job.lastStatus"
                  :class="['badge', job.lastStatus === 'Success' ? 'badge-success' : 'badge-danger']"
                >
                  {{ job.lastStatus }}
                </span>
                <span v-else class="badge badge-muted">Pending</span>
              </td>
              <td>
                <div class="panel-actions">
                  <button class="btn btn-sm btn-success" @click="runNow(job.id)">
                    {{ store.t('runNow') }}
                  </button>
                  <button class="btn btn-sm" @click="openModal(job)">{{ store.t('edit') }}</button>
                  <button class="btn btn-sm btn-danger" @click="deleteJob(job.id)">
                    {{ store.t('delete') }}
                  </button>
                </div>
              </td>
            </tr>
            <tr v-if="jobs.length === 0">
              <td colspan="6" class="empty-row">No cron jobs configured</td>
            </tr>
          </tbody>
        </table>
      </div>
    </div>

    <div v-if="modalOpen" class="modal-backdrop" @click.self="modalOpen = false">
      <div class="modal-card">
        <div class="modal-header">
          <span>{{ editingJob ? 'Edit Cron Job' : 'Add Cron Job' }}</span>
          <button class="btn btn-sm" @click="modalOpen = false">✕</button>
        </div>
        <div class="modal-body form-grid">
          <div class="form-field">
            <span class="form-label">Job Name</span>
            <input v-model="cName" class="input" placeholder="Daily Backup" />
          </div>
          <div class="form-field">
            <span class="form-label">Schedule (Cron)</span>
            <input v-model="cSched" class="input mono" />
          </div>
          <div class="form-field full">
            <span class="form-label">Command</span>
            <input v-model="cCmd" class="input mono" />
          </div>
          <div class="form-field full">
            <span class="form-label">Description</span>
            <input v-model="cDesc" class="input" />
          </div>
          <div class="form-field full">
            <span class="form-label">Live Schedule Preview</span>
            <pre class="code-block">{{ previewText }}</pre>
          </div>
        </div>
        <div class="modal-footer">
          <button class="btn" @click="modalOpen = false">{{ store.t('cancel') }}</button>
          <button class="btn btn-primary" @click="saveJob">{{ store.t('save') }}</button>
        </div>
      </div>
    </div>
  </div>
</template>

<style scoped>
.job-desc {
  font-size: 11.5px;
  color: var(--text-muted);
}

.empty-row {
  text-align: center;
  color: var(--text-muted);
  padding: 24px;
}
</style>

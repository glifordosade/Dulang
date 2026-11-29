<script setup lang="ts">
import { computed, ref, shallowRef, watch } from 'vue';
import { tauriInvoke } from '../api/tauri';
import { useAppStore } from '../composables/useAppStore';
import type { CronValidation, HashOutput, ListeningPortInfo } from '../types';
import SvgIcon from './SvgIcon.vue';

interface ToolDef {
  id: string;
  type: string;
  title: string;
  desc: string;
  icon: string;
}

const TOOL_CATALOG: ToolDef[] = [
  { id: 'json-parse', type: 'Development', title: 'JSON Parse', desc: 'Pretty-print, minify, and validate JSON', icon: 'code' },
  { id: 'port-kill', type: 'Development', title: 'Port Kill', desc: 'Inspect listening ports and terminate PIDs', icon: 'bolt' },
  { id: 'file-info', type: 'Development', title: 'File Info', desc: 'Inspect size, permissions, MD5 & SHA-256', icon: 'folder-globe' },
  { id: 'chmod-calc', type: 'Development', title: 'Chmod Calculator', desc: 'Unix permission bits to octal & symbolic', icon: 'wrench' },
  { id: 'cron-parser', type: 'Development', title: 'Cron Parser', desc: 'Validate 5-field cron & preview next runs', icon: 'clock' },
  { id: 'regex-tester', type: 'Development', title: 'Regex Tester', desc: 'Live regular expression match tester', icon: 'search' },
  { id: 'token-gen', type: 'Crypto', title: 'Token Generator', desc: 'Generate UUID v4 and secure random tokens', icon: 'sparkles' },
  { id: 'hash-gen', type: 'Crypto', title: 'Hash String', desc: 'Compute MD5, SHA-256, and SHA-512', icon: 'shield' },
  { id: 'base64-string', type: 'Converter', title: 'Base64 String', desc: 'Encode and decode UTF-8 Base64 strings', icon: 'code' },
  { id: 'timestamp-conv', type: 'Converter', title: 'Timestamp Conversion', desc: 'Convert Unix epoch seconds & ISO dates', icon: 'clock' },
  { id: 'url-html', type: 'Converter', title: 'URL & HTML Escape', desc: 'Encode/decode URLs and HTML entities', icon: 'globe' },
  { id: 'diff-compare', type: 'Text', title: 'Diff Compare', desc: 'Line-by-line comparison between snippets', icon: 'layers' },
];

const CATEGORIES = ['Development', 'Crypto', 'Converter', 'Text'];

const store = useAppStore();

const activeToolId = shallowRef<string | null>(null);
const search = shallowRef('');

// Tool workspace states
const jsonIn = shallowRef('{"app":"MyEnv","services":["nginx","php","redis"],"licenseRequired":false}');
const jsonOut = shallowRef('');
const b64In = shallowRef('Hello MyEnv');
const b64Out = shallowRef('');
const hashIn = shallowRef('');
const hashOut = ref<HashOutput>({ md5: '', sha256: '', sha512: '' });
const uuidCount = shallowRef(5);
const tokenLen = shallowRef(32);
const uuidsOut = shallowRef('');
const tokenOut = shallowRef('');
const portFilter = shallowRef('');
const portsList = ref<ListeningPortInfo[]>([]);
const chmodBits = ref([true, true, true, true, false, true, true, false, true]);
const cronIn = shallowRef('*/15 * * * *');
const cronOut = shallowRef('');
const tsSec = shallowRef(Math.floor(Date.now() / 1000));
const urlIn = shallowRef('https://example.test/?q=hello world&tag=<dev>');
const urlOut = shallowRef('');
const regexPat = shallowRef('\\b[a-z]+\\.[a-z]+\\b');
const regexFlags = shallowRef('gi');
const regexText = shallowRef('app.local.test and api.dev.local on port 8080');
const diffA = shallowRef('listen 80;\nserver_name app.test;\nroot /var/www/app;');
const diffB = shallowRef('listen 8080;\nserver_name app.local.test;\nroot /var/www/app;');
const filePath = shallowRef('/etc/hosts');
const fileOut = shallowRef('');

const favorites = computed(() => store.config.value?.favoriteTools ?? []);

const filteredTools = computed(() => {
  const q = search.value.trim().toLowerCase();
  return TOOL_CATALOG.filter(
    (t) => !q || t.title.toLowerCase().includes(q) || t.desc.toLowerCase().includes(q),
  );
});

const favoriteToolItems = computed(() =>
  filteredTools.value.filter((t) => favorites.value.includes(t.id)),
);

const groupedSidebar = computed(() =>
  CATEGORIES.map((cat) => ({
    cat,
    items: TOOL_CATALOG.filter((t) => t.type === cat),
  })),
);

const chmodDisplay = computed(() => {
  const b = chmodBits.value;
  const calc = (i: number) => (b[i] ? 4 : 0) + (b[i + 1] ? 2 : 0) + (b[i + 2] ? 1 : 0);
  const o = calc(0);
  const g = calc(3);
  const p = calc(6);
  const sym = [o, g, p].map((v) => `${v & 4 ? 'r' : '-'}${v & 2 ? 'w' : '-'}${v & 1 ? 'x' : '-'}`).join('');
  return `0${o}${g}${p} (-${sym})`;
});

const tsDate = computed(() => new Date(Number(tsSec.value || 0) * 1000));
const tsIso = computed(() => (isNaN(tsDate.value.getTime()) ? 'Invalid' : tsDate.value.toISOString()));
const tsLocal = computed(() => (isNaN(tsDate.value.getTime()) ? 'Invalid' : tsDate.value.toString()));

const regexOut = computed(() => {
  try {
    const re = new RegExp(regexPat.value, regexFlags.value);
    const matches = [...regexText.value.matchAll(re)].map((m, i) => `${i + 1}. "${m[0]}" @ index ${m.index}`);
    return matches.length ? matches.join('\n') : 'No matches';
  } catch (e) {
    return 'Regex error: ' + String(e);
  }
});

const diffOut = computed(() => {
  const a = diffA.value.split('\n');
  const b = diffB.value.split('\n');
  const len = Math.max(a.length, b.length);
  const lines: string[] = [];
  for (let i = 0; i < len; i++) {
    if (a[i] === b[i]) lines.push(`  ${a[i] ?? ''}`);
    else {
      if (a[i] !== undefined) lines.push(`- ${a[i]}`);
      if (b[i] !== undefined) lines.push(`+ ${b[i]}`);
    }
  }
  return lines.join('\n');
});

const filteredPorts = computed(() => {
  const q = portFilter.value.trim().toLowerCase();
  return portsList.value
    .filter((r) => !q || r.port.includes(q) || r.process.toLowerCase().includes(q) || r.localAddress.includes(q))
    .slice(0, 80);
});

async function toggleFav(id: string) {
  const next = favorites.value.includes(id)
    ? favorites.value.filter((x) => x !== id)
    : [...favorites.value, id];
  await tauriInvoke('save_favorite_tools', { favorites: next });
  await store.reloadConfig();
}

function formatJson(spaces: number) {
  try {
    const parsed = JSON.parse(jsonIn.value || '{}');
    jsonOut.value = spaces ? JSON.stringify(parsed, null, spaces) : JSON.stringify(parsed);
  } catch (e) {
    jsonOut.value = 'Parse error: ' + String(e);
  }
}

async function runHash() {
  hashOut.value = await tauriInvoke<HashOutput>('tool_hash', { input: hashIn.value });
}

async function generateTokens() {
  const [u, tok] = await Promise.all([
    tauriInvoke<string[]>('tool_uuids', { count: Number(uuidCount.value) || 5 }),
    tauriInvoke<string>('tool_token', { length: Number(tokenLen.value) || 32, symbols: true }),
  ]);
  uuidsOut.value = u.join('\n');
  tokenOut.value = tok;
}

async function refreshPorts() {
  portsList.value = await tauriInvoke<ListeningPortInfo[]>('tool_list_ports');
}

async function querySinglePort() {
  try {
    portsList.value = await tauriInvoke<ListeningPortInfo[]>('tool_query_port', {
      port: portFilter.value.trim(),
    });
  } catch (e) {
    store.showToast(String(e), 'error');
  }
}

async function killPid(pid: string) {
  try {
    const msg = await tauriInvoke<string>('tool_kill_pid', { pid: Number(pid) });
    store.showToast(msg, 'success');
    await refreshPorts();
  } catch (e) {
    store.showToast(String(e), 'error');
  }
}

async function parseCron() {
  const res = await tauriInvoke<CronValidation>('validate_cron', { expression: cronIn.value });
  cronOut.value = res.valid
    ? `${res.summary}\n\nNext 5 runs:\n${res.nextRuns.map((r, i) => `  ${i + 1}. ${r}`).join('\n')}`
    : `Invalid: ${res.summary}`;
}

async function inspectFile() {
  try {
    const info = await tauriInvoke('tool_file_info', { path: filePath.value });
    fileOut.value = JSON.stringify(info, null, 2);
  } catch (e) {
    fileOut.value = 'Error: ' + String(e);
  }
}

function escapeHtmlText() {
  const map: Record<string, string> = {
    '&': '&amp;',
    '<': '&lt;',
    '>': '&gt;',
    '"': '&quot;',
    "'": '&#39;',
  };
  urlOut.value = urlIn.value.replace(/[&<>"']/g, (c) => map[c] ?? c);
}

watch(activeToolId, (id) => {
  if (id === 'json-parse') formatJson(2);
  else if (id === 'token-gen') generateTokens();
  else if (id === 'port-kill') refreshPorts();
  else if (id === 'cron-parser') parseCron();
  else if (id === 'file-info') inspectFile();
});
</script>

<template>
  <div class="tools-shell">
    <!-- Left Categorized Tools Sub-sidebar (matches picture-6) -->
    <aside class="tools-nav">
      <div v-for="group in groupedSidebar" :key="group.cat" class="tools-nav-group">
        <div class="tools-nav-cat">{{ group.cat }}</div>
        <button
          v-for="item in group.items"
          :key="item.id"
          :class="['tools-nav-item', { active: activeToolId === item.id }]"
          @click="activeToolId = item.id"
        >
          <SvgIcon :name="item.icon" :size="15" />
          <span>{{ item.title }}</span>
        </button>
      </div>
    </aside>

    <!-- Right Main Tools Area -->
    <div class="main-right-panel">
      <div class="panel-header">
        <div class="panel-title-group">
          <button v-if="activeToolId" class="btn btn-sm" @click="activeToolId = null">
            ← All Tools
          </button>
          <h1 class="panel-title">
            {{ activeToolId ? TOOL_CATALOG.find((x) => x.id === activeToolId)?.title : 'Developer Tools' }}
          </h1>
        </div>
        <div v-if="!activeToolId" class="panel-actions">
          <input v-model="search" class="input tool-search" placeholder="Search tools..." />
        </div>
      </div>

      <div class="panel-body">
        <template v-if="!activeToolId">
          <div v-if="favoriteToolItems.length" class="tools-section">
            <h3 class="section-heading">Favorite Tools</h3>
            <div class="grid-tools">
              <div
                v-for="tool in favoriteToolItems"
                :key="tool.id"
                class="tool-tile"
                @click="activeToolId = tool.id"
              >
                <button
                  class="tool-tile-fav pinned"
                  title="Unpin"
                  @click.stop="toggleFav(tool.id)"
                >
                  <SvgIcon name="star" :size="15" />
                </button>
                <div class="tool-icon"><SvgIcon :name="tool.icon" :size="26" /></div>
                <div class="tool-name">{{ tool.title }}</div>
                <div class="tool-desc">{{ tool.desc }}</div>
              </div>
            </div>
          </div>

          <div class="tools-section">
            <h3 class="section-heading">All the tools</h3>
            <div class="grid-tools">
              <div
                v-for="tool in filteredTools"
                :key="tool.id"
                class="tool-tile"
                @click="activeToolId = tool.id"
              >
                <button
                  :class="['tool-tile-fav', { pinned: favorites.includes(tool.id) }]"
                  title="Pin tool"
                  @click.stop="toggleFav(tool.id)"
                >
                  <SvgIcon name="star" :size="15" />
                </button>
                <div class="tool-icon"><SvgIcon :name="tool.icon" :size="26" /></div>
                <div class="tool-name">{{ tool.title }}</div>
                <div class="tool-desc">{{ tool.desc }}</div>
              </div>
            </div>
          </div>
        </template>

        <!-- Active Tool Workspace -->
        <div v-else class="card">
          <template v-if="activeToolId === 'json-parse'">
            <div class="card-header">
              <strong>JSON Parse & Format</strong>
              <div class="panel-actions">
                <button class="btn btn-sm btn-primary" @click="formatJson(2)">Pretty</button>
                <button class="btn btn-sm" @click="formatJson(0)">Minify</button>
              </div>
            </div>
            <div class="card-body form-grid">
              <div class="form-field">
                <span class="form-label">Input JSON</span>
                <textarea v-model="jsonIn" class="textarea code" rows="15" />
              </div>
              <div class="form-field">
                <span class="form-label">Output</span>
                <textarea :value="jsonOut" class="textarea code" rows="15" readonly />
              </div>
            </div>
          </template>

          <template v-else-if="activeToolId === 'base64-string'">
            <div class="card-header">
              <strong>Base64 Encoder / Decoder</strong>
              <div class="panel-actions">
                <button
                  class="btn btn-sm btn-primary"
                  @click="tauriInvoke<string>('tool_base64_encode', { input: b64In }).then((r) => (b64Out = r))"
                >
                  Encode
                </button>
                <button
                  class="btn btn-sm"
                  @click="
                    tauriInvoke<string>('tool_base64_decode', { input: b64In })
                      .then((r) => (b64Out = r))
                      .catch((e) => (b64Out = String(e)))
                  "
                >
                  Decode
                </button>
              </div>
            </div>
            <div class="card-body form-grid">
              <div class="form-field">
                <span class="form-label">Input</span>
                <textarea v-model="b64In" class="textarea code" rows="10" />
              </div>
              <div class="form-field">
                <span class="form-label">Result</span>
                <textarea :value="b64Out" class="textarea code" rows="10" readonly />
              </div>
            </div>
          </template>

          <template v-else-if="activeToolId === 'hash-gen'">
            <div class="card-header">
              <strong>Hash String (Rust Crypto)</strong>
              <button class="btn btn-sm btn-primary" @click="runHash">Compute</button>
            </div>
            <div class="card-body stack-col">
              <div class="form-field">
                <span class="form-label">Input Text</span>
                <textarea v-model="hashIn" class="textarea code" rows="4" @input="runHash" />
              </div>
              <div class="form-field"><span class="form-label">MD5</span><input :value="hashOut.md5" class="input mono" readonly /></div>
              <div class="form-field"><span class="form-label">SHA-256</span><input :value="hashOut.sha256" class="input mono" readonly /></div>
              <div class="form-field"><span class="form-label">SHA-512</span><input :value="hashOut.sha512" class="input mono" readonly /></div>
            </div>
          </template>

          <template v-else-if="activeToolId === 'token-gen'">
            <div class="card-header">
              <strong>UUID v4 & Token Generator</strong>
              <button class="btn btn-sm btn-primary" @click="generateTokens">Generate</button>
            </div>
            <div class="card-body form-grid">
              <div class="form-field"><span class="form-label">UUID Count</span><input v-model.number="uuidCount" type="number" min="1" max="50" class="input" /></div>
              <div class="form-field"><span class="form-label">Token Length</span><input v-model.number="tokenLen" type="number" min="8" max="128" class="input" /></div>
              <div class="form-field"><span class="form-label">UUIDs</span><textarea :value="uuidsOut" class="textarea code" rows="8" readonly /></div>
              <div class="form-field"><span class="form-label">Secret Token</span><textarea :value="tokenOut" class="textarea code" rows="8" readonly /></div>
            </div>
          </template>

          <template v-else-if="activeToolId === 'port-kill'">
            <div class="card-header">
              <strong>Listening Ports & Processes</strong>
              <div class="panel-actions">
                <input v-model="portFilter" class="input port-filter" placeholder="Filter or port #..." />
                <button class="btn btn-sm" @click="querySinglePort">Query Port</button>
                <button class="btn btn-sm btn-primary" @click="refreshPorts">Refresh</button>
              </div>
            </div>
            <table class="data-table">
              <thead><tr><th>Proto</th><th>Local Address</th><th>Port</th><th>PID</th><th>Process</th><th>Action</th></tr></thead>
              <tbody>
                <tr v-for="(r, i) in filteredPorts" :key="i">
                  <td><span class="badge badge-muted">{{ r.protocol }}</span></td>
                  <td class="mono">{{ r.localAddress }}</td>
                  <td class="mono"><strong>{{ r.port }}</strong></td>
                  <td class="mono">{{ r.pid }}</td>
                  <td>{{ r.process }}</td>
                  <td>
                    <button v-if="r.pid !== '-'" class="btn btn-sm btn-danger" @click="killPid(r.pid)">Kill</button>
                    <span v-else>-</span>
                  </td>
                </tr>
              </tbody>
            </table>
          </template>

          <template v-else-if="activeToolId === 'chmod-calc'">
            <div class="card-header">
              <strong>Chmod Calculator</strong>
              <span class="badge badge-primary mono">{{ chmodDisplay }}</span>
            </div>
            <div class="card-body">
              <table class="data-table">
                <thead><tr><th>Scope</th><th>Read (4)</th><th>Write (2)</th><th>Execute (1)</th></tr></thead>
                <tbody>
                  <tr><td><strong>Owner</strong></td><td><input v-model="chmodBits[0]" type="checkbox" /></td><td><input v-model="chmodBits[1]" type="checkbox" /></td><td><input v-model="chmodBits[2]" type="checkbox" /></td></tr>
                  <tr><td><strong>Group</strong></td><td><input v-model="chmodBits[3]" type="checkbox" /></td><td><input v-model="chmodBits[4]" type="checkbox" /></td><td><input v-model="chmodBits[5]" type="checkbox" /></td></tr>
                  <tr><td><strong>Public</strong></td><td><input v-model="chmodBits[6]" type="checkbox" /></td><td><input v-model="chmodBits[7]" type="checkbox" /></td><td><input v-model="chmodBits[8]" type="checkbox" /></td></tr>
                </tbody>
              </table>
            </div>
          </template>

          <template v-else-if="activeToolId === 'cron-parser'">
            <div class="card-header"><strong>Cron Expression Parser</strong><button class="btn btn-sm btn-primary" @click="parseCron">Parse</button></div>
            <div class="card-body stack-col">
              <div class="form-field"><span class="form-label">5-Field Cron Expression</span><input v-model="cronIn" class="input mono" /></div>
              <pre class="code-block">{{ cronOut }}</pre>
            </div>
          </template>

          <template v-else-if="activeToolId === 'timestamp-conv'">
            <div class="card-header"><strong>Timestamp Conversion</strong><button class="btn btn-sm btn-primary" @click="tsSec = Math.floor(Date.now() / 1000)">Now</button></div>
            <div class="card-body form-grid">
              <div class="form-field"><span class="form-label">Unix Seconds</span><input v-model.number="tsSec" class="input mono" /></div>
              <div class="form-field"><span class="form-label">ISO-8601 UTC</span><input :value="tsIso" class="input mono" readonly /></div>
              <div class="form-field full"><span class="form-label">Local Time</span><input :value="tsLocal" class="input mono" readonly /></div>
            </div>
          </template>

          <template v-else-if="activeToolId === 'url-html'">
            <div class="card-header">
              <strong>URL & HTML Escape</strong>
              <div class="panel-actions">
                <button class="btn btn-sm btn-primary" @click="urlOut = encodeURIComponent(urlIn)">URL Encode</button>
                <button class="btn btn-sm" @click="urlOut = decodeURIComponent(urlIn)">URL Decode</button>
                <button class="btn btn-sm" @click="escapeHtmlText">HTML Escape</button>
              </div>
            </div>
            <div class="card-body form-grid">
              <div class="form-field"><span class="form-label">Input</span><textarea v-model="urlIn" class="textarea code" rows="8" /></div>
              <div class="form-field"><span class="form-label">Output</span><textarea :value="urlOut" class="textarea code" rows="8" readonly /></div>
            </div>
          </template>

          <template v-else-if="activeToolId === 'regex-tester'">
            <div class="card-header"><strong>Regex Tester</strong></div>
            <div class="card-body stack-col">
              <div class="form-grid">
                <div class="form-field"><span class="form-label">Pattern</span><input v-model="regexPat" class="input mono" /></div>
                <div class="form-field"><span class="form-label">Flags</span><input v-model="regexFlags" class="input mono" /></div>
              </div>
              <div class="form-field"><span class="form-label">Test Text</span><textarea v-model="regexText" class="textarea code" rows="5" /></div>
              <pre class="code-block">{{ regexOut }}</pre>
            </div>
          </template>

          <template v-else-if="activeToolId === 'diff-compare'">
            <div class="card-header"><strong>Diff Compare</strong></div>
            <div class="card-body stack-col">
              <div class="form-grid">
                <div class="form-field"><span class="form-label">Original</span><textarea v-model="diffA" class="textarea code" rows="6" /></div>
                <div class="form-field"><span class="form-label">Changed</span><textarea v-model="diffB" class="textarea code" rows="6" /></div>
              </div>
              <pre class="code-block">{{ diffOut }}</pre>
            </div>
          </template>

          <template v-else>
            <div class="card-header"><strong>File Info (Rust Checksum)</strong><button class="btn btn-sm btn-primary" @click="inspectFile">Inspect</button></div>
            <div class="card-body stack-col">
              <div class="form-field"><span class="form-label">Absolute File Path</span><input v-model="filePath" class="input mono" /></div>
              <pre class="code-block">{{ fileOut }}</pre>
            </div>
          </template>
        </div>
      </div>
    </div>
  </div>
</template>

<style scoped>
.tools-shell {
  flex: 1;
  min-width: 0;
  height: 100vh;
  display: flex;
  overflow: hidden;
}

.tools-nav {
  width: 215px;
  flex-shrink: 0;
  background: var(--surface-bg);
  border-right: 1px solid var(--border-color);
  overflow-y: auto;
  padding: 12px 10px;
}

.tools-nav-group {
  margin-bottom: 14px;
}

.tools-nav-cat {
  font-size: 11.5px;
  font-weight: 600;
  color: var(--text-muted);
  padding: 4px 8px;
}

.tools-nav-item {
  width: 100%;
  display: flex;
  align-items: center;
  gap: 8px;
  padding: 7px 10px;
  border: none;
  background: transparent;
  color: var(--text-primary);
  border-radius: 6px;
  font-size: 12.5px;
  text-align: left;
  cursor: pointer;
}

.tools-nav-item:hover {
  background: var(--surface-hover);
}

.tools-nav-item.active {
  background: var(--primary-soft);
  color: var(--primary);
  font-weight: 600;
}

.tool-search {
  width: 240px;
}

.tools-section {
  margin-bottom: 20px;
}

.section-heading {
  font-size: 14px;
  font-weight: 600;
  color: var(--text-muted);
  margin: 0 0 10px;
}

.grid-tools {
  display: grid;
  grid-template-columns: repeat(auto-fill, minmax(195px, 1fr));
  gap: 12px;
}

.tool-tile {
  position: relative;
  display: flex;
  flex-direction: column;
  align-items: center;
  justify-content: center;
  gap: 8px;
  padding: 18px 12px;
  background: var(--surface-bg);
  border: 1px solid var(--border-color);
  border-radius: 10px;
  cursor: pointer;
  text-align: center;
  transition: transform 0.14s, box-shadow 0.14s, border-color 0.14s;
}

.tool-tile:hover {
  transform: translateY(-2px);
  border-color: var(--primary);
  box-shadow: var(--shadow-md);
}

.tool-tile-fav {
  position: absolute;
  top: 8px;
  right: 8px;
  background: transparent;
  border: none;
  color: var(--text-faint);
  cursor: pointer;
  padding: 2px;
}

.tool-tile-fav.pinned {
  color: #f59e0b;
}

.tool-icon {
  color: var(--primary);
}

.tool-name {
  font-weight: 600;
  font-size: 13.5px;
}

.tool-desc {
  font-size: 11.5px;
  color: var(--text-muted);
}

.stack-col {
  display: flex;
  flex-direction: column;
  gap: 12px;
}

.port-filter {
  width: 170px;
}
</style>

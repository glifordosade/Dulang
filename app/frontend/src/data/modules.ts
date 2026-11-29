export interface ModuleMeta {
  typeFlag: string;
  moduleType: string;
  label: string;
  labelId?: string;
  isService: boolean;
  isLanguage?: boolean;
  hasVersionManager?: boolean;
  icon: string;
}

export const MODULE_CATEGORIES = [
  { id: 'console', en: 'Console', idText: 'Konsol' },
  { id: 'site', en: 'Site', idText: 'Situs' },
  { id: 'webServer', en: 'Web Server', idText: 'Server Web' },
  { id: 'language', en: 'Language & Runtime', idText: 'Bahasa & Runtime' },
  { id: 'dataBaseServer', en: 'Database Server', idText: 'Server Basis Data' },
  { id: 'cacheAndQueue', en: 'Cache & Queue', idText: 'Cache & Antrean' },
  { id: 'ai', en: 'AI & Agents', idText: 'AI & Agen' },
  { id: 'containerRuntime', en: 'Container Runtime', idText: 'Runtime Kontainer' },
  { id: 'other', en: 'Other', idText: 'Lainnya' },
];

export const MODULES: ModuleMeta[] = [
  { typeFlag: 'startup-group', moduleType: 'console', label: 'Startup Group', labelId: 'Grup Mulai', isService: false, icon: 'layers' },
  { typeFlag: 'hosts', moduleType: 'site', label: 'Sites / Hosts', labelId: 'Situs / Host', isService: false, icon: 'globe' },
  { typeFlag: 'mkcert', moduleType: 'site', label: 'MkCert SSL', isService: false, icon: 'shield' },

  { typeFlag: 'nginx', moduleType: 'webServer', label: 'Nginx', isService: true, hasVersionManager: true, icon: 'server' },
  { typeFlag: 'apache', moduleType: 'webServer', label: 'Apache', isService: true, hasVersionManager: true, icon: 'server' },
  { typeFlag: 'caddy', moduleType: 'webServer', label: 'Caddy', isService: true, hasVersionManager: true, icon: 'server' },
  { typeFlag: 'frankenphp', moduleType: 'webServer', label: 'FrankenPHP', isService: true, hasVersionManager: true, icon: 'server' },
  { typeFlag: 'httpserver', moduleType: 'webServer', label: 'Http Serve', isService: false, icon: 'folder-globe' },

  { typeFlag: 'php', moduleType: 'language', label: 'PHP', isService: true, isLanguage: true, hasVersionManager: true, icon: 'code' },
  { typeFlag: 'php-fpm', moduleType: 'language', label: 'PHP-FPM', isService: true, isLanguage: true, hasVersionManager: true, icon: 'code' },
  { typeFlag: 'node', moduleType: 'language', label: 'NodeJS', isService: true, isLanguage: true, hasVersionManager: true, icon: 'box' },
  { typeFlag: 'python', moduleType: 'language', label: 'Python', isService: true, isLanguage: true, hasVersionManager: true, icon: 'code' },
  { typeFlag: 'golang', moduleType: 'language', label: 'Go', isService: true, isLanguage: true, hasVersionManager: true, icon: 'code' },
  { typeFlag: 'rust', moduleType: 'language', label: 'Rust', isService: true, isLanguage: true, hasVersionManager: true, icon: 'cpu' },
  { typeFlag: 'java', moduleType: 'language', label: 'Java', isService: true, isLanguage: true, hasVersionManager: true, icon: 'cpu' },
  { typeFlag: 'bun', moduleType: 'language', label: 'Bun', isService: true, isLanguage: true, hasVersionManager: true, icon: 'zap' },
  { typeFlag: 'deno', moduleType: 'language', label: 'Deno', isService: true, isLanguage: true, hasVersionManager: true, icon: 'zap' },
  { typeFlag: 'ruby', moduleType: 'language', label: 'Ruby', isService: true, isLanguage: true, hasVersionManager: true, icon: 'code' },

  { typeFlag: 'mysql', moduleType: 'dataBaseServer', label: 'MySQL', isService: true, hasVersionManager: true, icon: 'database' },
  { typeFlag: 'mariadb', moduleType: 'dataBaseServer', label: 'MariaDB', isService: true, hasVersionManager: true, icon: 'database' },
  { typeFlag: 'postgresql', moduleType: 'dataBaseServer', label: 'PostgreSQL', isService: true, hasVersionManager: true, icon: 'database' },
  { typeFlag: 'mongodb', moduleType: 'dataBaseServer', label: 'MongoDB', isService: true, hasVersionManager: true, icon: 'database' },
  { typeFlag: 'qdrant', moduleType: 'dataBaseServer', label: 'Qdrant', isService: true, hasVersionManager: true, icon: 'database' },

  { typeFlag: 'redis', moduleType: 'cacheAndQueue', label: 'Redis', isService: true, hasVersionManager: true, icon: 'bolt' },
  { typeFlag: 'memcached', moduleType: 'cacheAndQueue', label: 'Memcached', isService: true, hasVersionManager: true, icon: 'bolt' },
  { typeFlag: 'rabbitmq', moduleType: 'cacheAndQueue', label: 'RabbitMQ', isService: true, hasVersionManager: true, icon: 'bolt' },

  { typeFlag: 'ollama', moduleType: 'ai', label: 'Ollama', isService: true, hasVersionManager: true, icon: 'sparkles' },
  { typeFlag: 'mailpit', moduleType: 'other', label: 'Mailpit', isService: true, hasVersionManager: true, icon: 'mail' },
  { typeFlag: 'meilisearch', moduleType: 'other', label: 'Meilisearch', isService: true, hasVersionManager: true, icon: 'search' },
  { typeFlag: 'minio', moduleType: 'other', label: 'MinIO', isService: true, hasVersionManager: true, icon: 'box' },
  { typeFlag: 'podman', moduleType: 'containerRuntime', label: 'Podman', isService: false, icon: 'box' },
  { typeFlag: 'git', moduleType: 'other', label: 'Git', isService: false, icon: 'git' },
  { typeFlag: 'tools', moduleType: 'other', label: 'Tools', labelId: 'Alat', isService: false, icon: 'wrench' },
  { typeFlag: 'cron', moduleType: 'other', label: 'Cron Jobs', labelId: 'Tugas Cron', isService: false, icon: 'clock' },
];

export const I18N = {
  en: {
    settings: 'Settings',
    appLog: 'App Log',
    exitApp: 'Stop services and exit',
    startAll: 'Start Default Stack',
    stopAll: 'Stop All Running',
    newGroup: 'New Group',
    setDefault: 'Default',
    makeDefault: 'Set Default',
    edit: 'Edit',
    delete: 'Delete',
    save: 'Save',
    cancel: 'Cancel',
    addSite: 'Add Site',
    viewSystemHosts: 'System /etc/hosts',
    addDir: 'Add Directory',
    addCron: 'Add Cron Job',
    runNow: 'Run Now',
    start: 'Start',
    stop: 'Stop',
    refresh: 'Refresh',
    clear: 'Clear',
    running: 'Running',
    stopped: 'Stopped',
    installed: 'Installed',
    notInstalled: 'Not Found',
    unlockedBadge: 'Full Access · No License Key',
  },
  id: {
    settings: 'Pengaturan',
    appLog: 'Log Aplikasi',
    exitApp: 'Hentikan layanan dan keluar',
    startAll: 'Jalankan Grup Utama',
    stopAll: 'Hentikan Semua',
    newGroup: 'Grup Baru',
    setDefault: 'Utama',
    makeDefault: 'Jadikan Utama',
    edit: 'Ubah',
    delete: 'Hapus',
    save: 'Simpan',
    cancel: 'Batal',
    addSite: 'Tambah Situs',
    viewSystemHosts: 'Lihat /etc/hosts',
    addDir: 'Tambah Direktori',
    addCron: 'Tambah Cron',
    runNow: 'Jalankan',
    start: 'Mulai',
    stop: 'Hentikan',
    refresh: 'Segarkan',
    clear: 'Bersihkan',
    running: 'Berjalan',
    stopped: 'Berhenti',
    installed: 'Terpasang',
    notInstalled: 'Tidak Ada',
    unlockedBadge: 'Akses Penuh · Tanpa License Key',
  },
} as const;

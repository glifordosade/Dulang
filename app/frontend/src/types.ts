export interface SetupConfig {
  theme: 'light' | 'dark' | 'system';
  lang: 'en' | 'id';
  autoStartService: boolean;
  hostsWrite: boolean;
  editorFontSize: number;
  showItem: Record<string, boolean>;
}

export interface GroupMember {
  id: string;
  module: string;
  label: string;
  path: string;
  command: string;
}

export interface StartupGroup {
  id: string;
  name: string;
  description: string;
  color: string;
  isDefault: boolean;
  items: GroupMember[];
}

export interface SiteHost {
  id: string;
  name: string;
  alias: string;
  root: string;
  phpVersion: string;
  port: number;
  ssl: boolean;
  sslPort: number;
  enabled: boolean;
  note: string;
}

export interface CronJob {
  id: string;
  name: string;
  schedule: string;
  command: string;
  description: string;
  enabled: boolean;
  lastRun: string | null;
  lastStatus: string | null;
  lastOutput: string | null;
}

export interface HttpServeEntry {
  id: string;
  path: string;
  port: number;
}

export interface HttpServerStatus {
  id: string;
  path: string;
  port: number;
  running: boolean;
  url: string;
}

export interface LanguageProject {
  id: string;
  module: string;
  path: string;
  version: string;
  comment: string;
}

export interface PersistedConfig {
  setup: SetupConfig;
  startupGroups: StartupGroup[];
  hosts: SiteHost[];
  cronJobs: CronJob[];
  httpServeDirs: HttpServeEntry[];
  favoriteTools: string[];
  customDirs: Record<string, string[]>;
  aliases: Record<string, string>;
  projects: LanguageProject[];
}

export interface InstalledVersion {
  id: string;
  module: string;
  binary: string;
  binPath: string;
  versionDir: string;
  version: string;
  source: string;
  inEnv: boolean;
  alias: string;
  running: boolean;
  pid: number | null;
  managed: boolean;
  downloaded: boolean;
}

export interface OnlineVersion {
  version: string;
  name: string;
  url: string;
  filename: string;
  source: string;
  downloaded: boolean;
  installed: boolean;
  appDir: string;
}

export interface DownloadTaskStatus {
  key: string;
  state: 'downloading' | 'extracting' | 'done' | 'error';
  progress: number;
  message: string;
}

export interface FastStatusSnapshot {
  runningModules: string[];
  modulePids: Record<string, number>;
}

export interface AppLogEntry {
  timestamp: string;
  level: string;
  source: string;
  message: string;
}

export interface LaunchOptions {
  screenshotMode: boolean;
  platform: string;
  configPath: string;
}

export interface ListeningPortInfo {
  protocol: string;
  localAddress: string;
  port: string;
  pid: string;
  process: string;
}

export interface HashOutput {
  md5: string;
  sha256: string;
  sha512: string;
}

export interface CronValidation {
  valid: boolean;
  summary: string;
  nextRuns: string[];
}

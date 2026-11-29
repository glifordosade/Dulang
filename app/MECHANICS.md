# Application Mechanics & Architecture Specification

Sources analyzed:
1. Native Linux helper binary (`flyenv-helper`, ELF x86-64, sha256 `db239297ab27224280f4f51746a989add00bcb55f3f6370507137844df917bff`) decompiled with Ghidra (`native_function_pseudocode`).
2. Electron application bundle (`/home/glifordosade/Downloads/FlyEnv-4.21.1-x64.deb` -> `/opt/FlyEnv/resources/app.asar`, extracted via `core_archive_extract`).

## 1. Decompiled Native Helper Mechanics (`flyenv-helper`)

### PID & Port Validation (`whitelist.go`)
- **`helper-go/utils.ValidatePID`** (`function 0x5178c0`):
  - Rejects strings containing disallowed control/separator characters, trims whitespace, parses integer, and requires **`pid > 1`** (`1 < mVar8.~r0`).
- **`helper-go/utils.ValidatePort`** (`function 0x5179c0`):
  - Rejects delimiter/whitespace chars after trim, parses integer, and checks **`(port - 1) < 0xffff`**, i.e., valid TCP/UDP port range **`1..=65535`**.

### Port & Process Lookup (`module/tool.go`)
- **`helper-go/module.(*ToolManager).GetPortPids`** (`function 0x537c40`):
  - Calls `ValidatePort` (`0x5179c0`), then executes `/usr/bin/lsof` with `-nP` and `-i:<port>`.
  - Treats `lsof` exit status `1` (with empty stdout/stderr) as 0 processes (not an error).
  - Skips the `COMMAND PID` header row (`strings.EqualFold`) and parses `(COMMAND, PID, USER)` columns via `validLsofPortRow` (`0x5378a0`).

### Hosts File Reading, Digest & Managed Block Merge (`unix_hosts.go`, `unix_dispatch.go`)
- **`main.readHostsFile`** (`function 0x57bf20`):
  - Verifies regular file (`(mode & 0x8f280000) == 0`) with link count **`Nlink == 1`** (`*(Stat_t + 0x10) == 1`).
  - Enforces maximum size limit **`0x100001` (`1048577` reader cap, max `1048576` bytes = 1 MiB)** via `io.LimitReader`.
- **`main.dispatchHosts`** (`function 0x578860`):
  - Supports operations `host.readHosts`, `host.syncManagedEntries`, `host.clearManagedEntries`, and `host.replaceHostsContent`.
  - Formats each host entry as **`"<IP>     <Domain>\n"`** (5 spaces between IP and domain).
  - Requires a **64-character hex SHA-256 digest** (`Digest.len == 0x40`) for optimistic concurrency checks.
- **`main.mergeManagedHosts`** (`function 0x57d4e0`):
  - Wraps managed entries between exact markers **`#X-HOSTS-BEGIN#\n`** and **`#X-HOSTS-END#`**.
  - Appends block if absent; replaces existing block in-place if present; rejects duplicate/unbalanced markers with `"ambiguous FlyEnv hosts markers; edit hosts manually"`.

### Linux Service Allowlist, Launch Timing & Request Freshness (`linux_service.go`, `linux.go`, `main.go`)
- **`main.validateLinuxServiceRequest`** (`function 0x572060`):
  - Approved Linux service -> executable basename map:
    - `nginx` -> `["nginx"]`
    - `apache` -> `["httpd", "apache2"]`
    - `caddy` -> `["caddy"]`
    - `frankenphp` -> `["frankenphp"]`
    - `tomcat` -> `["catalina.sh"]`
    - `numa` -> `["numa"]`
  - Enforces exact argument templates (`nginx` 8-arg foreground `-p <prefix> -e <error_log> -c <conf> -g "pid <prefix>/logs/nginx.pid;error_log <error_log>;daemon off;"`; `apache` 8-arg `-f <conf> -c PidFile -c ErrorLog -D FOREGROUND`; `caddy` 4-arg `run --config <Caddyfile> --watch`; `frankenphp` 5-arg `run --config <Caddyfile> --pidfile <pidfile>`).
- **`main.launchLinuxServiceWithBinary`** (`function 0x5716c0`) & **`main.linuxServiceChild`** (`function 0x573420`):
  - Opens executable with `openProtectedFile(self, 0x8000000)` (`134,217,728` bytes = `128 MiB` cap) and requires leading `/` (`*puVar22 == 0x2f`).
  - Waits on a **`2000 ms`** startup timer (`time.NewTimer(2000000000)`) to catch immediate startup exits.
  - Child wrapper sets `prctl(PR_SET_NO_NEW_PRIVS /* 0x26 */, 1, 0, 0, 0)` and decodes launch JSON from stdin with a **`1,048,576` byte (`0x100000`, 1 MiB)** `io.LimitReader` and `DisallowUnknownFields = true`.
- **`main.dispatchLinux`** (`function 0x56b2c0`), **`main.runFixedTool`** (`function 0x580be0`), & **`main.(*boundedToolOutput).Write`** (`function 0x580a40`):
  - Requires Linux policy `Version == 0x32` (`50`) and `UID >= 1`.
  - Executes fixed system tools (e.g. `hosts.dnsRefresh`) with **`20000 ms` (`20,000,000,000 ns`)** timeout and caps combined stdout/stderr at **`1,048,576` bytes (`0x100000`, 1 MiB)** (`"%s output exceeded limit"` on overflow).
- **`main.canonicalUnixPath`** (`function 0x57dae0`) & **`main.readBoundedFile`** (`function 0x57e640`):
  - Requires leading `/` (`*path.str == 0x2f`) and rejects NUL/CR/LF bytes (`"expected absolute Unix path"`), resolving symlinks to existing ancestors and rejecting symlinks on missing tail paths.
  - Reads policy/config files up to `size` bytes via `io.LimitReader(f, size + 1)`.
- **`main.(*AppHelper).validateFreshRequest`** (`function 0x574100`):
  - Replay-protection limits: timestamp skew window **`300000 ms` (`0x493e0`, 5 minutes)**, nonce retention **`600000 ms` (`0x927c0`, 10 minutes)**, max nonce length **`128` bytes (`0x80`)**, max tracked nonces **`16384` (`0x4000`)**.

## 2. Window, Layout & Theme Constants (`app.asar`)
- **Default Window Size**: `1200 x 800` px; **Minimum Window Size**: `800 x 600` px; **Small-Screen Scale Factor**: `0.875` (`dist/electron/main.mjs`, `ks.index.attrs`).
- **Sidebar Width**: `280px` expanded, `45px` folded; **Auto-Fold Breakpoint**: `960px` (`dist/render/static/css/main.B8kHnV9I.css`, `dist/render/static/js/index.1gNCsMx3.js`).
- **Default Route**: `/startup-group`; **Service Status Poll Interval**: `2000 ms` (`dist/render/static/js/index.1gNCsMx3.js`).
- **Theme Colors** (`dist/render/static/css/main.B8kHnV9I.css`):
  - Light: canvas `#f4f8fd`, sidebar `#f7faff`, surface `#ffffff`, primary `#1573e6`, success `#01cc74`.
  - Dark: canvas `#1d2033`, sidebar `#282b3d`, panel `#32364a`, hover `#474b60`, top-tool hover `#fdab1f`, success `#01cc74`.
- **Service Defaults** (`dist/electron/static/tmpl/`):
  - Redis port `6379` (`tmpl/redis.conf`), PHP-FPM `pm.max_children = 20` (`tmpl/php-fpm.conf`), PHP Xdebug port `9003` (`fork-chunks/Php-5CUSK7AZ.mjs`), DNS port `53` (`fork-chunks/DNS-SRAU2OH5.mjs`), HTTP Serve port `8080` (estimated).

## 3. License Key Removal (User Requirement)
In the original Electron app (`App-2FRGDCYD.mjs` & `index.1gNCsMx3.js`), licensing uses RSA-2048 signature verification, `node-machine-id`, remote `api.one-env.com` calls, and a `604800s` (7-day) trial timer. All license key logic, prompts, trial timers, and Settings License tabs are completely omitted in this Tauri + Rust rebuild (`license_key_required = false`).

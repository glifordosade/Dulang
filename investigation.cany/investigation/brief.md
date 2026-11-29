# Brief

**Question:** How is FlyEnv-4.21.1-x64.deb structured and what are its core features, UI, service management, and license logic so we can rebuild a license-free Tauri (Rust) version?

**Purpose:** Rebuild FlyEnv-4.21.1-x64.deb as a custom license-free Tauri (Rust) desktop application.

**Targets:**
- /home/glifordosade/Downloads/FlyEnv-4.21.1-x64.deb

**Constraints:**
- Clean-room implementation in app/ only
- Use Tauri with Rust backend
- No license key requirement or activation checks
- Do not start dev servers or watchers

**Done when:** A working Tauri + Rust desktop application in app/ implementing FlyEnv's core local web/dev environment management features without license keys, passing cargo/tauri build and --screenshot verification.

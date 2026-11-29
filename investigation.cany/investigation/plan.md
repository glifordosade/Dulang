# Plan

1. [doing] Survey capture/README.md and inspect FlyEnv-4.21.1-x64.deb structure — Understand packaging, runtime stack, and existing capture notes before deep analysis
2. [todo] Extract/inspect app bundle and map core features, UI, and license logic — Identify exact features, UI design tokens, IPC/backend behavior, and license checks to omit
3. [todo] Document mechanics in app/MECHANICS.md and app/mechanics.json — Record observed constants, paths, ports, UI structure, and rules before building
4. [todo] Scaffold and implement license-free Tauri + Rust app in app/ — Fulfill user request using Tauri (Rust) with core features and --screenshot support
5. [todo] Build and verify Tauri app and screenshot output — Ensure cargo/tauri build succeeds and --screenshot produces a non-blank PNG

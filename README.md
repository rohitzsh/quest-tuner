# Quest Tuner

A **Rust-only** Android utility for Meta Quest 3 that reads all Quest debug
properties on startup, shows their current values instantly, and (where the
device permits) applies them as a named profile or a one-off override.

No Kotlin business logic; `android.app.NativeActivity` loads a Rust `cdylib`
that exports `android_main`.

> **Reality check:** Meta documents Quest property changes like
> `setprop debug.oculus.refreshRate 120` as **ADB shell** operations. A
> standard installed APK may lack the privilege to apply them directly. The app
> is built around this constraint: it always reads and shows current values,
> always builds a valid plan, and only enables **Apply** when a verified
> on-device execution path exists.

## Supported properties

All 10 are read on startup and shown on the Home and Diagnostics screens.

| Property | Values | Default | Notes |
|---|---|---|---|
| `debug.oculus.refreshRate` | 72 / 80 / 90 / 120 | 72 | Display refresh rate (80 Hz is Quest 3 / 3S only) |
| `debug.oculus.textureWidth` | any integer (no official min/max) | 1680 (Q3/3S), 1440 (Q2/Pro) | Per-eye buffer width |
| `debug.oculus.textureHeight` | any integer (no official min/max) | 1760 (Q3/3S), 1584 (Q2/Pro) | Per-eye buffer height (≈ 1.05× width) |
| `debug.oculus.cpuLevel` | 0 – 6 | 2 | CPU level; levels 4+ require passthrough off; 5–6 need boost mode |
| `debug.oculus.gpuLevel` | 0 – 5 | 2 | GPU level; levels 3+ require passthrough off |
| `debug.oculus.foveation.level` | 0 – 4 | 2 | Fixed foveated rendering (0 = off, 4 = high) |
| `debug.oculus.foveation.dynamic` | 0 / 1 | 1 | Dynamic foveated rendering |
| `debug.oculus.experimentalEnabled` | 0 / 1 | 0 | Experimental Quest features |
| `debug.oculus.forceChroma` | 0 / 1 | 1 | Chromatic aberration correction |
| `debug.oculus.guardian_pause` | 0 / 1 | 1 | Pause guardian boundary system |

## Built-in profiles

| Profile | Refresh | Resolution | CPU/GPU | Foveation | Use case |
|---|---|---|---|---|---|
| Battery | 72 Hz | 1280 × 1408 | 1 / 1 | 3, dynamic | Maximum battery life |
| Balanced | 90 Hz | 1680 × 1760 | 2 / 2 | 2, dynamic | Quest 3 native default |
| Performance | 120 Hz | 1440 × 1584 | 4 / 4 | 2, dynamic | High refresh (may fail on standard APK) |
| Quality | 90 Hz | 1632 × 1792 | 3 / 3 | off | Sharp visuals, no foveation |
| Custom | user-set | user-set | user-set | user-set | Edit individual props |

## Screenshots

| Home (read-only) | Profiles |
|---|---|
| ![Home screen showing current prop values](screenshots/01-home.png) | ![Profile picker](screenshots/03-profiles.png) |

| Apply (companion mode) | Apply (privileged) |
|---|---|
| ![Apply screen — companion mode, Apply disabled](screenshots/04-apply-companion.png) | ![Apply screen — privileged mode, Apply enabled](screenshots/05-apply-privileged.png) |

| Diagnostics | Help |
|---|---|
| ![Diagnostics screen](screenshots/06-diagnostics.png) | ![Help screen](screenshots/07-help.png) |

## Workspace layout

```
quest-tuner/
├── crates/
│   ├── quest-exec-api/   # CommandExecutor trait, PropDef catalogue, Noop/Process/Bridge backends
│   ├── quest-core/       # RefreshRate, DeviceState, ApplyPlan, safety rules (pure, no platform deps)
│   ├── quest-profiles/   # TuningProfile schema, built-in presets, JSON persistence
│   ├── quest-telemetry/  # tracing init + last-operation history ring buffer
│   ├── quest-ui/         # AppState, all screens, software framebuffer renderer + bitmap font
│   ├── quest-android/    # ONLY crate with JNI/NDK; AndroidExecutor + device diagnostics
│   └── app-main/         # cdylib entry: android_main + winit/softbuffer glue
├── apk/                  # AndroidManifest.xml + optional Gradle packaging
└── Makefile
```

Dependency direction: `app-main → quest-ui → {quest-core, quest-profiles,
quest-telemetry}`; `quest-core → quest-exec-api`; `quest-android` implements the
`CommandExecutor` trait. The domain layer never depends on the platform.

## Capability model

The app detects one of three modes and adapts without crashing or hiding state:

| Mode | Meaning | UI behaviour |
|---|---|---|
| `ReadOnly` | Render + inspect only | Shows current values; Apply disabled |
| `CompanionRequired` | Can read; writes need another path | Shows plan + ADB handoff hint |
| `PrivilegedOnDevice` | Verified working execution path | Apply enabled |

## Screens

| Screen | What it shows |
|---|---|
| **Home** | All 10 current prop values, capability mode, selected profile |
| **Profiles** | Pick a preset to preview its full override plan |
| **Apply** | Preview of every `setprop` command, warnings, Confirm button |
| **Diagnostics** | All prop values + last command exit code / stderr |
| **Help** | Limitations, session-reset notes, developer-mode hint |
| **Edit Prop** | Value picker for a single prop (used by the Custom profile) |

Navigate with the Quest controller ray + trigger (touch/pointer) or a Bluetooth
keyboard / D-pad (↑ ↓ Enter / Back).

## Safety rules (enforced in code)

- No raw user shell input — every action is a typed `PlannedCommand`.
- A single `PropDef` catalogue in `quest-exec-api` is the only place where
  allowed property names and valid values are declared; validation, UI cycling,
  and the allowlist all derive from it.
- `PlannedCommand::validate()` is called by every backend before anything runs,
  and `validate_plan()` re-checks the full plan before the Apply button is shown.
- Apply only executes in `PrivilegedOnDevice` mode.
- The UI always surfaces warnings: changes may be session-only, may not apply
  in every app, and may need a display sleep/wake cycle.

## Build & test (host)

All library crates are platform-free and fully unit-tested on macOS/Linux:

```bash
make test      # cargo test --workspace --exclude app-main  (55 tests)
make clippy
```

## Build for Quest 3

Quest 3 is `aarch64-linux-android` (arm64-v8a) only.

### Prerequisites (one-time)

```bash
# 1. JDK (required by sdkmanager / apksigner)
brew install --cask temurin@17
export JAVA_HOME=$(/usr/libexec/java_home -v 17)

# 2. Android SDK platforms + build-tools
brew install --cask android-commandlinetools
yes | sdkmanager --sdk_root="$HOME/Library/Android/sdk" --licenses
sdkmanager --sdk_root="$HOME/Library/Android/sdk" \
  "platform-tools" "platforms;android-32" "build-tools;34.0.0"

# 3. Rust target + cargo-apk
make tools    # rustup target add aarch64-linux-android && cargo install cargo-apk

# 4. Persist env vars in ~/.zshrc
export JAVA_HOME=$(/usr/libexec/java_home -v 17)
export ANDROID_HOME="$HOME/Library/Android/sdk"
export ANDROID_NDK_ROOT="$HOME/Library/Android/sdk/ndk/29.0.14206865"
```

### Build & deploy

```bash
make android-check   # type-check app-main for the Quest target
make apk             # build debug APK  →  target/debug/apk/app-main.apk
make install         # build + adb install + launch on connected Quest
```

The recommended path is **cargo-apk** (no Gradle required). The `apk/` Gradle
files are an optional alternative for Meta Horizon Store submission.

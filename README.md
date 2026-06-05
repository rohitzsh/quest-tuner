# Quest Tuner

A **Rust-only** Android utility for Quest 3 that previews and (where the
device permits) applies refresh-rate overrides — 72 / 90 / 120 Hz — through a
flat 2D panel UI. No Kotlin business logic; `android.app.NativeActivity` loads a
Rust `cdylib` that exports `android_main`.

> Reality check: Documents Quest property changes like
> `setprop debug.oculus.refreshRate 120` as **ADB shell** operations. A standard
> installed APK may lack the privilege to apply them directly. This app is built
> around that constraint: it always builds and shows a valid plan, and only
> enables **Apply** when a verified on-device path exists.

## Workspace layout

```
quest-tuner/
├── crates/
│   ├── quest-exec-api/   # CommandExecutor trait, allowlist, Noop/Process/Bridge backends
│   ├── quest-core/       # RefreshRate, DeviceState, ApplyPlan, safety rules (pure)
│   ├── quest-profiles/   # Profile schema, built-in presets, JSON persistence
│   ├── quest-telemetry/  # tracing init + last-operation history
│   ├── quest-ui/         # AppState, screens, software framebuffer renderer + font
│   ├── quest-android/    # ONLY crate with JNI/NDK; AndroidExecutor + diagnostics
│   └── app-main/         # cdylib entry: android_main + winit/softbuffer glue
├── apk/                  # Manifest + optional Gradle packaging
└── Makefile
```

Dependency direction: `app-main → quest-ui → {quest-core, quest-profiles,
quest-telemetry}`; `quest-core → quest-exec-api`; `quest-android` implements the
`quest-exec-api` trait. The domain layer never depends on the platform.

## Capability model

The app detects one of three modes and adapts:

| Mode | Meaning | UI |
|---|---|---|
| `ReadOnly` | Can render / maybe inspect only | Preview + guidance, Apply disabled |
| `CompanionRequired` | Can build a valid plan; execution needs another path | Shows exact planned action |
| `PrivilegedOnDevice` | Verified working execution path | Apply enabled |

Every write goes through a structured `PlannedCommand` (never raw shell text)
and a hardcoded allowlist (`debug.oculus.refreshRate`, values ∈ {72, 90, 120}).

## Build & test (host)

All library crates are platform-free and fully unit-tested on your dev machine:

```bash
make test      # cargo test --workspace --exclude app-main
make clippy
```

## Build for Quest 3 (on-device)

Quest 3 is `aarch64-linux-android` (arm64-v8a) only.

```bash
# one-time tooling
make tools                      # rustup target + cargo-apk
export ANDROID_HOME=~/Library/Android/sdk
export ANDROID_NDK_HOME=$ANDROID_HOME/ndk/<version>

make android-check              # type-check app-main for the Quest target
make apk                        # build a debug APK (cargo-apk)
make install                    # build + adb install + launch on a connected Quest
```

The recommended packaging path is **cargo-apk** (Gradle-free); the `apk/`
Gradle files are an optional alternative for Store/Horizon submission.

## Safety rules (enforced in code)

- No raw user shell input — only typed `PlannedCommand`s.
- Hardcoded property allowlist + value allowlist; validated in every backend
  and re-validated at plan level (`quest_core::validate_plan`).
- Apply runs only in `PrivilegedOnDevice` mode; otherwise the plan is
  preview-only.
- The UI always warns that changes may not apply in every app and may be
  session-only (reset on reboot / app transitions), and hints that a display
  sleep/wake cycle may be needed.

## Screens

Home · Profiles · Apply · Diagnostics · Help — navigable with the controller
ray + trigger (mapped to pointer/touch) or a Bluetooth keyboard / D-pad.

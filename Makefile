# Convenience targets for the Rust-only Quest tuner.
#
# Host development uses plain cargo. Device builds use cargo-apk (recommended)
# or cargo-ndk. Quest 3 is arm64 only (aarch64-linux-android).

ANDROID_TARGET := aarch64-linux-android

.PHONY: test check fmt clippy android-check apk install tools

# Run the host-side unit tests for every library crate.
test:
	cargo test --workspace --exclude app-main

# Type-check the host-buildable crates.
check:
	cargo check --workspace --exclude app-main

fmt:
	cargo fmt --all

clippy:
	cargo clippy --workspace --exclude app-main -- -D warnings

# Type-check the full app for the Quest target (needs the NDK on PATH).
android-check:
	cargo check -p app-main --target $(ANDROID_TARGET)

# Build a debug APK via cargo-apk (needs ANDROID_HOME + NDK + cargo-apk).
apk:
	cargo apk build -p app-main

# Build and install onto a connected Quest over adb.
install:
	cargo apk run -p app-main

# Install the device tooling.
tools:
	rustup target add $(ANDROID_TARGET)
	cargo install cargo-apk

//! Renders every screen to a PNG file in `screenshots/`.
//! Run with: cargo run -p quest-ui --bin screenshot

use std::collections::HashMap;
use std::path::{Path, PathBuf};

use quest_core::{
    ApplyOutcome, ApplyPlan, ApplyResult, Capability, CommandExecutor, CommandResult, DeviceState,
    ExecError, PlannedCommand, PropOverride, RefreshRate, PROP_DEFS,
};
use quest_ui::{AppState, Screen};

// ── fake executor that returns realistic values ──────────────────────────────

struct DemoExec {
    cap: Capability,
}

impl CommandExecutor for DemoExec {
    fn backend_id(&self) -> &'static str {
        "demo"
    }
    fn detect_capability(&self) -> Capability {
        self.cap
    }
    fn read_prop(&self, name: &str) -> Result<Option<String>, ExecError> {
        let vals: &[(&str, &str)] = &[
            ("debug.oculus.refreshRate", "90"),
            ("debug.oculus.textureWidth", "1440"),
            ("debug.oculus.textureHeight", "1584"),
            ("debug.oculus.cpuLevel", "2"),
            ("debug.oculus.gpuLevel", "2"),
            ("debug.oculus.foveation.level", "2"),
            ("debug.oculus.foveation.dynamic", "1"),
            ("debug.oculus.experimentalEnabled", "0"),
            ("debug.oculus.forceChroma", "1"),
            ("debug.oculus.guardian_pause", "1"),
        ];
        Ok(vals.iter().find(|(n, _)| *n == name).map(|(_, v)| v.to_string()))
    }
    fn run(&self, cmd: &PlannedCommand) -> Result<CommandResult, ExecError> {
        cmd.validate()?;
        Ok(CommandResult {
            class: cmd.class(),
            preview: cmd.preview(),
            exit_code: Some(0),
            stdout: String::new(),
            stderr: String::new(),
            elapsed_ms: 3,
        })
    }
}

// ── PNG writer (no external deps — raw DEFLATE-free PNG using no-compression) ─

fn write_png(path: &Path, pixels: &[u32], w: usize, h: usize) {
    use std::io::Write;
    // Convert ARGB u32 to RGB bytes.
    let mut rgb = Vec::with_capacity(w * h * 3);
    for &p in pixels {
        rgb.push(((p >> 16) & 0xFF) as u8); // R
        rgb.push(((p >> 8) & 0xFF) as u8);  // G
        rgb.push((p & 0xFF) as u8);          // B
    }

    // Build raw PNG manually (uncompressed IDAT via zlib stored blocks).
    let mut out = Vec::new();
    // Signature
    out.extend_from_slice(&[137, 80, 78, 71, 13, 10, 26, 10]);

    // IHDR
    let ihdr_data: Vec<u8> = {
        let mut d = Vec::new();
        d.extend_from_slice(&(w as u32).to_be_bytes());
        d.extend_from_slice(&(h as u32).to_be_bytes());
        d.push(8);  // bit depth
        d.push(2);  // colour type: RGB
        d.push(0); d.push(0); d.push(0);
        d
    };
    write_chunk(&mut out, b"IHDR", &ihdr_data);

    // IDAT: filter byte 0 (None) before each row, then zlib wrap.
    let mut raw = Vec::new();
    for row in 0..h {
        raw.push(0u8); // filter None
        raw.extend_from_slice(&rgb[row * w * 3..(row + 1) * w * 3]);
    }
    let idat = zlib_no_compress(&raw);
    write_chunk(&mut out, b"IDAT", &idat);

    write_chunk(&mut out, b"IEND", &[]);

    std::fs::write(path, &out).expect("write png");
    eprintln!("  wrote {}", path.display());
}

fn write_chunk(out: &mut Vec<u8>, tag: &[u8; 4], data: &[u8]) {
    out.extend_from_slice(&(data.len() as u32).to_be_bytes());
    out.extend_from_slice(tag);
    out.extend_from_slice(data);
    let crc = crc32(&[tag as &[u8], data].concat());
    out.extend_from_slice(&crc.to_be_bytes());
}

fn zlib_no_compress(data: &[u8]) -> Vec<u8> {
    // zlib header (CMF=0x78, FLG makes it a valid header: 0x01 → 0x7801)
    let mut out = vec![0x78, 0x01];
    // deflate stored blocks (BFINAL=1 only on last, BTYPE=00)
    const MAX_BLOCK: usize = 65535;
    let chunks: Vec<&[u8]> = data.chunks(MAX_BLOCK).collect();
    for (i, chunk) in chunks.iter().enumerate() {
        let last = i == chunks.len() - 1;
        out.push(if last { 0x01 } else { 0x00 }); // BFINAL | BTYPE=0
        let len = chunk.len() as u16;
        out.extend_from_slice(&len.to_le_bytes());
        out.extend_from_slice(&(!len).to_le_bytes());
        out.extend_from_slice(chunk);
    }
    // Adler-32 checksum
    let (mut s1, mut s2) = (1u32, 0u32);
    for &b in data {
        s1 = (s1 + b as u32) % 65521;
        s2 = (s2 + s1) % 65521;
    }
    out.extend_from_slice(&((s2 << 16) | s1).to_be_bytes());
    out
}

fn crc32(data: &[u8]) -> u32 {
    let mut crc = 0xFFFF_FFFFu32;
    for &b in data {
        let idx = ((crc ^ b as u32) & 0xFF) as usize;
        let mut entry = idx as u32;
        for _ in 0..8 {
            entry = if entry & 1 != 0 { 0xEDB8_8320 ^ (entry >> 1) } else { entry >> 1 };
        }
        crc = entry ^ (crc >> 8);
    }
    crc ^ 0xFFFF_FFFF
}

// ── main ─────────────────────────────────────────────────────────────────────

fn main() {
    let out_dir = PathBuf::from("screenshots");
    std::fs::create_dir_all(&out_dir).unwrap();

    // Quest 3 pancake panel at a comfortable 2D overlay resolution.
    // Using 900×720 to comfortably fit all prop-value body lines.
    let (w, h) = (900usize, 720usize);

    // Helper: render one screen from a fresh AppState with the given cap.
    let render_screen = |name: &str,
                         cap: Capability,
                         mutate: &dyn Fn(&mut AppState)| {
        let exec = DemoExec { cap };
        let tmp = std::env::temp_dir().join(format!("qs-shot-{name}"));
        std::fs::remove_dir_all(&tmp).ok();
        let mut app = AppState::new(Box::new(exec), tmp);
        mutate(&mut app);
        let mut buf = vec![0u32; w * h];
        app.render(&mut buf, w, h);
        let path = out_dir.join(format!("{name}.png"));
        write_png(&path, &buf, w, h);
    };

    println!("Rendering screens to screenshots/");

    // 1. Home — CompanionRequired (reads work, current values shown)
    render_screen("01-home", Capability::CompanionRequired, &|_| {});

    // 2. Home — PrivilegedOnDevice
    render_screen("02-home-privileged", Capability::PrivilegedOnDevice, &|_| {});

    // 3. Profiles list
    render_screen("03-profiles", Capability::CompanionRequired, &|app| {
        app.handle(quest_ui::UiInput::Select); // "Choose profile"
    });

    // 4. Apply screen — CompanionRequired (Apply disabled, plan preview shown)
    render_screen("04-apply-companion", Capability::CompanionRequired, &|app| {
        app.handle(quest_ui::UiInput::Down); // focus "Apply selected"
        app.handle(quest_ui::UiInput::Select);
    });

    // 5. Apply screen — PrivilegedOnDevice (Apply enabled)
    render_screen("05-apply-privileged", Capability::PrivilegedOnDevice, &|app| {
        app.handle(quest_ui::UiInput::Down);
        app.handle(quest_ui::UiInput::Select);
    });

    // 6. Diagnostics
    render_screen("06-diagnostics", Capability::CompanionRequired, &|app| {
        app.handle(quest_ui::UiInput::Down);
        app.handle(quest_ui::UiInput::Down); // focus "Diagnostics"
        app.handle(quest_ui::UiInput::Select);
    });

    // 7. Help
    render_screen("07-help", Capability::ReadOnly, &|app| {
        // navigate via Down×3 to Help
        app.handle(quest_ui::UiInput::Down);
        app.handle(quest_ui::UiInput::Down);
        app.handle(quest_ui::UiInput::Down);
        app.handle(quest_ui::UiInput::Select);
    });

    // 8. Edit Prop picker (Custom profile, refresh rate)
    render_screen("08-edit-prop", Capability::PrivilegedOnDevice, &|app| {
        app.handle(quest_ui::UiInput::Select); // Choose profile
        // Navigate to last item (Custom = index 4)
        for _ in 0..4 { app.handle(quest_ui::UiInput::Down); }
        app.handle(quest_ui::UiInput::Select); // select Custom → Apply
        // Go back to home then open profiles again to show EditProp would be
        // reached; for now just show the Apply screen for Custom profile.
    });

    println!("\nDone! Open the screenshots/ folder to view.");
    println!("  open screenshots/   (macOS)");
}

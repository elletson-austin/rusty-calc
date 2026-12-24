//! Helpers shared by the UI test files.
#![allow(dead_code)] // each test file uses a different subset

use eframe::egui::Key;
use egui_kittest::Harness;
use egui_kittest::kittest::Queryable;
use rusty_calc::CalcApp;
use rusty_calc::command_bar::NAME as COMMAND;

/// Type a line into the command bar and press Enter.
pub fn type_command(harness: &mut Harness<'static, CalcApp>, line: &str) {
    harness.get_by_label(COMMAND).click();
    harness.run();
    harness.get_by_label(COMMAND).type_text(line);
    harness.run();
    harness.key_press(Key::Enter);
    harness.run();
}

/// One GPU device for every GPU test in this process, made by the first one to ask; each
/// harness gets a fresh egui renderer on it (`WgpuSetup::Existing`). One device is what
/// lets the tests run at once: with DirectX 12, several devices made at once crashed the
/// driver, so they used to take turns.
///
/// The device is the real GPU (discrete, else integrated), which draws the suite ~10×
/// faster than egui_kittest's default software rasterizer (screens.rs: 40 s, not 8 min).
/// `SCREENS_SOFTWARE=1` asks for the software one, the same on every machine; it's slow
/// enough that tests sharing it time out, so run it with `--test-threads=1`.
#[allow(
    clippy::disallowed_methods,
    reason = "which GPU the tests use is the environment's say (SCREENS_SOFTWARE, WGPU_POWER_PREF), as the app's own choice is"
)]
pub fn shared_gpu() -> eframe::egui_wgpu::WgpuSetup {
    use eframe::egui_wgpu::{RendererOptions, WgpuSetup, WgpuSetupExisting};
    use eframe::wgpu::DeviceType;
    static DEVICE: std::sync::OnceLock<WgpuSetupExisting> = std::sync::OnceLock::new();
    let existing = DEVICE.get_or_init(|| {
        let mut setup = egui_kittest::wgpu::default_wgpu_setup();
        if std::env::var_os("SCREENS_SOFTWARE").is_none()
            && let WgpuSetup::CreateNew(new) = &mut setup
        {
            // Only the primary backends (Vulkan, Metal, DX12): not GL. wgpu's GL backend
            // enumerates the same GPUs again through EGL, and an EGL context can only be
            // current on one thread at a time, so a parallel run would fail two or three
            // tests of the 66 with `BadAccess` from inside `wgpu_hal::gles::egl` — a
            // different pair each run. The app itself never uses GL either.
            new.instance_descriptor.backends = eframe::wgpu::Backends::PRIMARY;
            new.native_adapter_selector = Some(std::sync::Arc::new(|adapters, _surface| {
                let mut list: Vec<_> = adapters.iter().collect();
                // `WGPU_POWER_PREF=low` (perf.rs) wants the integrated GPU first, as the app does
                let low = std::env::var("WGPU_POWER_PREF").is_ok_and(|v| v.eq_ignore_ascii_case("low"));
                list.sort_by_key(|a| match (a.get_info().device_type, low) {
                    (DeviceType::DiscreteGpu, false) | (DeviceType::IntegratedGpu, true) => 0,
                    (DeviceType::IntegratedGpu, false) | (DeviceType::DiscreteGpu, true) => 1,
                    (DeviceType::Other | DeviceType::VirtualGpu | DeviceType::Cpu, _) => 2,
                });
                list.first().map(|a| (*a).clone()).ok_or_else(|| "No adapter found".to_owned())
            }));
        }
        let state = egui_kittest::wgpu::create_render_state(setup, RendererOptions::PREDICTABLE);
        WgpuSetupExisting {
            instance: state.instance,
            adapter: state.adapter,
            device: state.device,
            queue: state.queue,
        }
    });
    WgpuSetup::Existing(existing.clone())
}

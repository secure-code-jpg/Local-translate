#![forbid(unsafe_code)]

#[cfg(not(target_os = "linux"))]
compile_error!("Local Translate requires Linux and Wayland.");

mod app;
mod dictionary;
mod languages;
mod translation;
mod ui;

use std::process::ExitCode;
use std::sync::Arc;

use eframe::egui;
use eframe::egui_wgpu::{SurfaceConfig, WgpuSetup, WgpuSetupCreateNew};

pub const APP_ID: &str = "org.localtranslate.LocalTranslate";
const TITLE: &str = "Local Translate";

fn main() -> ExitCode {
    let mut args = std::env::args_os().skip(1);
    if args.next().is_some_and(|arg| arg == "--benchmark") {
        let mode = args.next();
        let device = match (
            mode.as_deref().and_then(std::ffi::OsStr::to_str),
            args.next(),
        ) {
            (Some("gpu"), None) => translation::Device::Gpu,
            (Some("cpu"), None) => translation::Device::CpuFallback,
            _ => {
                eprintln!("Usage: local-translate --benchmark cpu|gpu");
                return ExitCode::FAILURE;
            }
        };
        return match translation::run_benchmark(device) {
            Ok(()) => ExitCode::SUCCESS,
            Err(error) => {
                eprintln!("Translation benchmark failed: {error}");
                ExitCode::FAILURE
            }
        };
    }

    let result = eframe::run_native(
        TITLE,
        native_options(),
        Box::new(|creation_context| {
            creation_context
                .egui_ctx
                .set_theme(egui::ThemePreference::System);
            Ok(Box::new(app::LocalTranslate::default()))
        }),
    );
    match result {
        Ok(()) => ExitCode::SUCCESS,
        Err(error) => {
            eprintln!("{TITLE} could not open a Wayland window with hardware Vulkan: {error}");
            ExitCode::FAILURE
        }
    }
}

fn native_options() -> eframe::NativeOptions {
    let mut setup = WgpuSetupCreateNew::without_display_handle();
    setup.instance_descriptor.backends = wgpu::Backends::VULKAN;
    setup.native_adapter_selector = Some(Arc::new(|adapters, surface| {
        adapters
            .iter()
            .find(|adapter| {
                let info = adapter.get_info();
                info.backend == wgpu::Backend::Vulkan
                    && matches!(
                        info.device_type,
                        wgpu::DeviceType::IntegratedGpu | wgpu::DeviceType::DiscreteGpu
                    )
                    && surface.is_none_or(|surface| adapter.is_surface_supported(surface))
            })
            .cloned()
            .ok_or_else(|| "No compatible hardware Vulkan adapter found".to_owned())
    }));

    eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_app_id(APP_ID)
            .with_inner_size([920.0, 620.0])
            .with_min_inner_size([540.0, 360.0])
            .with_icon(egui::IconData::default()),
        renderer: eframe::Renderer::Wgpu,
        persist_window: false,
        wgpu_options: eframe::WgpuConfiguration {
            wgpu_setup: WgpuSetup::CreateNew(setup),
            surface: SurfaceConfig::LOW_LATENCY,
            ..Default::default()
        },
        ..Default::default()
    }
}

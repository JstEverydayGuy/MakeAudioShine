use eframe::{egui, egui_wgpu, wgpu};
use windows::{
    core::{HSTRING, PCWSTR},
    Win32::{
        Foundation::HWND,
        UI::WindowsAndMessaging::{MessageBoxW, MB_ICONERROR, MB_OK},
    },
};

pub fn options(viewport: egui::ViewportBuilder, software: bool) -> eframe::NativeOptions {
    let mut graphics = egui_wgpu::WgpuSetupCreateNew::default();
    graphics.instance_descriptor.backends = wgpu::Backends::DX12;
    if software {
        graphics.native_adapter_selector = Some(std::sync::Arc::new(|adapters, surface| {
            adapters
                .iter()
                .find(|adapter| {
                    adapter.get_info().device_type == wgpu::DeviceType::Cpu
                        && surface.is_none_or(|surface| adapter.is_surface_supported(surface))
                })
                .cloned()
                .ok_or_else(|| "No DirectX software adapter is available.".into())
        }));
    }
    eframe::NativeOptions {
        viewport,
        renderer: eframe::Renderer::Wgpu,
        wgpu_options: egui_wgpu::WgpuConfiguration {
            wgpu_setup: graphics.into(),
            ..Default::default()
        },
        dithering: false,
        ..Default::default()
    }
}

pub fn show_error(title: &str, message: &str) {
    let title = HSTRING::from(title);
    let message = HSTRING::from(message);
    unsafe {
        MessageBoxW(
            HWND::default(),
            PCWSTR(message.as_ptr()),
            PCWSTR(title.as_ptr()),
            MB_OK | MB_ICONERROR,
        );
    }
}

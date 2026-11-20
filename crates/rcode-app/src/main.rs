mod app;
mod assets;
mod backend;
mod kit;
mod persistence;
mod server;
mod theme;
mod views;

use anyhow::Result;
use gpui::{px, size, App, AppContext, Application, Bounds, WindowBounds, WindowOptions};

use crate::assets::Assets;

fn install_crash_log() {
    let default_hook = std::panic::take_hook();
    std::panic::set_hook(Box::new(move |info| {
        let mut report = String::new();
        report.push_str(&format!("R-Code GPUI panic\n{info}\n\n"));
        report.push_str(&format!("{}\n", std::backtrace::Backtrace::force_capture()));
        let path = rcode_core::Paths::discover().cache.join("gpui-crash.log");
        if let Some(parent) = path.parent() {
            let _ = std::fs::create_dir_all(parent);
        }
        let _ = std::fs::write(&path, &report);
        eprintln!("{report}\n(crash log: {})", path.display());
        default_hook(info);
    }));
}

fn main() {
    install_crash_log();
    tracing_subscriber::fmt()
        .with_env_filter(
            tracing_subscriber::EnvFilter::try_from_default_env()
                .unwrap_or_else(|_| tracing_subscriber::EnvFilter::new("warn")),
        )
        .with_writer(std::io::stderr)
        .init();

    let booted = match server::boot() {
        Ok(booted) => booted,
        Err(error) => {
            eprintln!("rcode-app: {error:#}");
            std::process::exit(1);
        }
    };
    // Keep the runtime alive for the process lifetime.
    let backend = booted.backend.clone();
    std::mem::forget(booted.runtime);

    if let Err(error) = run(backend) {
        eprintln!("rcode-app: {error:#}");
    } else {
        return;
    }
}

fn run(backend: backend::Backend) -> Result<()> {
    Application::new()
        .with_assets(Assets)
        .run(move |cx: &mut App| {
            if let Err(error) = cx.text_system().add_fonts(assets::font_bytes()) {
                tracing::warn!(%error, "could not register bundled fonts");
            }
            cx.bind_keys(kit::editor::key_bindings());
            cx.bind_keys(views::key_bindings());

            let bounds = Bounds::centered(None, size(px(1600.), px(1000.)), cx);
            let options = WindowOptions {
                window_bounds: Some(WindowBounds::Windowed(bounds)),
                titlebar: Some(gpui::TitlebarOptions {
                    title: Some("R-Code".into()),
                    appears_transparent: true,
                    traffic_light_position: None,
                }),
                window_decorations: Some(gpui::WindowDecorations::Client),
                window_min_size: Some(size(px(960.), px(640.))),
                app_id: Some("rcode-app".into()),
                ..Default::default()
            };
            if let Err(error) = cx.open_window(options, |window, cx| {
                window.set_window_title("R-Code");
                cx.new(|cx| app::Root::new(backend, window, cx))
            }) {
                eprintln!("rcode-app: could not open window: {error:#}");
            }
        });
    Ok(())
}

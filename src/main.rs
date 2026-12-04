#![cfg_attr(target_os = "windows", windows_subsystem = "windows")]
mod app;
mod protocol;
mod transport;

fn main() -> eframe::Result<()> {
    if std::env::args_os()
        .nth(1)
        .is_some_and(|arg| arg == "--bridge-stdio")
    {
        if let Err(message) = transport::bridge_stdio() {
            eprintln!("{message}");
            std::process::exit(1);
        }
        return Ok(());
    }

    let mut preview = false;
    for argument in std::env::args_os().skip(1) {
        if argument == "--preview" {
            preview = true;
        }
        if argument == "--version" || argument == "-V" {
            println!("OpenPulse5 {}", env!("CARGO_PKG_VERSION"));
            return Ok(());
        }
        if argument == "--help" || argument == "-h" {
            println!("OpenPulse5 {}\n\nUSAGE: openpulse5 [--preview | --version | --help]\n\nLaunch without options to open the desktop controller. Use --preview to explore without automatically looking for a speaker.", env!("CARGO_PKG_VERSION"));
            return Ok(());
        }
    }

    let icon =
        eframe::icon_data::from_png_bytes(include_bytes!("../assets/openpulse5-logo.png")).ok();
    let mut viewport = eframe::egui::ViewportBuilder::default()
        .with_title("OpenPulse5")
        .with_app_id("io.github.Andreas154.OpenPulse5")
        .with_inner_size([1056.0, 765.0])
        .with_min_inner_size([620.0, 565.0]);
    if let Some(icon) = icon {
        viewport = viewport.with_icon(icon);
    }
    eframe::run_native(
        "OpenPulse5",
        eframe::NativeOptions {
            viewport,
            ..Default::default()
        },
        Box::new(move |cc| {
            Ok(Box::new(if preview {
                app::OpenPulseApp::preview(cc)
            } else {
                app::OpenPulseApp::new(cc)
            }))
        }),
    )
}

#![cfg_attr(target_os = "windows", windows_subsystem = "windows")]
mod classic;
mod protocol;
mod transport;

fn main() -> gtk4::glib::ExitCode {
    if std::env::args_os()
        .nth(1)
        .is_some_and(|arg| arg == "--bridge-stdio")
    {
        return match transport::bridge_stdio() {
            Ok(()) => gtk4::glib::ExitCode::SUCCESS,
            Err(message) => {
                eprintln!("{message}");
                gtk4::glib::ExitCode::FAILURE
            }
        };
    }

    let mut preview = false;
    for argument in std::env::args_os().skip(1) {
        if argument == "--preview" {
            preview = true;
        }
        if argument == "--version" || argument == "-V" {
            println!("OpenPulse5 {}", env!("CARGO_PKG_VERSION"));
            return gtk4::glib::ExitCode::SUCCESS;
        }
        if argument == "--help" || argument == "-h" {
            println!(
                "OpenPulse5 {}\n\nUSAGE: openpulse5 [--preview | --version | --help]\n\n--preview starts without connecting to a speaker.",
                env!("CARGO_PKG_VERSION")
            );
            return gtk4::glib::ExitCode::SUCCESS;
        }
    }

    classic::run(preview)
}

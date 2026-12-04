#[cfg(not(any(target_os = "linux", target_os = "macos")))]
compile_error!("OpenPulse5 supports Linux and macOS.");
mod classic;
mod protocol;
mod transport;

fn main() -> gtk4::glib::ExitCode {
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

#![cfg_attr(all(windows, not(debug_assertions)), windows_subsystem = "windows")]
#[cfg(windows)]
mod ui;
fn main() {
    #[cfg(windows)]
    {
        if std::env::args().any(|a| a == "--version" || a == "--print-version") {
            println!("{}", env!("CARGO_PKG_VERSION"));
            return;
        }
        if std::env::args().any(|a| a == "--probe-rates") {
            std::process::exit(if book_resale_calculator::rates::fetch().is_ok() {
                0
            } else {
                1
            });
        }
        std::process::exit(ui::run());
    }
    #[cfg(not(windows))]
    eprintln!("The desktop calculator requires Windows; use index.html on other platforms.");
}

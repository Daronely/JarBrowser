#![cfg_attr(windows, windows_subsystem = "windows")]
#[cfg(windows)]
mod app;
#[cfg(windows)]
mod smoke;
mod storage;
#[cfg(windows)]
mod vault;

fn main() {
    #[cfg(windows)]
    {
        if std::env::args().nth(1).as_deref() == Some("--self-test") {
            if let Err(error) = smoke::run() {
                eprintln!("Self-test failed: {error}");
                std::process::exit(1);
            }
        } else {
            app::run();
        }
    }
    #[cfg(not(windows))]
    println!("JarBrowser is a Windows app. Use cargo test to verify portable storage logic.");
}

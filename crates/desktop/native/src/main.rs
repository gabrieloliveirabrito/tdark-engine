//! Native presentation milestone; this host deliberately has no Bevy dependency.
#[cfg(windows)]
mod win32;
fn main() {
    #[cfg(windows)]
    if let Err(error) = win32::run() {
        eprintln!("TDark nativo: {error}");
        std::process::exit(1);
    }
    #[cfg(not(windows))]
    {
        eprintln!("Apresentação nativa deste host implementada somente em Windows.");
        std::process::exit(1);
    }
}

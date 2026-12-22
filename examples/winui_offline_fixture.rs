#[cfg(windows)]
fn main() -> anyhow::Result<()> {
    let old_dir = std::env::current_dir()?;
    let dir = tempfile::tempdir()?;
    std::env::set_current_dir(dir.path())?;
    let result = zalo_rust::winui::run_offline_fixture();
    std::env::set_current_dir(old_dir)?;
    result
}

#[cfg(not(windows))]
fn main() {
    eprintln!("The offline WinUI fixture requires Windows.");
}

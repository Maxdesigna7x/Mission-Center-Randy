pub static VERSION: &str = "1.2.0-randy.6";
pub static GETTEXT_PACKAGE: &str = "mission-center-randy";
pub static APP_ID: &str = "io.github.Maxdesigna7x.MissionCenterRandy";

pub fn bundle() -> std::path::PathBuf {
    std::env::current_exe().expect("No se encontró el ejecutable")
        .parent().unwrap().to_path_buf()
}

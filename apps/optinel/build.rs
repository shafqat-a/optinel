include!("../../resources/windows/embed_app_resources.rs");

fn main() {
    embed_windows_resources(
        "../../resources/windows/optinel.ico",
        "Optinel",
        "Optinel - Database and Remote Operations",
    );
}

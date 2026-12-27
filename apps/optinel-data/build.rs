include!("../../resources/windows/embed_app_resources.rs");

fn main() {
    embed_windows_resources(
        "../../resources/windows/optinel-data.ico",
        "Optinel Data",
        "Optinel Data - Database Management",
    );
}

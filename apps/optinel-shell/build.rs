include!("../../resources/windows/embed_app_resources.rs");

fn main() {
    embed_windows_resources(
        "../../resources/windows/optinel-shell.ico",
        "Optinel Shell",
        "Optinel Shell - SSH, SFTP and Terminal",
    );
}

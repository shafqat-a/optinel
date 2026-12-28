#!/usr/bin/env bash
# Run the local UI suites with an empty profile, private bus and no network.
set -euo pipefail

script=$(realpath "$0")
root=$(dirname "$(dirname "$script")")
cd "$root"

if [[ ${1:-} != --isolate ]]; then
    for tool in bwrap xvfb-run xauth dbus-run-session; do
        command -v "$tool" >/dev/null || { echo "Missing $tool" >&2; exit 1; }
    done
    python3 -I scripts/test-brand.py
    export CARGO_HOME=${CARGO_HOME:-"$HOME/.cache/optinel-apple/cargo"}
    export CARGO_BUILD_JOBS=${CARGO_BUILD_JOBS:-3}
    export CARGO_TARGET_X86_64_UNKNOWN_LINUX_GNU_RUNNER="$script --isolate"
    exec cargo +1.97.0 --config .cargo/english.toml test --locked --lib \
        -p optinel_mikrotik -p optinel_passwords -p workspace_explorer -p x11_component -p one-core -p optinel_app \
        -p db -p sftp -p sftp_view -p shell_domain -p db_view -p terminal_view -p ssh -p connection_tunnel \
        -p app_kit -p connection-form -p remote_desktop -p ssh_form -p remote_desktop_view \
        -p domain_api -p terminal -p public_mcp -p extension-runtime -p universal-plugins \
        --features optinel_app/full-shell-layout-tests \
        --no-fail-fast
fi

binary=$(realpath "$2")
case ${binary##*/} in
    workspace_explorer-*)
        filters=(git::tests::)
        ;;
    x11_component-*)
        filters=(bundle::tests::)
        ;;
    optinel_passwords-*|optinel_mikrotik-*)
        filters=()
        ;;
    one_core-*)
        filters=(crypto:: key_storage:: storage::credential_vault storage::migration:: storage::master_key_rotation
            storage::models:: storage::cascade storage::repository::tests::sensitive_export llm::storage:: settings::tests::global_proxy_password
            cloud_sync::service:: cloud_sync::master_key_reencrypt:: cloud_sync::personal::webdav_secret cloud_sync::team_key_manager team_key_envelope_tests:: vpn_policy_is_preserved app_paths:: app_dirs:: previous_builtin_themes
            legacy_default_theme_pair themes::tests tab_container_layout_contract_tests tab_container::
            app_settings_default_to_open_sans app_settings_deserializes_font_defaults
            app_settings_apply_updates_theme_font_size app_settings_apply_scales_theme_font_size
            app_settings_apply_keeps_theme_font_size app_settings_keeps_grid_safe_custom_monospace_fonts)
        ;;
    ssh-*)
        filters=(vpn_needs_authorization connection_key::tests host_key::tests
            ppk::tests::converts_plain_ed25519_v3 public_key_line_for_ppk_file_reads_the_public_section_without_a_passphrase)
        ;;
    connection_tunnel-*)
        filters=(proxy_tests)
        ;;
    app_kit-*)
        filters=()
        ;;
    db-*)
        filters=(compare::data_paging::tests::)
        ;;
    sftp-*)
        filters=(server_copy_auth::tests:: server_copy_direct::tests::)
        ;;
    sftp_view-*)
        filters=(restored_manager_link ssh_config::tests)
        ;;
    shell_domain-*)
        filters=(tab_restore::tests remote_desktop_window::tests)
        ;;
    domain_api-*)
        filters=(identity::)
        ;;
    public_mcp-*)
        filters=(client_config:: discovery::)
        ;;
    extension_runtime-*)
        filters=(extension::manifest::shell_validation::tests:: extension::manifest::versioning:: extension::manifest::contributes::shell::)
        ;;
    universal_plugins-*)
        filters=(host_error:: nsh_host::grant::)
        ;;
    terminal-*)
        filters=(recording:: osc::tests)
        ;;
    connection_form-*)
        filters=(vpn:: credential::)
        ;;
    remote_desktop-*)
        filters=(backend_tests config::tests)
        ;;
    ssh_form-*)
        filters=(ssh_form_window::tests host_key_dialog::tests)
        ;;
    remote_desktop_view-*)
        filters=(remote_desktop_form:: view::routed:: rdp_disconnected_status_offers_manual_reconnect
            tab_title_uses_connection_name_and_duplicate_index)
        ;;
    terminal_view-*)
        filters=(workspace:: view::tests::capabilities:: view::tests::core:: view::tests::connection_status::
            sidebar::file_manager_panel::tests:: sidebar::server_monitor_panel::tests::
            terminal_settings_reads_font_family terminal_font_size_is_independent_of_interface_zoom)
        ;;
    db_view-*)
        filters=(database_view_plugin::tests connection_form_window::tests database_toolbar::tests database_tab::tests sql_editor_render_uses_cached_font
            table_render_uses_cached_preview_font)
        ;;
    optinel_app-*)
        filters=(mikrotik_tab:: vpn_tab:: navigation_applications::tests home_tab::tests::rendering chrome_palette::tests resource_mount::tests
            optinel_app::tests:: home::home_connection_quick_open::tests:: settings::appearance::tests
            credential_vault:: monitor_tab::tests team_tab::tests toolbox_tab::tests
            settings::provider_detail::tests settings::llm_providers_view::tests
            persistent_connection_sidebar::batch_toolbar::tests::
            persistent_connection_sidebar::tree::tests persistent_connection_sidebar::rows::tests
            home_tab::grid::tests home_tab::sidebar_navigation::layout_tests first_launch_uses_ninety_percent
            saved_window_size legacy_saved_window_size saved_window_bounds bounds_fit_display
            main_window_identifies_itself product_identities_are_distinct_windows
            standalone_products_only_enable quit_prompt_renders close_prompt_renders
            tray_initializes_after about_update_group manual_update_check_shows_progress
            sidebar_logo_is_embedded visual_layout_tests installed_system_fonts_keep_builtin_entries_first)
        ;;
    *) echo "Unexpected test binary" >&2; exit 1 ;;
esac

# Exercise GPUI's accessibility tree inside the tests, without a desktop screen reader.
exec env -i HOME=/home/test USER=test LANG=C.UTF-8 PATH=/usr/bin:/bin SHELL=/bin/bash \
    XDG_RUNTIME_DIR=/run/test XDG_SESSION_TYPE=x11 GDK_BACKEND=x11 \
    LIBGL_ALWAYS_SOFTWARE=1 LP_NUM_THREADS=2 NO_AT_BRIDGE=1 GPUI_A11Y_ACTIVE=1 \
    bwrap --new-session --unshare-all --die-with-parent \
    --ro-bind /usr /usr --ro-bind /etc /etc --ro-bind /sys /sys \
    --symlink usr/lib /lib --symlink usr/lib64 /lib64 --symlink usr/bin /bin --symlink usr/sbin /sbin \
    --proc /proc --dev /dev --tmpfs /tmp --tmpfs /run --perms 0700 --dir /run/test \
    --dir /var/tmp --ro-bind /var/cache/fontconfig /var/cache/fontconfig \
    --dir /home/test/.config/optinel --dir /home/test/.local/share/applications \
    --ro-bind "$root" "$root" --ro-bind "$binary" /opt/test.bin --chdir /home/test \
    xvfb-run -a -s "-screen 0 2048x1320x24 -nolisten tcp" \
    dbus-run-session -- /opt/test.bin --test-threads=1 "${filters[@]}"

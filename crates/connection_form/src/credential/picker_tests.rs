use gpui::{
    AppContext, Context, Entity, IntoElement, ParentElement, Render, TestAppContext, Window, div,
};
use gpui_component::{Root, Theme};
use one_core::storage::{CredentialReference, CredentialSummary};

use super::{
    CredentialCapabilities, CredentialField, CredentialPickerConfig, CredentialReferencePicker,
    CredentialSelectValue, create_credential_picker, create_credential_picker_with_summaries,
    reference_is_unavailable,
};

struct PickerTestRoot {
    picker: Entity<CredentialReferencePicker>,
}

impl Render for PickerTestRoot {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        div().child(self.picker.clone())
    }
}

fn summary() -> CredentialSummary {
    CredentialSummary {
        id: 42,
        link_mode: None,
        name: "Production".to_string(),
        username: Some("root".to_string()),
        has_password: true,
        has_private_key_path: true,
        has_private_key_content: false,
        has_passphrase: true,
        has_ssh_expect: false,
        sync_enabled: false,
        forward_to_agent: false,
        cloud_id: None,
        last_synced_at: None,
        team_id: None,
        owner_id: None,
        created_at: None,
        updated_at: None,
    }
}

fn with_picker(
    cx: &mut TestAppContext,
    build: impl FnOnce(&mut Window, &mut Context<PickerTestRoot>) -> Entity<CredentialReferencePicker>
    + 'static,
) -> Entity<PickerTestRoot> {
    let mut form = None;
    cx.update(|cx| {
        cx.set_global(Theme::default());
        cx.open_window(Default::default(), |window, cx| {
            let entity = cx.new(|cx| PickerTestRoot {
                picker: build(window, cx),
            });
            form = Some(entity.clone());
            cx.new(|cx| Root::new(entity, window, cx))
        })
        .expect("test window opens");
    });
    form.expect("picker root created")
}

#[gpui::test]
fn picker_without_global_storage_is_safe(cx: &mut TestAppContext) {
    let form = with_picker(cx, |window, cx| {
        create_credential_picker(
            CredentialPickerConfig::new("credential-test", CredentialCapabilities::login()),
            window,
            cx,
        )
    });

    cx.update(|cx| {
        let picker = form.read(cx).picker.read(cx);
        assert_eq!(None, picker.selected_reference());
        assert_eq!(CredentialSelectValue::Manual, picker.selected_value());
    });
}

#[gpui::test]
fn only_interactive_pickers_offer_external_credentials(cx: &mut TestAppContext) {
    for interactive in [false, true] {
        let form = with_picker(cx, move |window, cx| {
            let mut login = summary();
            login.link_mode = Some(optinel_passwords::Mode::Login);
            let config = CredentialPickerConfig::new("test", CredentialCapabilities::login());
            create_credential_picker_with_summaries(
                if interactive {
                    config.allow_password_manager()
                } else {
                    config
                },
                vec![login],
                window,
                cx,
            )
        });
        cx.update(|cx| {
            let picker = form.read(cx).picker.read(cx);
            assert_eq!(picker.summaries.len(), usize::from(interactive));
        });
    }
}

#[gpui::test]
fn picker_filters_by_provider_or_name_and_keeps_the_credential_id(cx: &mut TestAppContext) {
    use gpui_component::{IndexPath, select::SelectDelegate};

    let window = cx.add_empty_window();
    window.update(|window, cx| {
        let mut linked = summary();
        linked.id = 71;
        linked.name = "Private desktop".into();
        linked.link_mode = Some(optinel_passwords::Mode::Login);
        linked.cloud_id = Some("local-lastpass-test".into());
        let mut items: super::picker::PickerItems = super::credential_select_items(
            &[summary(), linked],
            CredentialCapabilities::login(),
            None,
        )
        .into();
        for query in ["dEsKtop", "LastPass"] {
            items.perform_search(query, window, cx).detach();
            assert_eq!(items.items_count(0), 1);
            let entry = items.item(IndexPath::new(0)).unwrap();
            assert_eq!(entry.value(), &CredentialSelectValue::Credential(71));
        }
        items.perform_search("no such entry", window, cx).detach();
        assert_eq!(items.items_count(0), 0);
        items.perform_search("", window, cx).detach();
        assert_eq!(items.items_count(0), 3);
    });
}

#[gpui::test]
fn picker_selection_and_fields_follow_the_reference_contract(cx: &mut TestAppContext) {
    let form = with_picker(cx, |window, cx| {
        create_credential_picker_with_summaries(
            CredentialPickerConfig::new("credential-test", CredentialCapabilities::all()),
            vec![summary()],
            window,
            cx,
        )
    });

    cx.update(|cx| {
        let picker = form.read(cx).picker.clone();
        picker.update(cx, |picker, cx| {
            picker.select_value(CredentialSelectValue::Credential(42), cx);
        });
        let picker = form.read(cx).picker.read(cx);
        assert!(picker.field_referenced(CredentialField::Username));
        assert!(picker.field_referenced(CredentialField::Password));
        assert!(!picker.field_referenced(CredentialField::PrivateKey));
        assert!(!picker.field_referenced(CredentialField::Passphrase));
    });
}

#[gpui::test]
fn selecting_manual_clears_the_whole_reference(cx: &mut TestAppContext) {
    let form = with_picker(cx, |window, cx| {
        create_credential_picker_with_summaries(
            CredentialPickerConfig::new("credential-test", CredentialCapabilities::login()),
            vec![summary()],
            window,
            cx,
        )
    });

    cx.update(|cx| {
        let picker = form.read(cx).picker.clone();
        picker.update(cx, |picker, cx| {
            picker.select_value(CredentialSelectValue::Credential(42), cx);
            picker.select_value(CredentialSelectValue::Manual, cx);
        });
        let picker = form.read(cx).picker.read(cx);
        assert_eq!(None, picker.selected_reference());
        assert_eq!(CredentialSelectValue::Manual, picker.selected_value());
    });
}

#[gpui::test]
fn capability_changes_normalize_existing_references(cx: &mut TestAppContext) {
    let reference = CredentialReference {
        credential_id: 42,
        credential_cloud_id: None,
        username: true,
        password: true,
        private_key: false,
        passphrase: false,
    };
    let form = with_picker(cx, move |window, cx| {
        create_credential_picker_with_summaries(
            CredentialPickerConfig::new("credential-test", CredentialCapabilities::all())
                .reference(Some(reference)),
            vec![summary()],
            window,
            cx,
        )
    });

    cx.update(|cx| {
        let picker = form.read(cx).picker.clone();
        picker.update(cx, |picker, cx| {
            picker.set_capabilities_without_window(CredentialCapabilities::private_key(), cx);
        });
        let picker = form.read(cx).picker.read(cx);
        assert!(!picker.field_referenced(CredentialField::Password));
        assert!(picker.field_referenced(CredentialField::PrivateKey));
    });
}

#[test]
fn picker_source_never_reads_plaintext_credentials() {
    let source = concat!(include_str!("picker.rs"), include_str!("repository.rs"),);

    assert!(source.contains("list_summaries"));
    assert!(!source.contains("get_plaintext"));
}

#[test]
fn missing_local_reference_is_reported_as_unavailable() {
    let reference = CredentialReference {
        credential_id: 99,
        credential_cloud_id: None,
        username: true,
        password: true,
        private_key: false,
        passphrase: false,
    };

    assert!(reference_is_unavailable(&reference, &[summary()]));
}

#[test]
fn missing_cloud_reference_does_not_match_a_colliding_local_id() {
    let reference = CredentialReference {
        credential_id: 42,
        credential_cloud_id: Some("missing-cloud-id".to_string()),
        username: true,
        password: true,
        private_key: false,
        passphrase: false,
    };

    assert!(reference_is_unavailable(&reference, &[summary()]));
}

#[test]
fn matching_cloud_reference_is_available() {
    let mut matching = summary();
    matching.cloud_id = Some("credential-cloud-id".to_string());
    let reference = CredentialReference {
        credential_id: 900,
        credential_cloud_id: matching.cloud_id.clone(),
        username: true,
        password: true,
        private_key: false,
        passphrase: false,
    };

    assert!(!reference_is_unavailable(&reference, &[matching]));
}

#[test]
fn picker_render_warns_when_the_referenced_keychain_item_is_unavailable() {
    let source = include_str!("render.rs");

    assert!(source.contains("reference_is_unavailable"));
    assert!(source.contains("Credential.reference_unavailable"));
}

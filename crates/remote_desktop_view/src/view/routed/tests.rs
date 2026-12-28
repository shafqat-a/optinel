use super::*;
use one_core::storage::{RemoteDesktopParams, RemoteDesktopProtocol as StoredProtocol};

fn config(route: Route) -> RemoteDesktopViewConfig {
    let params = RemoteDesktopParams {
        network_route: route,
        protocol: StoredProtocol::Rdp,
        host: "10.20.0.12".into(),
        port: 3389,
        username: None,
        password: None,
        credential_reference: None,
        domain: None,
        read_only: false,
        audio_playback: false,
        proxy: None,
        backend_preference: Default::default(),
        rdp: None,
    };
    RemoteDesktopViewConfig {
        connection: StoredConnection::new_remote_desktop("Office".into(), params.clone(), None),
        options: RemoteDesktopConnectionOptions::from_storage_params(params),
        tab_index: Some(1),
        title: "Office".into(),
    }
}

const EAST: &str = "506e764e-426e-45b6-91c5-4520b2b80add";
const WEST: &str = "6ef4cbeb-5866-47bc-8386-fbb406d50f79";

fn session(ticket: &str, required: Option<&str>) -> Route {
    Route::Session {
        ticket: ticket.parse().unwrap(),
        required: required.map(|id| id.parse().unwrap()),
    }
}

#[test]
fn reopen_drops_stale_tickets_and_preserves_ask_or_required() {
    for route in [session(EAST, None), session(EAST, Some(WEST))] {
        let old = config(route);
        let temporary = for_reopen(&old.options, old.connection).unwrap();
        assert_eq!(temporary.network_route().unwrap(), route.saved());
        let saved = config(route.saved());
        let fresh = for_reopen(&old.options, saved.connection).unwrap();
        assert_eq!(fresh.network_route().unwrap(), route.saved());
        assert!(fresh.network_route().unwrap().ticket().is_none());
    }
}

#[test]
fn reopening_a_restored_desktop_cannot_skip_or_change_its_rule() {
    for saved in [Route::Ask, Route::Require(EAST.parse().unwrap())] {
        let old = config(saved);
        assert_eq!(route(&old.options), saved);
        assert!(for_reopen(&old.options, old.connection).is_ok());
        assert!(for_reopen(&old.options, config(Route::System).connection).is_err());
        assert!(
            for_reopen(
                &old.options,
                config(Route::Require(WEST.parse().unwrap())).connection
            )
            .is_err()
        );
        assert!(for_reopen(&config(Route::System).options, config(saved).connection).is_err());
    }
}

#[test]
fn a_different_peer_or_a_broken_saved_connection_is_rejected() {
    let old = config(Route::Ask);
    let mut edited = old.connection.clone();
    edited.params = edited.params.replace("10.20.0.12", "10.20.0.13");
    assert!(for_reopen(&old.options, edited.clone()).is_err());
    edited.params.clear();
    assert!(for_reopen(&old.options, edited).is_err());
    let mut different_type = old.connection;
    different_type.connection_type = ConnectionType::Vnc;
    assert!(for_reopen(&old.options, different_type).is_err());
}

#[test]
fn fullscreen_windows_are_scoped_to_the_authorized_desktop_session() {
    let first = config(session(EAST, None));
    let second = config(session(WEST, None));
    assert_eq!(first.options.destination, second.options.destination);
    assert_ne!(first.popup_key(), second.popup_key());
    assert_eq!(first.popup_key(), first.clone().popup_key());
    let plain = config(Route::System);
    assert_eq!(plain.popup_title(), "Office");
    assert_eq!(plain.popup_key(), "remote-desktop:10.20.0.12:3389");
    assert!(for_reopen(&plain.options, plain.connection).is_ok());
}

#[test]
fn saved_reconnect_source_keeps_only_the_id_for_lookup() {
    let mut saved = config(Route::Ask).connection;
    saved.id = Some(53);
    assert!(matches!(Source::new(saved), Source::Saved(53)));
    assert!(matches!(
        Source::new(config(Route::Ask).connection),
        Source::Temporary(_)
    ));
}

#[test]
fn linked_reconnect_requires_the_original_desktop_protocol() {
    for id in ["1password", "lastpass"] {
        for protocol in [StoredProtocol::Rdp, StoredProtocol::Vnc] {
            let mut params = config(Route::System)
                .connection
                .to_remote_desktop_params()
                .unwrap();
            params.protocol = protocol;
            params.credential_reference = Some(one_core::storage::CredentialReference {
                credential_id: 4,
                credential_cloud_id: Some(format!("local-{id}-example")),
                username: true,
                password: true,
                private_key: false,
                passphrase: false,
            });
            let options = RemoteDesktopConnectionOptions::from_storage_params(params.clone());
            let mut saved = StoredConnection::new_remote_desktop("Linked".into(), params, None);
            saved.id = Some(97);
            assert!(matches!(Source::new(saved.clone()), Source::Linked(97)));
            assert!(for_reopen(&options, saved.clone()).is_ok());
            saved.connection_type = if saved.connection_type == ConnectionType::Rdp {
                ConnectionType::Vnc
            } else {
                ConnectionType::Rdp
            };
            assert!(for_reopen(&options, saved).is_err());
        }
    }
}

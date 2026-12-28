"""Start and stop NetworkManager VPNs, including desktop authentication."""
from gi.repository import Gio


def fail_reason(active):
    names=NM.ActiveConnectionStateReason
    return {names.NO_SECRETS:"VPN sign-in needs credentials or a running secret agent.",
            names.LOGIN_FAILED:"VPN sign-in was declined. Check your credentials.",
            names.CONNECT_TIMEOUT:"The VPN gateway timed out.",
            names.IP_CONFIG_INVALID:"The provider did not assign a usable tunnel address.",
            names.SERVICE_START_FAILED:"The NetworkManager VPN provider failed to start.",
            names.USER_DISCONNECTED:"The VPN connection was cancelled.",
            names.DEVICE_DISCONNECTED:"The network device disconnected."}.get(
                active.get_state_reason(),"NetworkManager could not open this VPN. Check the gateway, credentials and provider.")


def stop(client,p,active=None,expected=None):
    require(p["kind"] not in MANAGED, "Disconnect this VPN in its own client.")
    if p.get("external"):
        return stop_linked(client, p, expected)
    active=active or active_for(client,p)
    if not active:
        return
    require(active.get_uuid()==activation_id(p) and active.get_id().startswith(("Optinel · ", "Navop · ")) and
            provider_of(active.get_connection())==service(p),"Optinel did not start this VPN.")
    deactivate(client, active)


def l2tp_owner(client):
    try:
        owner = client.get_dbus_connection().call_sync(
            "org.freedesktop.DBus", "/org/freedesktop/DBus", "org.freedesktop.DBus",
            "GetNameOwner", GLib.Variant("(s)", ("org.freedesktop.NetworkManager.l2tp",)),
            None, Gio.DBusCallFlags.NONE, 250, None)
        return owner.unpack()[0]
    except GLib.Error:
        return None


def deactivate(client, active):
    owner = l2tp_owner(client) if provider_of(active.get_connection()) == "l2tp" else None
    loop=GLib.MainLoop()
    done=[]
    def finish(client,result,unused):
        try:
            done.append(client.deactivate_connection_finish(result))
        except GLib.Error:
            pass
        loop.quit()
    client.deactivate_connection_async(active,None,finish,None)
    GLib.timeout_add_seconds(12,lambda:loop.quit())
    loop.run()
    require(done and done[0],"NetworkManager could not disconnect this VPN. Check its state.")
    # NM can acknowledge the stop while the old L2TP helper still owns its
    # D-Bus name. Wait briefly for that instance to retire before offering Retry.
    deadline = time.monotonic() + 2
    while owner and time.monotonic() < deadline and l2tp_owner(client) == owner:
        time.sleep(0.04)


def require_unused_table(table):
    for family in ("-4", "-6"):
        for entries in (ip_json(family, "rule", "show"), ip_json(family, "route", "show", "table", "all")):
            require(not any(str(item.get("table")) == str(table) for item in entries),
                    "This VPN’s private routing table is already in use.")


def start(client,p,secrets):
    require(p["kind"] not in MANAGED, "Start this VPN in its own client.")
    if p.get("external"):
        return start_linked(client, p)
    if active_for(client,p):
        return
    require(not client.get_connection_by_uuid(activation_id(p)),
            "A stale NetworkManager record still exists. Wait for it to close and retry.")
    provider=service(p)
    if p["kind"] == "ikev2":
        require(isolated_ike(), "Enable isolated strongSwan routing or link an existing IKEv2 VPN.")
    require(provider in status(client,[])["available"],"Install the specified NetworkManager VPN provider.")
    with tempfile.TemporaryDirectory(prefix="optinel-vpn-",dir=GLib.get_user_runtime_dir()) as tmp:
        conn=build(p,secrets,Path(tmp))
        table=conn.get_setting_ip4_config().get_route_table()
        require_unused_table(table)
        if provider == "openconnect" and p["auth"] in ("ask", "keychain"):
            sign_in(p, conn.get_setting_vpn(), secrets)
        return activate(client,p,conn)


def await_tunnel(profile, active):
    # The D-Bus activation signal can arrive before the address and link updates.
    deadline = time.monotonic() + 2
    context = GLib.MainContext.default()
    while active.get_state() == NM.ActiveConnectionState.ACTIVATED:
        try:
            return observe(profile, active, ip_json("address", "show"))
        except ProfileError:
            if time.monotonic() >= deadline:
                raise
            time.sleep(0.08)
            while context.pending():
                context.iteration(False)
    raise ProfileError(fail_reason(active))


def activate(client,p,conn):
    loop=GLib.MainLoop()
    started, finished, errors = [], [], []
    linked = bool(p.get("external"))

    def changed(active,*_):
        state=active.get_state()
        if state==NM.ActiveConnectionState.ACTIVATED:
            finished.append(True)
            loop.quit()
        elif state in (NM.ActiveConnectionState.DEACTIVATING,NM.ActiveConnectionState.DEACTIVATED):
            errors.append(fail_reason(active))
            loop.quit()

    def ready(client,result,unused):
        try:
            if linked:
                active = client.activate_connection_finish(result)
            else:
                active, _ = client.add_and_activate_connection2_finish(result)
            started.append(active)
            active.connect("notify::state",changed)
            changed(active)
        except GLib.Error:
            errors.append("NetworkManager refused the VPN. Check the provider, the network and local permissions.")
            loop.quit()

    if linked:
        client.activate_connection_async(conn, None, None, None, ready, None)
    else:
        options = GLib.Variant("a{sv}", {"persist":GLib.Variant("s","volatile")})
        client.add_and_activate_connection2(conn,None,None,options,None,ready,None)
    GLib.timeout_add_seconds(100,lambda:loop.quit())
    loop.run()
    if not finished:
        if started and not errors:
            if linked:
                stop_linked(client, p, linked_token(client, started[0]))
            else:
                stop(client,p,started[0])
        raise ProfileError(errors[0] if errors else "VPN sign-in timed out. Try again.")
    try:
        await_tunnel(p, started[0])
    except Exception:
        # A system VPN may still serve other applications. The status row
        # reports a blocked route and lets the user explicitly disconnect it.
        if not linked:
            stop(client,p,started[0])
        raise

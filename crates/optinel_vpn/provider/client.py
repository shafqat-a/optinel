"""NetworkManager operations. External profiles are always read-only."""
import subprocess
import tempfile
import time


def is_tunnel(link):
    kind=link.get("linkinfo",{}).get("info_kind","")
    return kind in ("wireguard","tun","xfrm","ovpn","ovpn-dco") or link.get("link_type")=="ppp"


def ip_json(*args):
    data=subprocess.run(["/usr/sbin/ip","-j","-d",*args],capture_output=True,timeout=3,check=True)
    return json.loads(data.stdout)


def provider_of(setting):
    if not setting:
        return None
    if setting.get_connection_type()=="wireguard":
        return "wireguard"
    vpn=setting.get_setting_vpn()
    if vpn:
        return vpn.get_service_type().split(".")[-1]
    return None


def active_for(client,p):
    uid=activation_id(p)
    return next((a for a in client.get_active_connections() if a.get_uuid()==uid),None)


def observe(p,active,links):
    require(provider_of(active.get_connection())==service(p), "This connection no longer matches its VPN type.")
    configs=[c for c in (active.get_ip4_config(),active.get_ip6_config()) if c]
    addresses={addr.get_address() for config in configs for addr in config.get_addresses()}
    devices={dev.get_ip_iface() for dev in active.get_devices()}
    if p["kind"]=="wire_guard":
        settings=active.get_connection()
        for ip in (settings.get_setting_ip4_config(),settings.get_setting_ip6_config()):
            if ip:
                addresses.update(ip.get_address(i).get_address() for i in range(ip.get_num_addresses()))
    matches=[]
    for link in links:
        if not is_tunnel(link) or "UP" not in link.get("flags",[]):
            continue
        name=link["ifname"]
        kind=link.get("linkinfo",{}).get("info_kind")
        if (kind=="wireguard") != (p["kind"]=="wire_guard"):
            continue
        if kind in ("ovpn", "ovpn-dco") and p["kind"] != "open_vpn":
            continue
        if not p.get("external") and device_name(p) and name!=device_name(p):
            continue
        if p["kind"]=="wire_guard" and name not in devices:
            continue
        if not addresses.intersection(a.get("local") for a in link.get("addr_info",[])):
            continue
        matches.append(link)
    require(len(matches)==1, "No unique active tunnel device matches the VPN. Check the provider or reconnect.")
    device=matches[0]
    dns=parts(p["dns"]) or [addr for config in configs for addr in config.get_nameservers()]
    return {"activation":active.get_path(),"interface":device["ifname"],
            "index":device["ifindex"],"dns":dns}


def status(client,profiles):
    available=sorted({p.get_service().split(".")[-1] for p in NM.VpnPluginInfo.list_load()} | {"wireguard"})
    existing=[]
    managed={activation_id(p) for p in profiles if not p.get("external")}
    for conn in client.get_connections():
        kind=provider_of(conn)
        if kind and conn.get_uuid() not in managed and not conn.get_id().startswith(("Optinel · ", "Navop · ")):
            existing.append({"uuid":conn.get_uuid(),"provider":kind,"name":conn.get_id()})
    rows={}
    links=ip_json("address","show") if profiles else []
    for p in profiles:
        active=active_for(client,p)
        if not active:
            continue
        value={"state":"starting"}
        state=active.get_state()
        if state==NM.ActiveConnectionState.ACTIVATED:
            try:
                value.update(observe(p,active,links))
                value["state"]="up"
            except ProfileError as error:
                value={"state":"unusable","reason":str(error)}
        elif state in (NM.ActiveConnectionState.DEACTIVATED,NM.ActiveConnectionState.DEACTIVATING):
            value={"state":"stopping"}
        rows[p["id"]]=value
    return {"available":available,"existing":existing,"rows":rows}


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


def stop(client,p,active=None):
    require(not p.get("external"),"Disconnect this linked VPN in the system network settings.")
    active=active or active_for(client,p)
    if not active:
        return
    require(active.get_uuid()==activation_id(p) and active.get_id().startswith(("Optinel · ", "Navop · ")) and
            provider_of(active.get_connection())==service(p),"Optinel did not start this VPN.")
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


def start(client,p,secrets):
    require(not p.get("external"),"Start this linked VPN in the system network settings.")
    if active_for(client,p):
        return
    require(not client.get_connection_by_uuid(activation_id(p)),
            "A stale NetworkManager record still exists. Wait for it to close and retry.")
    provider=service(p)
    require(provider in status(client,[])["available"],"Install the specified NetworkManager VPN provider.")
    with tempfile.TemporaryDirectory(prefix="optinel-vpn-",dir=GLib.get_user_runtime_dir()) as tmp:
        conn=build(p,secrets,Path(tmp))
        table=conn.get_setting_ip4_config().get_route_table()
        for family in ("-4","-6"):
            require(not any(str(x.get("table"))==str(table) for x in ip_json(family,"rule","show")),
                    "This VPN’s private routing table is already in use.")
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
    options=GLib.Variant("a{sv}",{"persist":GLib.Variant("s","volatile")})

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
            active,_=client.add_and_activate_connection2_finish(result)
            started.append(active)
            active.connect("notify::state",changed)
            changed(active)
        except GLib.Error:
            errors.append("NetworkManager refused the VPN. Check the provider, the network and local permissions.")
            loop.quit()

    client.add_and_activate_connection2(conn,None,None,options,None,ready,None)
    GLib.timeout_add_seconds(100,lambda:loop.quit())
    loop.run()
    if not finished:
        if started and not errors:
            stop(client,p,started[0])
        raise ProfileError(errors[0] if errors else "VPN sign-in timed out. Try again.")
    try:
        await_tunnel(p, started[0])
    except Exception:
        stop(client,p,started[0])
        raise

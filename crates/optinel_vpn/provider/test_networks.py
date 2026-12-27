"""Test managed networks using only synthetic CLI responses, never a live daemon."""
import types
import unittest
from pathlib import Path
from unittest.mock import patch

adapter = types.ModuleType("adapter")
adapter.__file__ = str(Path(__file__).with_name("test_provider.py"))
exec(Path(adapter.__file__).read_text(), vars(adapter))


def link(name, address, mode="tun"):
    return dict(ifname=name, ifindex=12, flags=["UP"], addr_info=[dict(local=address)],
                address="56:01:02:03:04:05", linkinfo={"info_kind": "tun", "info_data": {"type": mode}})


class Networks(unittest.TestCase):
    def setUp(self):
        self.tailscale = {"BackendState":"Running", "CurrentTailnet":{
            "Name": "demo.example", "MagicDNSSuffix":"lab.ts.net"},
            "Self":{"Online":True, "TailscaleIPs":["100.84.0.1"], "HostName":"desktop",
                    "ID":"node-a", "DNSName":"desktop.lab.ts.net."}}
        self.network = {"id":"8056c2e21c000001", "portDeviceName":"zt0123", "status":"OK",
                        "mac":"56:01:02:03:04:05", "assignedAddresses":["10.24.9.1/16"]}
        self.node = {"address":"1234abc456","online":True}

    def read(self, p, devices):
        records = {"status":self.tailscale, "info":self.node, "listnetworks":[self.network]}
        with patch.object(adapter, "network_info", side_effect=lambda _, what: records[what]):
            return adapter.managed_status(p, devices)

    def test_tailnet_device_and_identity_must_all_match(self):
        p = adapter.sample("tailscale")
        p.update(gateway="demo.example", identity="desktop")
        tun = link("tailscale0", "100.84.0.1")
        row = self.read(p, [tun])
        self.assertEqual(row["state"], "up")
        self.assertEqual(row["interface"], "tailscale0")
        self.assertEqual(row["dns"], ["10.24.0.53"])
        for change in (dict(gateway="wrong.org"), dict(identity="wronghost")):
            self.assertNotEqual(self.read(dict(p, **change), [tun])["state"], "up")
        self.assertEqual(self.read(dict(p, gateway="LAB.ts.net"), [tun])["state"], "up")
        self.tailscale["Self"]["ID"] = "node-b"
        self.assertNotEqual(self.read(p, [tun])["activation"], row["activation"])
        self.tailscale["BackendState"] = "NeedsLogin"
        self.assertNotEqual(self.read(p, [tun])["state"], "up")

    def test_unusable_devices_never_authorize_a_route(self):
        p = adapter.sample("tailscale")
        p.update(gateway="demo.example")
        tun = link("tailscale0", "100.84.0.1")
        for devices in ([], [tun, dict(tun, ifname="tun1")], [dict(tun, flags=[])],
                        [dict(tun, linkinfo={"info_kind":"ether"})], [link("tun0", "10.2.0.1")],
                        [link("tailscale0","100.84.0.1","tap")]):
            self.assertNotEqual(self.read(p, devices)["state"], "up")

    def test_zerotier_requires_approved_network_and_local_node(self):
        p = adapter.sample("zero_tier")
        p.update(gateway=self.network["id"], identity=self.node["address"])
        tap = link("zt0123", "10.24.9.1", "tap")
        self.assertEqual(self.read(p, [tap])["state"], "up")
        for target in (dict(tap, ifname="zt0001"), dict(tap, address="00:11:22:33:44:55"),
                       dict(tap, flags=[]), link("zt0123","10.24.8.7","tap")):
            self.assertNotEqual(self.read(p, [target])["state"], "up")
        for change in (dict(identity="abcdef1234"), dict(gateway="8056c2e21c000000")):
            self.assertNotEqual(self.read(dict(p, **change), [tap])["state"], "up")
        self.node["online"] = False
        self.assertNotEqual(self.read(p, [tap])["state"], "up")
        self.node["online"] = True
        self.network["status"] = "ACCESS_DENIED"
        self.assertNotEqual(self.read(p, [tap])["state"], "up")

    def test_query_failure_does_not_affect_other_tunnels(self):
        p = adapter.sample("tailscale")
        p.update(gateway="demo.example",identity="desktop")
        q = adapter.sample("zero_tier")
        q.update(gateway=self.network["id"])
        dev = link("tailscale0","100.84.0.1")
        def read(kind, action):
            if kind == "tailscale":
                return self.tailscale
            raise adapter.ProfileError("Offline.")
        with patch.object(adapter, "network_info", side_effect=read), \
             patch.object(adapter, "ip_json", return_value=[dev]):
            report = adapter.status(None, [p, q, adapter.sample("wire_guard")])
            self.assertEqual(report["rows"][p["id"]]["state"], "up")
            self.assertEqual(report["rows"][q["id"]]["state"], "unavailable")
            self.assertNotIn("wireguard", report["available"])

    def test_managed_connections_cannot_change_system_membership(self):
        from unittest.mock import Mock
        for kind in ("tailscale", "zero_tier"):
            client = Mock()
            client.get_active_connections.return_value = []
            client.get_connections.return_value = []
            client.get_connection_by_uuid.return_value = None
            p = adapter.sample(kind)
            with self.assertRaises(adapter.ProfileError):
                adapter.start(client, p, {})
            with self.assertRaises(adapter.ProfileError):
                adapter.stop(client, p)
            self.assertEqual(client.mock_calls, [])


class Isolation(unittest.TestCase):
    def test_password_sign_in_maps_gateway_and_realm_to_the_client(self):
        from tempfile import TemporaryDirectory
        with TemporaryDirectory() as tmp:
            for kind, proto in (("pulse","pulse"), ("global_protect","gp"), ("fortinet","fortinet"),
                                ("any_connect","anyconnect"), ("open_connect","nc"), ("open_connect","f5")):
                p = dict(adapter.sample(kind), protocol=proto, identity="East", username="user")
                vpn = adapter.build(p, {}, Path(tmp)).get_setting_vpn()
                with patch.object(adapter.subprocess, "run", return_value=adapter.subprocess.CompletedProcess(
                        [], 1, b"", b"")) as client:
                    with self.assertRaisesRegex(adapter.ProfileError, "Desktop sign-in"):
                        adapter.sign_in(p, vpn, {"primary": "test"})
                    args = client.call_args.args[0]
                    self.assertIn("--protocol=" + proto, args)
                    if proto == "fortinet":
                        self.assertEqual(args[-1], p["gateway"] + "/East")
                    else:
                        self.assertIn("--authgroup=East", args)
                        self.assertEqual(args[-1], p["gateway"])

    def test_linked_enterprise_vpns_must_match_their_selected_protocol(self):
        from tempfile import TemporaryDirectory
        from unittest.mock import Mock
        with TemporaryDirectory() as tmp:
            forti = dict(adapter.sample("fortinet"), auth="provider")
            generic = dict(forti, kind="open_connect", external=forti["id"])
            wrong = dict(forti, kind="global_protect")
            conn = adapter.build(forti, {}, Path(tmp))
            self.assertTrue(adapter.matches_provider(forti, conn))
            self.assertTrue(adapter.matches_provider(generic, conn))
            self.assertFalse(adapter.matches_provider(wrong, conn))
            active = Mock()
            active.get_connection.return_value = conn
            with self.assertRaisesRegex(adapter.ProfileError, "VPN type"):
                adapter.observe(wrong, active, [])
            conn.get_setting_vpn().remove_data_item("protocol")
            self.assertFalse(adapter.matches_provider(forti, conn))
            self.assertTrue(adapter.matches_provider(dict(forti, kind="any_connect"), conn))

    def test_sstp_stages_the_server_ca_in_a_private_file_and_enables_sni(self):
        from tempfile import TemporaryDirectory
        with TemporaryDirectory() as tmp:
            folder = Path(tmp)
            ca = folder / "Agency (test).pem"
            ca.write_text("-----BEGIN CERTIFICATE-----\nSAMPLE\n-----END CERTIFICATE-----\n")
            p = dict(adapter.sample("sstp"), gateway="gateway.example:11443", ca=str(ca))
            vpn = adapter.build(p, {"primary":"fixture"}, folder).get_setting_vpn()
            self.assertEqual(vpn.get_data_item("tls-ext"), "yes")
            self.assertIsNone(vpn.get_data_item("ignore-cert-warn"))
            self.assertIsNone(vpn.get_data_item("tls-ca-cert"))
            staged = Path(vpn.get_data_item("ca-cert"))
            self.assertEqual(staged.parent, folder)
            self.assertNotEqual(staged, ca)
            self.assertEqual(staged.read_bytes(), ca.read_bytes())
            self.assertEqual(staged.stat().st_mode & 0o777, 0o600)
            self.assertRegex(str(staged), r"^/[A-Za-z0-9_./-]+$")

    def test_private_table_cannot_reuse_existing_rules_or_routes(self):
        def inspect(family, kind, *_):
            if (family, kind) == occupied:
                return [{"table": "61432"}]
            return [{"table": "main"}]
        with patch.object(adapter, "ip_json", side_effect=inspect):
            for occupied in (("-4","rule"), ("-6","rule"), ("-4","route"), ("-6","route")):
                with self.assertRaises(adapter.ProfileError):
                    adapter.require_unused_table(61432)
                adapter.require_unused_table(61431)

    def test_ikev2_route_installation_must_be_explicitly_disabled(self):
        from tempfile import TemporaryDirectory
        import os
        content = """charon-nm {
    install_routes = no
    plugins {
        kernel-netlink {
            install_routes_xfrmi = no
        }
    }
}
"""
        with TemporaryDirectory() as tmp:
            root = Path(tmp)
            conf = root / "strongswan.conf"
            conf.write_text("include strongswan.d/*.conf\n")
            folder = root / "strongswan.d"
            folder.mkdir(mode=0o755)
            conf.chmod(0o644)
            snippet = folder / "zz-optinel.conf"
            self.assertFalse(adapter.isolated_ike(root, os.getuid()))
            snippet.write_text(content)
            snippet.chmod(0o644)
            self.assertTrue(adapter.isolated_ike(root, os.getuid()))
            self.assertFalse(adapter.isolated_ike(root, os.getuid() + 1))
            snippet.chmod(0o666)
            self.assertFalse(adapter.isolated_ike(root, os.getuid()))
            snippet.chmod(0o644)
            snippet.write_text(content.replace("no", "yes"))
            self.assertFalse(adapter.isolated_ike(root, os.getuid()))
            snippet.write_text(content)
            conf.write_text("# include strongswan.d/*.conf\n")
            self.assertFalse(adapter.isolated_ike(root, os.getuid()))
            conf.write_text("include strongswan.d/*.conf\n")
            (folder / "zzz-later.conf").touch()
            self.assertFalse(adapter.isolated_ike(root, os.getuid()))

    def test_only_kernel_link_local_may_be_outside_the_private_ike_table(self):
        link_local = {"dev": "xfrm7", "dst": "fe80::/64", "protocol": "kernel", "table": "main"}
        routes = [link_local, {"dev": "xfrm7", "dst": "10.20.0.0/16", "table": "71"}]
        with patch.object(adapter, "ip_json", side_effect=lambda family, *_: routes if family == "-6" else []):
            adapter.check_ike_routes("xfrm7", "71")
            for dst in ("default", "10.20.0.0/16", "fd00::/64"):
                routes.append(dict(link_local, dst=dst, table="210"))
                with self.assertRaises(adapter.ProfileError):
                    adapter.check_ike_routes("xfrm7", "71")
                routes.pop()

    def test_ike_selectors_only_cover_reviewed_networks(self):
        from tempfile import TemporaryDirectory
        p = adapter.sample("ikev2")
        p["networks"] = "10.24.5.4/16, fd00::/64"
        with TemporaryDirectory() as tmp:
            vpn = adapter.build(p, {"primary":"fixture"}, Path(tmp)).get_setting_vpn()
            self.assertEqual(vpn.get_data_item("remote-ts"), "10.24.0.0/16;fd00::/64")


if __name__ == "__main__":
    unittest.main()

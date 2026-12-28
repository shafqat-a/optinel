"""Pure parsing and libnm validation. No host settings, bus or sockets."""
import base64
from pathlib import Path
import tempfile
import unittest

root = Path(__file__).parent
for module in ("profiles", "network", "signin", "managed", "ike", "linked", "client", "lifecycle"):
    source = root / f"{module}.py"
    exec(compile(source.read_text(), str(source), "exec"))

TEST_KEY = base64.b64encode(bytes(range(32))).decode()
PUBLIC = base64.b64encode(bytes(reversed(range(32)))).decode()
WG = f"""[Interface]
Address = 10.24.0.7/32, fd01:1::7/128
DNS = 10.24.0.53
PrivateKey = {TEST_KEY}
[Peer]
PublicKey = {PUBLIC}
AllowedIPs = 10.24.0.0/16, fd01::/16
Endpoint = vpn.example.test:51820
PersistentKeepalive = 25
"""
OVPN = """client
dev tun
proto tcp-client
remote office.example.test 443
persist-key
auth-user-pass
remote-cert-tls server
route 10.24.0.0 255.255.0.0
dhcp-option DNS 10.24.0.53
<ca>
-----BEGIN CERTIFICATE-----
SAMPLE
-----END CERTIFICATE-----
</ca>
<tls-crypt>
TEST-SECRET
</tls-crypt>
"""


def sample(kind):
    return dict(id=str(uuid.uuid4()), revision=1, name="Fixture", kind=kind, auth="ask",
                username="User", gateway="vpn.example.test", identity="", ca="",
                protocol="udp", networks="10.24.0.0/16", dns="10.24.0.53",
                address="", imported=None, external=None)


class ProviderTests(unittest.TestCase):
    def setUp(self):
        self.temp = tempfile.TemporaryDirectory()
        self.addCleanup(self.temp.cleanup)
        self.dir = Path(self.temp.name)

    def review(self, filename, data):
        src = self.dir / filename
        src.write_text(data)
        return inspect_file(str(src))

    def test_wireguard_review_keeps_the_secret_in_its_source(self):
        review = self.review("office.conf", WG)
        self.assertNotIn(TEST_KEY, json.dumps(review))
        self.assertEqual(review["identity"], PUBLIC)
        self.assertEqual(review["address"], "10.24.0.7/32, fd01:1::7/128")
        p = sample("wire_guard")
        p.update(review)
        self.check_isolation(p, self.dir)
        (self.dir / "office.conf").write_text(WG.replace("51820", "51821"))
        with self.assertRaises(ProfileError):
            build(p, {}, self.dir)

    def test_no_scripts_or_default_route_in_imported_config(self):
        for fn, data in [("a.conf", WG.replace("[Interface]", "[Interface]\nPreUp = anything")),
                         ("a.ovpn", OVPN + "up malicious\n"),
                         ("b.ovpn", OVPN + "plugin external.so\n"),
                         ("c.ovpn", OVPN + "redirect-gateway def1\n"),
                         ("d.ovpn", OVPN + "<auth-user-pass>\nuser\nsecret\n</auth-user-pass>"),
                         ("b.conf", WG.replace("[Peer]", "Table = main\n[Peer]"))]:
            with self.assertRaises(ProfileError):
                self.review(fn, data)

    def test_openvpn_review_and_activation(self):
        review = self.review("office.ovpn", OVPN)
        self.assertNotIn("TEST-SECRET", json.dumps(review))
        self.assertEqual(review["gateway"], "office.example.test:443")
        self.assertEqual(review["networks"], "10.24.0.0/16")
        p = sample("open_vpn")
        p.update(review)
        con = self.check_isolation(p, self.dir)
        vpn = con.get_setting_vpn()
        self.assertEqual(vpn.get_data_item("remote-cert-tls"), "server")
        self.assertEqual(vpn.get_data_item("proto-tcp"), "yes")
        self.assertEqual(vpn.get_secret("password"), "test-primary")
        self.assertEqual(Path(vpn.get_data_item("tls-crypt")).stat().st_mode & 0o777, 0o600)

    def check_isolation(self, profile, directory):
        con = build(profile, {"primary":"test-primary", "secondary":"test-psk"}, directory)
        self.assertTrue(con.verify())
        connection = con.get_setting_connection()
        self.assertFalse(connection.get_autoconnect())
        self.assertEqual(connection.get_num_permissions(), 1)
        for ip in (con.get_setting_ip4_config(), con.get_setting_ip6_config()):
            self.assertTrue(ip.get_never_default())
            self.assertTrue(ip.get_ignore_auto_routes())
            self.assertTrue(ip.get_ignore_auto_dns())
            self.assertGreater(ip.get_route_table(), 1000)
            for n in range(ip.get_num_routing_rules()):
                self.assertTrue(ip.get_routing_rule(n).get_oifname())
        return con

    def test_provider_settings_and_separate_credentials(self):
        for kind in ("l2tp","ikev2","sstp","any_connect","global_protect","pulse","fortinet","open_connect"):
            with self.subTest(kind=kind):
                p=sample(kind)
                p["protocol"]="anyconnect"
                vpn=self.check_isolation(p,self.dir).get_setting_vpn()
                if kind=="l2tp":
                    self.assertEqual(vpn.get_secret("ipsec-psk"), "test-psk")
                    self.assertIsNone(vpn.get_data_item("ipsec-psk"))
                    self.assertEqual(vpn.get_secret("password"), "test-primary")

    def test_single_stack_and_late_tunnel_assignment(self):
        profile=sample("wire_guard")
        profile.update(identity=PUBLIC,address="10.24.0.5/32",gateway="vpn.example.test:51820")
        connection=build(profile,{"primary":TEST_KEY},self.dir)
        self.assertTrue(connection.verify())
        self.assertEqual(connection.get_setting_ip6_config().get_method(),"disabled")
        from unittest.mock import Mock, patch
        active=Mock()
        active.get_state.return_value=NM.ActiveConnectionState.ACTIVATED
        with patch.dict(globals(),{
            "ip_json":Mock(return_value=[]),
            "observe":Mock(side_effect=[ProfileError("Not ready"),{"interface":"wgtest"}]),
        }):
            self.assertEqual(await_tunnel(profile,active)["interface"],"wgtest")

    def test_private_routes_for_each_provider_are_scoped_to_one_interface(self):
        for kind in ("l2tp", "sstp", "fortinet", "any_connect", "global_protect",
                     "pulse", "open_connect", "ikev2"):
            with self.subTest(kind=kind):
                p = sample(kind)
                p.update(protocol="anyconnect", networks="10.24.0.0/16,fd24::/64", auth="provider")
                con = self.check_isolation(p, self.dir)
                scoped = set()
                for cfg in (con.get_setting_ip4_config(), con.get_setting_ip6_config()):
                    self.assertEqual(cfg.get_num_routes(), 1)
                    self.assertEqual(cfg.get_num_routing_rules(), 1)
                    rule = cfg.get_routing_rule(0)
                    self.assertEqual(rule.get_table(), cfg.get_route_table())
                    scoped.add(rule.get_oifname())
                self.assertEqual(len(scoped), 1)
                dev = scoped.pop()
                self.assertTrue(0 < len(dev) < 16)
                if kind in ("l2tp", "sstp"):
                    self.assertRegex(dev, r"^ppp[0-9]+$")
                else:
                    self.assertEqual(con.get_interface_name(), dev)

    def test_l2tp_reserves_only_the_first_free_ppp_unit(self):
        from unittest.mock import patch
        with patch.object(socket, "if_nameindex", return_value=[(2, "ppp0"), (3, "ppp2")]):
            con = self.check_isolation(sample("l2tp"), self.dir)
        cfg = con.get_setting_ip4_config()
        self.assertEqual(cfg.get_num_routing_rules(), 1)
        self.assertEqual(cfg.get_routing_rule(0).get_oifname(), "ppp1")
        self.assertEqual(con.get_setting_vpn().get_data_item("unit"), "1")

    def test_sstp_assigns_a_unit_and_keeps_certificate_checks(self):
        p = sample("sstp")
        p.update(identity="WORK", gateway="vpn.example.test:8443")
        con = self.check_isolation(p, self.dir)
        vpn = con.get_setting_vpn()
        self.assertTrue(vpn.get_data_item("unit"))
        self.assertEqual(vpn.get_data_item("domain"), "WORK")
        self.assertEqual(vpn.get_secret("password"), "test-primary")
        self.assertNotEqual(vpn.get_data_item("ignore-cert-warn"), "yes")
        self.assertEqual(con.get_setting_ip4_config().get_routing_rule(0).get_oifname(),
                         "ppp" + vpn.get_data_item("unit"))

    def test_fortinet_matches_its_openconnect_protocol_and_verifies_certificates(self):
        p = sample("fortinet")
        p.update(auth="provider", identity="partners", gateway="vpn.example.test:10443")
        con = self.check_isolation(p, self.dir)
        vpn = con.get_setting_vpn()
        self.assertEqual(vpn.get_data_item("protocol"), "fortinet")
        self.assertEqual(vpn.get_data_item("prevent_invalid_cert"), "yes")
        self.assertIn("partners", vpn.get_data_item("gateway"))
        self.assertIsNone(vpn.get_secret("password"))

    def test_mismatched_vpn_device_and_route_loss_are_unusable(self):
        from unittest.mock import Mock, patch
        p = sample("l2tp")
        with patch.object(socket, "if_nameindex", return_value=[]):
            conn = self.check_isolation(p, self.dir)
        ip = conn.get_setting_ip4_config()
        table = ip.get_route_table()
        active = Mock()
        active.get_connection.return_value = conn
        active.get_ip6_config.return_value = None
        active.get_ip4_config.return_value.get_addresses.return_value = [Mock()]
        active.get_ip4_config.return_value.get_addresses.return_value[0].get_address.return_value = "10.3.4.5"
        active.get_devices.return_value = []
        active.get_path.return_value = "/sample/activation"
        rule = {"table": str(table), "oif": "ppp0"}
        route = {"dev": "ppp0", "dst": "10.24.0.0/16"}
        link = dict(ifname="ppp0", ifindex=8, link_type="ppp", flags=["UP"],
                    addr_info=[{"local": "10.3.4.5"}])
        def inspect(*args):
            return [rule] if "rule" in args else [route]
        with patch.dict(globals(), {"ip_json": inspect}):
            self.assertEqual(observe(p, active, [link])["interface"], "ppp0")
            for wrong in (dict(link, ifname="ppp8"), dict(link, link_type="none",
                          linkinfo={"info_kind":"tun"})):
                with self.assertRaises(ProfileError):
                    observe(p, active, [wrong])
            rule["oif"] = "ppp9"
            with self.assertRaises(ProfileError):
                observe(p, active, [link])
            rule["oif"] = "ppp0"
            route["dev"] = "ppp2"
            with self.assertRaises(ProfileError):
                observe(p, active, [link])

    def test_openconnect_secret_handoff_is_private_and_strict(self):
        from unittest.mock import patch
        p = sample("fortinet")
        p.update(identity="Customer", gateway="vpn.example.test:4443", username="alice")
        conn = self.check_isolation(p, self.dir)
        vpn = conn.get_setting_vpn()
        fields = ["COOKIE='transient-value'", "HOST='vpn.example.test'",
                  "CONNECT_URL='https://vpn.example.test:4443/'",
                  "FINGERPRINT='pin-sha256:" + PUBLIC + "'", "RESOLVE='vpn.example.test:192.0.2.8'"]
        reply = subprocess.CompletedProcess([], 0, "\n".join(fields).encode(), b"")
        with patch.object(subprocess, "run", return_value=reply) as run:
            sign_in(p, vpn, {"primary": "temporary-pass"})
            argv = run.call_args.args[0]
            self.assertIn("--non-inter", argv)
            self.assertIn("--protocol=fortinet", argv)
            self.assertNotIn("temporary-pass", str(argv))
            self.assertEqual(run.call_args.kwargs["input"], b"temporary-pass\n")
            self.assertEqual(vpn.get_secret("cookie"), "transient-value")
            self.assertIsNone(vpn.get_data_item("cookie"))
            self.assertIsNone(vpn.get_secret("password"))
            self.assertEqual(vpn.get_secret("gwcert"), "pin-sha256:" + PUBLIC)
            for change in ("COOKIE='second-value'", "unexpected", "CONNECT_URL='--bad'",
                           "FINGERPRINT=''", "RESOLVE='wrong host'"):
                updated = [v for v in fields if not v.startswith(change.split("=")[0] + "=")]
                if change.startswith("COOKIE"):
                    updated = fields
                reply.stdout = "\n".join(updated + [change]).encode()
                with self.assertRaises(ProfileError):
                    sign_in(p, vpn, {"primary": "temporary-pass"})

    def test_ordinary_lan_devices_are_not_vpn_tunnels(self):
        for kind in ("ether", "wifi", "bridge", "dummy", "veth", "loopback"):
            self.assertFalse(is_tunnel({"ifname":"tun0","linkinfo":{"info_kind":kind}}))
        for kind in ("tun","xfrm","wireguard","ovpn","ovpn-dco"):
            self.assertTrue(is_tunnel({"ifname":"fixture","linkinfo":{"info_kind":kind}}))


if __name__ == "__main__":
    unittest.main()

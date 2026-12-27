"""Pure parsing and libnm validation. No host settings, bus or sockets."""
import base64
from pathlib import Path
import tempfile
import unittest

root = Path(__file__).parent
for module in ("profiles", "network", "client"):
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

    def test_ordinary_lan_devices_are_not_vpn_tunnels(self):
        for kind in ("ether", "wifi", "bridge", "dummy", "veth", "loopback"):
            self.assertFalse(is_tunnel({"ifname":"tun0","linkinfo":{"info_kind":kind}}))
        for kind in ("tun","xfrm","wireguard","ovpn","ovpn-dco"):
            self.assertTrue(is_tunnel({"ifname":"fixture","linkinfo":{"info_kind":kind}}))


if __name__ == "__main__":
    unittest.main()

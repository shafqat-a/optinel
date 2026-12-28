#!/usr/bin/env python3
"""Check desktop launchers, built-in themes and user-facing names without accessing a profile."""
from pathlib import Path
from configparser import ConfigParser
import json
import unittest


class ProductIdentity(unittest.TestCase):
    def test_linux_launchers(self):
        for suffix, label in (("", ""), ("-shell", " Shell"), ("-data", " Data")):
            with self.subTest(edition=label):
                binary = "optinel" + suffix
                p = Path(f"resources/linux/{binary}.desktop")
                self.assertTrue(p.is_file(), p)
                d = ConfigParser(interpolation=None)
                d.read(p)
                entry = d["Desktop Entry"]
                self.assertEqual(entry["Name"], "Optinel" + label)
                self.assertEqual(entry["Icon"], binary)
                self.assertEqual(entry["StartupWMClass"], binary)
                self.assertEqual(entry["Exec"].split()[0], binary)
                for size in (128, 256, 512):
                    png = Path(f"resources/linux/{binary}-{size}.png").read_bytes()
                    self.assertEqual(png[16:24], size.to_bytes(4, "big") * 2)
        self.assertEqual(Path("resources/linux/optinel.desktop").read_bytes(),
                         Path("crates/app_kit/resources/linux/optinel.desktop").read_bytes())

    def test_ui(self):
        self.assertIn('display_name: "Optinel"', Path("crates/domain_api/src/identity.rs").read_text())
        themes = json.loads(Path("themes/optinel.json").read_text())
        self.assertEqual([t["name"] for t in themes["themes"]], ["Optinel Light", "Optinel Dark"])
        for file in Path("crates").glob("*/locales/*.yml"):
            self.assertNotIn("Navop", file.read_text(), str(file))
        for area in ("sidebar", "content"):
            src = Path(f"crates/optinel_app/src/home_tab/{area}.rs").read_text()
            self.assertIn(".child(app_kit::display_name())", src)

    def test_local_identifiers(self):
        tray = Path("crates/app_kit/src/integration/tray/menu.rs").read_text()
        self.assertEqual(tray.count('"optinel.tray.'), 5)
        editor = Path("crates/workspace_explorer/src/editor.rs").read_text()
        self.assertIn('"optinel://review{}"', editor)
        self.assertIn('"optinel://last-turn-review"', editor)
        for name in ("README.md", "README_CN.md"):
            doc = Path(name).read_text()
            self.assertIn("# Optinel", doc)
            self.assertIn("resources/optinel-icon.png", doc)
            self.assertIn("-p optinel", doc)

    def test_formats_shared_with_existing_installations(self):
        # Renaming the app must not create new wire formats or new remote keys.
        contracts = {
            "app_kit/src/import/bundle/mod.rs": 'CREDENTIALS_FORMAT: &str = "navop-credentials-v1"',
            "core/src/cloud_sync/team_key_envelope.rs": r'WRAPPED_MAGIC: &[u8] = b"NAVOP_TEAM_KEY_V2\0"',
            "db/src/compare/data_model.rs": 'BINARY_CELL_TAG: &str = "$navop_binary"',
            "sftp/src/server_copy_auth.rs": 'DIRECT_COPY_KEY_PREFIX: &str = "navop_direct_copy_"',
        }
        for name, marker in contracts.items():
            with self.subTest(name=name):
                self.assertIn(marker, (Path("crates") / name).read_text())

    def test_upstream_component_and_ours_use_different_names(self):
        bundle = Path("crates/x11_component/src/bundle.rs").read_text()
        self.assertIn("yserver-1.9.0-navop.2-macos-aarch64/yserver", bundle)
        self.assertIn("optinel-x11-bundled.zip", bundle)

    def test_update_sources_and_system_integration(self):
        root = Path("crates/app_kit/src")
        windows = (root / "integration/desktop_notification.rs").read_text()
        self.assertIn("AppIdentity::FULL.app_id", windows)
        for file in ("github_release", "mirror", "dialog"):
            source = (root / f"update/{file}.rs").read_text()
            self.assertNotIn("feigeCode/navop", source)
            self.assertNotIn("navop-dev/navop", source)
        self.assertNotIn("GITHUB_LATEST_RELEASE_URL", (root / "update/dialog.rs").read_text())
        auth = Path("crates/sftp/src/server_copy_auth.rs").read_text()
        self.assertIn(".navop-authorized-keys.lock", auth)
        self.assertNotIn(".optinel-authorized-keys.lock", auth)

    def test_about_credits_both_projects(self):
        app = Path("crates/optinel_app")
        settings = (app / "src/setting_tab.rs").read_text()
        labels = (app / "locales/main.yml").read_text()
        self.assertIn('en: "Optinel was forked from NavOps."', labels)
        for text in ("Optinel 是从 NavOps 派生的项目。", "Optinel 是從 NavOps 衍生的專案。"):
            self.assertIn(text, labels)
        self.assertIn('t!("Settings.About.fork_credit")', settings)
        self.assertIn("https://github.com/feigeCode/navop", settings)
        self.assertIn('env!("CARGO_PKG_REPOSITORY")', settings)
        for slug in ("optinel", "navops"):
            self.assertIn(f'"about-open-{slug}"', settings)
            self.assertIn(f'"about-copy-{slug}"', settings)
        app_source = (app / "src/optinel_app.rs").read_text()
        self.assertIn("cx.open_url(crate::setting_tab::OPTINEL_GITHUB_URL)", app_source)

    def test_home_credits_have_direct_repository_links(self):
        home = Path("crates/optinel_app/src/home_tab/content.rs").read_text()
        self.assertIn('Link::new("home-optinel-source")', home)
        self.assertIn('Link::new("home-navops-source")', home)
        self.assertIn(".href(OPTINEL_GITHUB_URL)", home)
        self.assertIn(".href(UPSTREAM_GITHUB_URL)", home)
        self.assertIn('t!("Home.forked_from")', home)

    def test_fork_credit_is_present_in_distribution_materials(self):
        import tomllib
        project = tomllib.loads(Path("Cargo.toml").read_text())["workspace"]["package"]
        self.assertEqual(project["repository"], "https://github.com/shafqat-a/optinel")
        self.assertEqual(project["homepage"], project["repository"])
        for file in ("README.md", "README_CN.md", "CHANGELOG.md", "APPLE-UI.md",
                     "ENGLISH-BUILD.md", "CONTRIBUTING.md", "NOTICE", "LINUX.md", "docs/vpn.md", "docs/onepassword.md", "docs/lastpass.md",
                     "docs/design/vpn/README.md", "docs/design/vpn/preview.html",
                     "docs-site/README.md", "docs-site/docs/index.md",
                     "docs-site/docs/en-US/index.md", "docs-site/docs/zh-TW/index.md",
                     "installer/windows/navop-license.rtf", "resources/macos/Info.plist",
                     "resources/linux/optinel.desktop", "resources/linux/optinel-data.desktop",
                     "resources/linux/optinel-shell.desktop", ".github/ISSUE_TEMPLATE/config.yml"):
            with self.subTest(file=file):
                text = Path(file).read_text()
                for term in ("Optinel", "NavOps", project["homepage"], "https://github.com/feigeCode/navop"):
                    self.assertIn(term, text, file)

    def test_first_party_guides_credit_both_repositories(self):
        guides = [Path(name) for name in (
            "AGENTS.md", "CLAUDE.md", ".github/RELEASE.md", ".github/ai/README.md",
            "docs/design/optinel-product-dependency-graph.md",
            "docs/extension-resource-plugins/development-guide.zh-CN.md",
            "docs/ssh-host-otp-guide.md", "docs/gpui-component-external.md",
        )]
        for root in ("crates", "script", "tools", "docs"):
            guides.extend(Path(root).rglob("README.md"))
        for path in guides:
            with self.subTest(file=path):
                contents = path.read_text()
                self.assertIn("[Optinel](https://github.com/shafqat-a/optinel)", contents)
                self.assertIn("[NavOps](https://github.com/feigeCode/navop)", contents)

    def test_old_windows_products_are_not_upgrade_targets(self):
        import re
        import uuid
        folder = Path("installer/windows")
        wxs = (folder / "optinel.wxs").read_text()
        script = (folder / "build-product-installer.ps1").read_text()
        codes = re.findall(r'UpgradeCode\s*=\s*"([0-9A-F-]+)"', wxs + script)
        self.assertEqual(len({uuid.UUID(code) for code in codes}), 3)
        self.assertTrue(set(codes).isdisjoint({
            "2EAB58E6-27F7-4D97-81A1-7CE4B50FA294",
            "6B438332-1757-4910-965B-F85C7B6B0F37",
            "E3605D1B-559A-4C46-B03A-A4770236A48A",
        }))
        for file in folder.glob("optinel*.wxs"):
            self.assertIn('Manufacturer="Optinel contributors"', file.read_text())
        rc = Path("resources/windows/embed_app_resources.rs").read_text()
        self.assertIn("Copyright (c) 2025 Navop", rc)
        self.assertIn("Optinel was forked from NavOps.", rc)

    def test_cli_examples_use_the_external_package(self):
        for doc in Path("docs-site/docs").rglob("public-mcp.md"):
            contents = doc.read_text()
            self.assertIn("npx -y @navop/cli@latest status --json", contents, doc)
            self.assertNotRegex(contents, r"(?m)^optinel (status|tools|db|connections|ssh|sftp) ")

    def test_crates(self):
        import tomllib
        for folder in ("apps/optinel", "apps/optinel-shell", "apps/optinel-data",
                       "crates/optinel_app", "crates/optinel_runtime", "crates/optinel_vpn"):
            p = Path(folder)
            self.assertTrue((p / "Cargo.toml").is_file(), p)
            package = tomllib.loads((p / "Cargo.toml").read_text())["package"]
            self.assertEqual(package["name"], p.name)
            self.assertTrue(package["repository"]["workspace"])


if __name__ == "__main__":
    unittest.main()

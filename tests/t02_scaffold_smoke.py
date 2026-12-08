#!/usr/bin/env python3
"""Configuration checks for the T02 multi-stack scaffold."""

import json
import pathlib
import shutil
import subprocess
import tomllib
import unittest


ROOT = pathlib.Path(__file__).resolve().parents[1]


class CargoWorkspaceTests(unittest.TestCase):
    def test_workspace_lists_daemon_cli_and_shared_crates(self):
        manifest = tomllib.loads((ROOT / "Cargo.toml").read_text())

        self.assertEqual(
            set(manifest["workspace"]["members"]),
            {
                "apps/daemon",
                "apps/cli",
                "crates/core",
                "crates/providers",
                "crates/credentials",
                "crates/platform",
            },
        )
        for member in manifest["workspace"]["members"]:
            member_manifest = tomllib.loads(
                (ROOT / member / "Cargo.toml").read_text()
            )
            self.assertTrue(member_manifest["package"]["edition"]["workspace"])
            self.assertEqual(manifest["workspace"]["package"]["edition"], "2024")

    def test_rust_workspace_has_format_lint_and_build_entry_points(self):
        package = json.loads((ROOT / "package.json").read_text())

        configured_commands = " ".join(package["scripts"].values())
        for command in (
            "cargo fmt --all -- --check",
            "cargo clippy --workspace --all-targets -- -D warnings",
            "cargo test --workspace",
            "cargo build --workspace",
        ):
            self.assertIn(command, configured_commands)


class XfcePluginTests(unittest.TestCase):
    def test_meson_requires_both_gtk_and_xfce_panel_dependencies(self):
        meson = (ROOT / "plugins/xfce/meson.build").read_text()

        self.assertIn("dependency('gtk+-3.0', required: true)", meson)
        self.assertIn("dependency('libxfce4panel-2.0', required: true)", meson)
        self.assertIn("t01_xfce_abi.c", meson)

    def test_plugin_scaffold_exposes_a_meson_configuration_check(self):
        readme = (ROOT / "README.md").read_text()

        self.assertIn("meson setup build/xfce plugins/xfce", readme)
        self.assertIn("meson compile -C build/xfce", readme)

    def test_plugin_entrypoint_compiles_with_confirmed_xfce_headers(self):
        self.assertIsNotNone(shutil.which("cc"))
        cflags = subprocess.run(
            ["pkg-config", "--cflags", "gtk+-3.0", "libxfce4panel-2.0", "json-glib-1.0"],
            check=True,
            capture_output=True,
            text=True,
        ).stdout.split()
        subprocess.run(
            [
                "cc",
                "-std=c11",
                "-Wall",
                "-Wextra",
                "-Werror",
                "-fsyntax-only",
                *cflags,
                str(ROOT / "plugins/xfce/src/plugin.c"),
                str(ROOT / "plugins/xfce/src/usage-model.c"),
                str(ROOT / "plugins/xfce/src/presentation.c"),
                str(ROOT / "plugins/xfce/src/ipc-client.c"),
            ],
            check=True,
            capture_output=True,
            text=True,
        )

    def test_plugin_module_installs_a_panel_discoverable_desktop_entry(self):
        meson = (ROOT / "plugins/xfce/data/meson.build").read_text()
        desktop = (ROOT / "plugins/xfce/data/quotabar.desktop.in").read_text()

        self.assertIn("configure_file(", meson)
        self.assertIn("output: 'quotabar.desktop'", meson)
        self.assertIn("copy: true", meson)
        self.assertIn("install: true", meson)
        self.assertIn("join_paths(get_option('datadir'), 'xfce4', 'panel', 'plugins')", meson)
        self.assertIn("Type=X-XFCE-PanelPlugin", desktop)
        self.assertIn("X-XFCE-Module=quotabar", desktop)
        self.assertIn("X-XFCE-API=2.0", desktop)

    def test_plugin_uses_async_ipc_and_releases_polling_on_teardown(self):
        ipc = (ROOT / "plugins/xfce/src/ipc-client.c").read_text()
        plugin = (ROOT / "plugins/xfce/src/plugin.c").read_text()
        presentation = (ROOT / "plugins/xfce/src/presentation.c").read_text()
        meson = (ROOT / "plugins/xfce/meson.build").read_text()

        self.assertIn("g_socket_client_connect_async", ipc)
        self.assertIn("g_output_stream_write_all_async", ipc)
        self.assertIn("g_input_stream_read_bytes_async", ipc)
        self.assertIn("QUOTA_IPC_MAX_MESSAGE_BYTES 65536", ipc)
        self.assertIn('"free-data"', plugin)
        self.assertIn("g_source_remove (state->poll_source)", plugin)
        self.assertIn("g_signal_handlers_disconnect_by_data (plugin, state)", plugin)
        self.assertIn("quota_ipc_client_cancel (state->ipc)", plugin)
        self.assertIn("quota_panel_window_display_init", plugin)
        self.assertIn("quota_ipc_client_request_refresh", plugin)
        self.assertIn("xfce_panel_plugin_menu_show_configure", plugin)
        self.assertIn("xfce_panel_plugin_menu_insert_item", plugin)
        for item_label in ("Atualizar agora", "Propriedades", "Abrir dashboard"):
            self.assertIn(item_label, plugin)
        self.assertIn("quota_panel_provider_tooltip", presentation)
        self.assertIn("src/ipc-client.c", meson)
        self.assertIn("src/presentation.c", meson)
        self.assertIn("json-glib-1.0", meson)


class OptionalDashboardTests(unittest.TestCase):
    def test_dashboard_is_a_separate_tauri_react_typescript_package(self):
        package = json.loads(
            (ROOT / "apps/desktop/package.json").read_text()
        )

        self.assertIn("react", package["dependencies"])
        self.assertIn("react-dom", package["dependencies"])
        self.assertIn("typescript", package["devDependencies"])
        self.assertIn("@tauri-apps/cli", package["devDependencies"])
        self.assertEqual(package["scripts"]["test"], "vitest run")
        self.assertTrue((ROOT / "apps/desktop/src-tauri/tauri.conf.json").is_file())

    def test_frontend_checks_have_package_scripts_and_strict_typescript(self):
        package = json.loads(
            (ROOT / "apps/desktop/package.json").read_text()
        )
        tsconfig = json.loads(
            (ROOT / "apps/desktop/tsconfig.json").read_text()
        )

        for script in ("build", "lint", "typecheck", "test"):
            self.assertIn(script, package["scripts"])
        self.assertTrue(tsconfig["compilerOptions"]["strict"])
        self.assertTrue((ROOT / "apps/desktop/biome.json").is_file())


class BuildDocumentationTests(unittest.TestCase):
    def test_local_build_commands_and_confirmed_native_dependencies_are_documented(self):
        readme = (ROOT / "README.md").read_text()

        for dependency in (
            "GTK 3.24.52",
            "libxfce4panel 4.20.8",
            "Ninja 1.13.2",
            "Meson",
        ):
            self.assertIn(dependency, readme)
        for command in (
            "pnpm install --frozen-lockfile",
            "pnpm build",
            "pnpm lint",
            "pnpm typecheck",
            "pnpm test",
        ):
            self.assertIn(command, readme)


if __name__ == "__main__":
    unittest.main()

"""Static workspace invariants used when a Rust toolchain is unavailable."""
from pathlib import Path
import tomllib
import unittest

ROOT = Path(__file__).resolve().parents[1]


class WorkspaceInvariantTests(unittest.TestCase):
    def test_every_member_manifest_exists(self):
        workspace = tomllib.loads((ROOT / "Cargo.toml").read_text())
        for member in workspace["workspace"]["members"]:
            self.assertTrue((ROOT / member / "Cargo.toml").is_file(), member)

    def test_every_local_dependency_resolves(self):
        for manifest in (ROOT / "crates").glob("*/Cargo.toml"):
            data = tomllib.loads(manifest.read_text())
            for section in ("dependencies", "dev-dependencies", "build-dependencies"):
                for name, spec in data.get(section, {}).items():
                    if isinstance(spec, dict) and "path" in spec:
                        target = (manifest.parent / spec["path"] / "Cargo.toml").resolve()
                        self.assertTrue(target.is_file(), f"{manifest}: {name} -> {target}")

    def test_rust_source_has_no_placeholder_macros(self):
        forbidden = ("todo!", "unimplemented!", "TODO", "FIXME")
        for source in (ROOT / "crates").rglob("*.rs"):
            source_text = source.read_text()
            for marker in forbidden:
                self.assertNotIn(marker, source_text, f"{source}: {marker}")

    def test_ci_workflow_runs_cargo_test(self):
        workflow = (ROOT / ".github/workflows/ci.yml").read_text()
        self.assertIn("cargo test --manifest-path crates/fastsys-types/Cargo.toml", workflow)
        self.assertIn("rustfmt --edition 2024 --check", workflow)
        self.assertIn("cargo clippy --workspace --all-targets", workflow)


if __name__ == "__main__":
    unittest.main(verbosity=2)

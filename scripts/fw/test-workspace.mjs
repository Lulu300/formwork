import { resolve } from "node:path";

/** A synthetic `cargo metadata` result with the shape of this workspace. */
export function workspace() {
  const local = dir => ({ path: resolve(dir) });
  function member(name, dir, dependencies = [], binary) {
    const targets = [{ kind: ["test"], name: "all", src_path: resolve(dir, "tests/all/main.rs") }];
    if (binary) targets.push({ kind: ["test"], name: binary, src_path: resolve(dir, "tests/" + binary + ".rs") });
    return { id: name, name, targets, dependencies, manifest_path: resolve(dir, "Cargo.toml") };
  }
  const packages = [
    member("core", "crates/core"),
    member("pdf", "crates/pdf", [], "libreoffice"),
    member("ops", "crates/ops", [local("crates/core"), local("crates/pdf")], "store"),
    member("render", "crates/render"),
    member("formwork", "crates/cli", [local("crates/ops"), local("crates/render")]),
    member("formwork-app", "app/src-tauri", [local("crates/ops")]),
  ];
  const ids = packages.map(pkg => pkg.id);
  return { packages, workspace_members: ids, workspace_default_members: ids.slice(0, -1) };
}

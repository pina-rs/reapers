//! Moves every leptoskit pin, and the CLI's, to one crates.io version.
//!
//! ```sh
//! cargo xtask leptoskit --version 0.5.0
//! ```
//!
//! leptoskit reaches this workspace from crates.io, and its version is written
//! in more than one place: every `leptoskit*` line under
//! `[workspace.dependencies]` in the root `Cargo.toml`, the wallet adapter's
//! line there, `LEPTOSKIT_VERSION` in CI, and the install command the READMEs
//! and docs give a person. This rewrites all of them together, refreshes the
//! lock, and then says what to do next: install the CLI at the new version and
//! run `cargo xtask check`. See AGENTS.md, "leptoskit and Solana Kit are
//! pinned in one place".
//!
//! Solana Kit is pinned the same way and is deliberately left alone: it has
//! its own versions and nothing here matches it.
//!
//! The files it rewrites have to be committed first: moving half a pin leaves
//! a workspace that does not build.

use std::fs;
use std::path::Path;
use std::path::PathBuf;

use crate::git::Git;
use crate::run;
use crate::run::Failure;
use crate::run::Outcome;
use crate::run::USAGE;

/// The root's manifest: the one place every leptoskit crate is pinned.
const MANIFEST: &str = "Cargo.toml";
/// The lock that moves with the manifest.
const LOCK: &str = "Cargo.lock";
/// CI installs the CLI at the version the workspace pins.
const CI: &str = ".github/workflows/ci.yml";
/// The files that tell a person how to install the CLI.
const DOCUMENTS: [&str; 3] = ["README.md", "AGENTS.md", "crates/reapers_app/README.md"];
/// The documentation, which may name the version too.
const DOCS: &str = "docs";
/// The manifests that pin `wasm-bindgen` to the version the CLI embeds.
const WASM_BINDGEN_MANIFESTS: [&str; 3] = [
	MANIFEST,
	"crates/reapers_app/Cargo.toml",
	"crates/reapers_landing/Cargo.toml",
];

#[derive(clap::Args)]
pub struct Options {
	/// The version to pin, for example 0.5.0.
	#[arg(long)]
	version: String,
}

pub fn main(root: &Path, options: &Options) -> Outcome {
	let new = canonical(&options.version).ok_or_else(|| {
		Failure::with_code(
			format!(
				"--version takes a release version such as 0.5.0, not {}.",
				options.version.trim()
			),
			USAGE,
		)
	})?;

	let manifest = fs::read_to_string(root.join(MANIFEST))?;
	let versions = pinned_versions(&manifest);
	let old = match versions.as_slice() {
		[old] => old.clone(),
		[] => {
			return Err(Failure::new(format!(
				"{MANIFEST} pins no leptoskit version to move."
			)));
		}
		many => {
			return Err(Failure::new(format!(
				"{MANIFEST} pins leptoskit to more than one version: {}. Move them by hand first.",
				many.join(", ")
			)));
		}
	};

	if old == new {
		println!("have   leptoskit {new} everywhere; nothing to move.");
		return Ok(());
	}

	let files = pinned_files(root)?;
	let mut clean_paths = files.clone();
	clean_paths.push(PathBuf::from(LOCK));
	require_clean(&Git::at(root), &clean_paths)?;

	for path in &files {
		let text = fs::read_to_string(root.join(path))?;
		let rewritten = replace_version(&text, &old, &new);

		if rewritten == text {
			println!("same   {}", path.display());
		} else {
			fs::write(root.join(path), rewritten)?;
			println!("wrote  {}", path.display());
		}
	}

	run::require("cargo", ["metadata", "--format-version", "1"], root)?;
	check_lock(root, &new)?;
	check_wasm_bindgen(root, &new)?;

	println!();
	println!("leptoskit {old} -> {new}");
	println!();
	println!("Next:");
	println!("  cargo install leptoskit_cli --version {new} --locked");
	println!("  cargo xtask check");

	Ok(())
}

/// A version as the pins write it: `major.minor.patch`, with no prefix.
fn canonical(version: &str) -> Option<String> {
	let version = version.trim().trim_start_matches('v');
	let parts: Vec<&str> = version.split('.').collect();

	let release = parts.len() == 3
		&& parts
			.iter()
			.all(|part| !part.is_empty() && part.bytes().all(|byte| byte.is_ascii_digit()));

	release.then_some(version.to_owned())
}

/// Every distinct version the manifest pins a leptoskit crate at, in the order
/// they are written.
fn pinned_versions(manifest: &str) -> Vec<String> {
	let mut versions: Vec<String> = Vec::new();

	for version in manifest.lines().filter_map(version_in) {
		if !versions.contains(&version) {
			versions.push(version);
		}
	}

	versions
}

/// The version a leptoskit or wallet-adapter line names.
fn version_in(line: &str) -> Option<String> {
	let line = line.trim_start();

	if !(line.starts_with("leptoskit") || line.starts_with("solana_kit_leptoskit")) {
		return None;
	}

	let rest = line.split_once("version = \"")?.1;
	let version = rest.split('"').next()?.trim_start_matches('=');

	canonical(version)
}

/// `text` with every leptoskit pin, CI pin and install command moved from
/// `old` to `new`. Nothing else is touched: another crate's version is another
/// crate's.
fn replace_version(text: &str, old: &str, new: &str) -> String {
	let mut rewritten = String::with_capacity(text.len());

	for line in text.split_inclusive('\n') {
		let trimmed = line.trim_start();
		let pin = trimmed.starts_with("leptoskit") || trimmed.starts_with("solana_kit_leptoskit");
		let document =
			trimmed.contains("leptoskit_cli") && line.contains(&format!("--version {old}"));
		let ci = trimmed.starts_with("LEPTOSKIT_VERSION:");

		if pin {
			rewritten.push_str(
				&line
					.replace(
						&format!("version = \"={old}\""),
						&format!("version = \"={new}\""),
					)
					.replace(
						&format!("version = \"{old}\""),
						&format!("version = \"{new}\""),
					),
			);
		} else if document {
			rewritten
				.push_str(&line.replace(&format!("--version {old}"), &format!("--version {new}")));
		} else if ci {
			rewritten.push_str(&line.replace(old, new));
		} else {
			rewritten.push_str(line);
		}
	}

	rewritten
}

/// Whether every file this would rewrite has its changes committed.
fn require_clean(git: &Git, files: &[PathBuf]) -> Outcome {
	let mut arguments: Vec<String> = ["status", "--porcelain", "--"]
		.into_iter()
		.map(ToOwned::to_owned)
		.collect();
	arguments.extend(files.iter().map(|path| path.display().to_string()));
	let arguments: Vec<&str> = arguments.iter().map(String::as_str).collect();
	let dirty = git.read(&arguments)?;

	if dirty.is_empty() {
		return Ok(());
	}

	Err(Failure::new(format!(
		"These files have changes that are not committed:\n{dirty}\nCommit them first: a move rewrites every pin and the lock together, and half of one does not build."
	)))
}

/// The files a move rewrites: the manifest, CI, and every document that may
/// name the version. Paths are from the root.
fn pinned_files(root: &Path) -> Outcome<Vec<PathBuf>> {
	let mut files: Vec<PathBuf> = [MANIFEST, CI].into_iter().map(PathBuf::from).collect();
	files.extend(DOCUMENTS.into_iter().map(PathBuf::from));
	markdown(root, Path::new(DOCS), &mut files)?;
	files.sort_unstable();
	files.dedup();

	Ok(files)
}

/// Every markdown file under `relative`, a directory of `root`.
fn markdown(root: &Path, relative: &Path, files: &mut Vec<PathBuf>) -> Outcome {
	let entries = match fs::read_dir(root.join(relative)) {
		Ok(entries) => entries,
		Err(error) if error.kind() == std::io::ErrorKind::NotFound => return Ok(()),
		Err(error) => return Err(Failure::new(format!("{}: {error}", relative.display()))),
	};

	for entry in entries {
		let entry = entry?;
		let path = relative.join(entry.file_name());

		if entry.file_type()?.is_dir() {
			markdown(root, &path, files)?;
		} else if path.extension().is_some_and(|extension| extension == "md") {
			files.push(path);
		}
	}

	Ok(())
}

/// Whether the refreshed lock takes every leptoskit crate from crates.io at
/// `version`, and none from a Git checkout.
fn check_lock(root: &Path, version: &str) -> Outcome {
	let lock = fs::read_to_string(root.join(LOCK))?;

	if let Some(source) = lock
		.lines()
		.find(|line| line.starts_with("source = \"git+https://github.com/leptoskit/leptoskit"))
	{
		return Err(Failure::new(format!(
			"{LOCK} still takes a leptoskit crate from Git: {source}. Remove the patch that names it."
		)));
	}

	let stray: Vec<String> = lock_versions(&lock)
		.into_iter()
		.filter(|(name, locked)| is_family(name) && locked != version)
		.map(|(name, locked)| format!("{name} {locked}"))
		.collect();

	if stray.is_empty() {
		println!("have   {LOCK} takes the leptoskit family from crates.io at {version}");
		Ok(())
	} else {
		Err(Failure::new(format!(
			"{LOCK} pins leptoskit crates away from {version}: {}",
			stray.join(", ")
		)))
	}
}

/// Whether `name` is one of the crates this command moves.
fn is_family(name: &str) -> bool {
	name.starts_with("leptoskit") || name == "solana_kit_leptoskit"
}

/// Every `(name, version)` pair a lock names.
fn lock_versions(lock: &str) -> Vec<(String, String)> {
	let mut packages = Vec::new();
	let mut name: Option<String> = None;

	for line in lock.lines().map(str::trim) {
		if line == "[[package]]" {
			name = None;
		} else if let Some(rest) = line.strip_prefix("name = \"") {
			name = rest.split('"').next().map(ToOwned::to_owned);
		} else if let Some(rest) = line.strip_prefix("version = \"")
			&& let Some(name) = name.take()
		{
			packages.push((name, rest.split('"').next().unwrap_or_default().to_owned()));
		}
	}

	packages
}

/// Compares the workspace's `wasm-bindgen` pin(s) with the version the
/// published leptoskit CLI at `version` requires; they have to be the same.
fn check_wasm_bindgen(root: &Path, version: &str) -> Outcome {
	let mut pins: Vec<(&str, String)> = Vec::new();
	for path in WASM_BINDGEN_MANIFESTS {
		let manifest = fs::read_to_string(root.join(path))?;
		if let Some(pinned) = wasm_bindgen_pin(&manifest) {
			pins.push((path, pinned));
		}
	}

	if pins.is_empty() {
		println!("check  no manifest pins a wasm-bindgen version");
		return Ok(());
	}

	let Some(embedded) = embedded_wasm_bindgen(version) else {
		for (path, pinned) in &pins {
			println!(
				"check  install the CLI, then compare the wasm-bindgen it requires with ={pinned} in {path}"
			);
		}
		println!("       (leptoskit_cli {version} is not in cargo's registry sources yet)");

		return Ok(());
	};

	for (path, pinned) in &pins {
		if embedded == *pinned {
			println!("have   wasm-bindgen {pinned} in {path}, the version the CLI requires");
		} else {
			println!(
				"warn   leptoskit_cli {version} requires wasm-bindgen {embedded}, but {path} pins ={pinned}. Change that pin to ={embedded}, or the web build will not link."
			);
		}
	}

	Ok(())
}

/// The version `wasm-bindgen` is pinned to in a manifest: the CLI's own
/// wasm-bindgen tooling accepts exactly its matching library.
fn wasm_bindgen_pin(manifest: &str) -> Option<String> {
	let line = manifest
		.lines()
		.find(|line| line.trim_start().starts_with("wasm-bindgen ="))?;
	let rest = line
		.split_once("version = \"=")
		.or_else(|| line.split_once("= \"="))?
		.1;
	let version = rest.split('"').next()?;

	Some(version.to_owned())
}

/// The `wasm-bindgen-cli` requirement in the published leptoskit CLI's
/// manifest, from cargo's registry sources.
fn embedded_wasm_bindgen(version: &str) -> Option<String> {
	let cargo_home = std::env::var_os("CARGO_HOME")
		.map(PathBuf::from)
		.or_else(|| std::env::var_os("HOME").map(|home| Path::new(&home).join(".cargo")))?;
	let sources = fs::read_dir(cargo_home.join("registry/src")).ok()?;

	for source in sources.flatten() {
		let manifest = source
			.path()
			.join(format!("leptoskit_cli-{version}/Cargo.toml"));

		if let Ok(manifest) = fs::read_to_string(manifest) {
			return wasm_bindgen_cli_requirement(&manifest);
		}
	}

	None
}

/// The `wasm-bindgen-cli` version a leptoskit CLI manifest asks for.
fn wasm_bindgen_cli_requirement(manifest: &str) -> Option<String> {
	let line = manifest
		.lines()
		.find(|line| line.trim_start().starts_with("wasm-bindgen-cli ="))?;
	let rest = line.split_once("version = \"")?.1;

	Some(rest.split('"').next()?.to_owned())
}

#[cfg(test)]
mod tests {
	use super::*;

	/// The version the pins are moved from in these tests.
	const OLD: &str = "0.5.0";
	/// The version they are moved to.
	const NEW: &str = "0.5.1";

	#[test]
	fn moves_every_pin_of_one_version() {
		let manifest = format!(
			"[workspace.dependencies]\n\
			 leptoskit = {{ version = \"={OLD}\" }}\n\
			 leptoskit_3d = {{ version = \"={OLD}\" }}\n\
			 leptoskit_auth = {{ version = \"{OLD}\" }}\n\
			 solana_kit_leptoskit = {{ version = \"{OLD}\" }}\n\
			 solana_kit_core = {{ version = \"{OLD}\" }}\n"
		);
		let moved = replace_version(&manifest, OLD, NEW);

		assert_eq!(moved.matches(&format!("={NEW}")).count(), 2);
		assert_eq!(moved.matches(&format!("version = \"{NEW}\"")).count(), 2);
		assert!(
			moved.contains(&format!("solana_kit_core = {{ version = \"{OLD}\" }}")),
			"Solana Kit's version moved"
		);
	}

	#[test]
	fn reads_the_pinned_versions_not_other_crates() {
		let manifest = format!(
			"[patch.\"https://github.com/pina-rs/solana_kit\"]\n\
			 solana_kit_core = {{ version = \"0.2.3\" }}\n\
			 \n\
			 [workspace.dependencies]\n\
			 leptoskit = {{ version = \"={OLD}\" }}\n\
			 leptoskit_3d = {{ version = \"={OLD}\" }}\n\
			 solana_kit_leptoskit = {{ version = \"{OLD}\" }}\n"
		);

		assert_eq!(pinned_versions(&manifest), [OLD.to_owned()]);
		assert_eq!(
			pinned_versions("[workspace]\nmembers = []\n"),
			Vec::<String>::new()
		);
	}

	#[test]
	fn reads_a_divergent_version_as_more_than_one() {
		let manifest = format!(
			"leptoskit = {{ version = \"={OLD}\" }}\n\
			 leptoskit_3d = {{ version = \"={NEW}\" }}\n"
		);

		assert_eq!(pinned_versions(&manifest), [OLD.to_owned(), NEW.to_owned()]);
	}

	#[test]
	fn moves_the_ci_and_the_install_commands() {
		let ci = format!("  LEPTOSKIT_VERSION: {OLD}\n");
		let readme = format!(
			"cargo install --locked leptoskit_cli --version {OLD}\n\
			 cargo install --locked pina_cli --version {OLD}\n"
		);

		assert_eq!(
			replace_version(&ci, OLD, NEW).trim(),
			format!("LEPTOSKIT_VERSION: {NEW}")
		);

		let moved = replace_version(&readme, OLD, NEW);
		assert_eq!(
			moved.matches(NEW).count(),
			1,
			"another tool's version moved"
		);
		assert!(moved.contains(&format!("leptoskit_cli --version {NEW}")));
	}

	#[test]
	fn takes_only_a_release_version() {
		assert_eq!(canonical(NEW).as_deref(), Some(NEW));
		assert_eq!(canonical(" v0.5.0 ").as_deref(), Some("0.5.0"));
		assert_eq!(canonical("0.5"), None);
		assert_eq!(canonical("main"), None);
		assert_eq!(canonical("0.5.0-rc.1"), None);
		assert_eq!(canonical("f50327d624c3"), None);
	}

	#[test]
	fn compares_the_apps_wasm_bindgen_pin_with_the_clis() {
		let manifest = "\
			# The embedded wasm-bindgen CLI accepts exactly its matching library version.\n\
			wasm-bindgen = { version = \"=0.2.129\", optional = true }\n\
			wasm-bindgen-futures = { version = \"0.4\", optional = true }\n\
		";
		let shorthand = "wasm-bindgen = \"=0.2.129\"\n";
		let cli = "\
			[dependencies]\n\
			wasm-bindgen-cli = { version = \"0.2.129\", bins = [\"wasm-bindgen\"] }\n\
		";

		assert_eq!(wasm_bindgen_pin(manifest), Some("0.2.129".to_owned()));
		assert_eq!(wasm_bindgen_pin(shorthand), Some("0.2.129".to_owned()));
		assert_eq!(wasm_bindgen_pin("[dependencies]\n"), None);
		assert_eq!(
			wasm_bindgen_cli_requirement(cli),
			Some("0.2.129".to_owned())
		);
	}

	#[test]
	fn reads_every_family_package_in_the_lock() {
		let lock = format!(
			"[[package]]\n\
			 name = \"leptoskit\"\n\
			 version = \"{OLD}\"\n\
			 source = \"registry+https://github.com/rust-lang/crates.io-index\"\n\
			 \n\
			 [[package]]\n\
			 name = \"leptoskit_3d\"\n\
			 version = \"{OLD}\"\n\
			 \n\
			 [[package]]\n\
			 name = \"solana_kit_leptoskit\"\n\
			 version = \"{OLD}\"\n\
			 \n\
			 [[package]]\n\
			 name = \"solana_kit_core\"\n\
			 version = \"0.2.3\"\n\
			 \n\
			 [[package]]\n\
			 name = \"serde\"\n\
			 version = \"1.0.0\"\n"
		);

		let family: Vec<(String, String)> = lock_versions(&lock)
			.into_iter()
			.filter(|(name, _)| is_family(name))
			.collect();

		assert_eq!(
			family,
			[
				("leptoskit".to_owned(), OLD.to_owned()),
				("leptoskit_3d".to_owned(), OLD.to_owned()),
				("solana_kit_leptoskit".to_owned(), OLD.to_owned()),
			]
		);
	}

	/// A version that moved in one file and not another leaves a workspace
	/// that does not build.
	#[test]
	fn every_file_pins_the_same_leptoskit_version() {
		let root = run::root();
		let manifest = fs::read_to_string(root.join(MANIFEST)).unwrap();
		let versions = pinned_versions(&manifest);

		assert_eq!(versions.len(), 1, "{MANIFEST} pins {versions:?}");
		let pinned = &versions[0];

		let ci = fs::read_to_string(root.join(CI)).unwrap();
		let ci_versions: Vec<String> = ci
			.lines()
			.filter_map(|line| line.trim().strip_prefix("LEPTOSKIT_VERSION:"))
			.filter_map(|rest| rest.split_whitespace().next().map(ToOwned::to_owned))
			.collect();
		assert_eq!(
			ci_versions,
			vec![pinned.clone()],
			"{CI} LEPTOSKIT_VERSION does not match {MANIFEST}"
		);

		let lock = fs::read_to_string(root.join(LOCK)).unwrap();
		assert!(
			!lock.lines().any(|line| {
				line.starts_with("source = \"git+https://github.com/leptoskit/leptoskit")
			}),
			"{LOCK} still takes a leptoskit crate from Git"
		);

		for (name, version) in lock_versions(&lock) {
			if is_family(&name) {
				assert_eq!(&version, pinned, "{LOCK} pins {name} at {version}");
			}
		}
	}
}

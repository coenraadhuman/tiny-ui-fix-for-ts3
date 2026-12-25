// SPDX-License-Identifier: BSL-1.0
//! Finds the game in the libraries of Steam.

use std::fs;
use std::path::{Path, PathBuf};

use super::vdf::Table;

const APP: &str = "47890";

/// Lists the folders of the game in the libraries of the Steam in the given folder.
pub(super) fn games(steam: &Path) -> Vec<PathBuf> {
	let listed = read(&steam.join("steamapps/libraryfolders.vdf")).unwrap_or_default();
	let listed: Vec<_> = listed
		.table("libraryfolders")
		.into_iter()
		.flat_map(Table::tables)
		.filter_map(|library| library.text("path").map(PathBuf::from))
		.collect();
	// Seen from outside of a container, the paths in the list can be wrong.
	std::iter::once(steam.to_owned())
		.chain(listed)
		.filter_map(|library| game_in(&library))
		.collect()
}

fn game_in(library: &Path) -> Option<PathBuf> {
	let applications = library.join("steamapps");
	let manifest = read(&applications.join(format!("appmanifest_{APP}.acf")))?;
	let folder = manifest.table("AppState")?.text("installdir")?.to_owned();
	Some(applications.join("common").join(folder))
}

/// Finds the Wine prefix which Proton made for a game in a library.
pub(super) fn prefix_of(game: &Path) -> Option<PathBuf> {
	let applications = game
		.ancestors()
		.find(|folder| folder.file_name().is_some_and(|name| name == "steamapps"))?;
	let prefix = applications.join("compatdata").join(APP).join("pfx");
	prefix.is_dir().then_some(prefix)
}

fn read(path: &Path) -> Option<Table> {
	let text = fs::read(path).ok()?;
	Some(Table::parse(&String::from_utf8_lossy(&text)))
}

#[cfg(test)]
mod tests {
	use super::*;
	use crate::install::tests::tree;

	const MANIFEST: &str = r#""AppState" { "appid" "47890" "installdir" "The Sims 3" }"#;

	#[test]
	fn finds_the_game_in_every_library() {
		let directory = tree(&[
			("steam/steamapps/appmanifest_47890.acf", MANIFEST),
			("games/steamapps/appmanifest_47890.acf", MANIFEST),
			("empty/steamapps/appmanifest_1.acf", MANIFEST),
		]);
		let base = directory.path();
		let library = |name: &str| base.join(name).display().to_string().replace('\\', "\\\\");
		fs::write(
			base.join("steam/steamapps/libraryfolders.vdf"),
			format!(
				r#""libraryfolders" {{ "0" {{ "path" "/elsewhere" }} "1" {{ "path" "{}" }} "2" {{ "path" "{}" }} }}"#,
				library("games"),
				library("empty")
			),
		)
		.unwrap();

		assert_eq!(
			games(&base.join("steam")),
			[
				base.join("steam/steamapps/common/The Sims 3"),
				base.join("games/steamapps/common/The Sims 3"),
			]
		);
		assert!(games(&base.join("missing")).is_empty());
	}

	#[test]
	fn finds_the_prefix_only_if_it_exists() {
		let directory = tree(&[("a/steamapps/compatdata/47890/pfx/system.reg", "")]);
		let applications = directory.path().join("a/steamapps");

		assert_eq!(
			prefix_of(&applications.join("common/The Sims 3")),
			Some(applications.join("compatdata/47890/pfx"))
		);
		assert_eq!(
			prefix_of(&directory.path().join("b/steamapps/common/The Sims 3")),
			None
		);
		assert_eq!(prefix_of(directory.path()), None);
	}
}

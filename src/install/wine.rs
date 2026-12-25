// SPDX-License-Identifier: BSL-1.0
//! Finds the game in Wine prefixes.

use std::fs;
use std::path::{Path, PathBuf};

use crate::resource_cfg::{find_entry, find_path};

const PROGRAM_FOLDERS: [&str; 2] = ["Program Files (x86)", "Program Files"];
const PUBLISHER_FOLDERS: [&str; 3] = ["Electronic Arts", "EA Games", "Origin Games"];
const GAME_FOLDER: &str = "The Sims 3";

/// Folders in which every folder can be a prefix, relative to the home folder.
const PREFIX_COLLECTIONS: [&str; 5] = [
	"Games",
	"Games/Heroic/Prefixes",
	"Games/Heroic/Prefixes/default",
	".local/share/bottles/bottles",
	".var/app/com.usebottles.bottles/data/bottles/bottles",
];

/// Lists the prefixes which Wine and common launchers have made.
pub(super) fn prefixes(home: &Path) -> Vec<PathBuf> {
	let collected = PREFIX_COLLECTIONS
		.iter()
		.flat_map(|collection| subfolders(&home.join(collection)));
	std::iter::once(home.join(".wine"))
		.chain(collected)
		.filter(|prefix| prefix.join("drive_c").is_dir())
		.collect()
}

/// Lists where the game usually is in a drive of Windows.
pub(super) fn games(drive: &Path) -> Vec<PathBuf> {
	PROGRAM_FOLDERS
		.iter()
		.flat_map(|programs| PUBLISHER_FOLDERS.map(|publisher| (programs, publisher)))
		.filter_map(|(programs, publisher)| {
			find_path(drive, &format!("{programs}/{publisher}/{GAME_FOLDER}"))
		})
		.collect()
}

/// Finds the prefix which has a folder.
pub(super) fn prefix_of(folder: &Path) -> Option<&Path> {
	folder
		.ancestors()
		.find(|ancestor| ancestor.file_name().is_some_and(|name| name == "drive_c"))?
		.parent()
}

/// Lists the document folders of the users of a prefix.
pub(super) fn documents(prefix: &Path) -> Vec<PathBuf> {
	subfolders(&prefix.join("drive_c/users"))
		.iter()
		.flat_map(|user| ["Documents", "My Documents"].map(|name| find_entry(user, name)))
		.flatten()
		.collect()
}

fn subfolders(folder: &Path) -> Vec<PathBuf> {
	let entries = fs::read_dir(folder).into_iter().flatten().flatten();
	let mut folders: Vec<_> = entries
		.map(|entry| entry.path())
		.filter(|path| path.is_dir())
		.collect();
	folders.sort();
	folders
}

#[cfg(test)]
mod tests {
	use super::*;
	use crate::install::tests::tree;

	#[test]
	fn finds_prefixes_and_the_game_in_them() {
		let game = "drive_c/Program Files (x86)/Origin Games/the sims 3/x";
		let directory = tree(&[
			(&format!(".wine/{game}"), ""),
			(&format!("Games/sims/{game}"), ""),
			("Games/other/x", ""),
		]);
		let home = directory.path();

		let prefixes = prefixes(home);

		assert_eq!(prefixes, [home.join(".wine"), home.join("Games/sims")]);
		assert_eq!(
			games(&prefixes[1].join("drive_c")),
			[home.join("Games/sims/drive_c/Program Files (x86)/Origin Games/the sims 3")]
		);
	}

	#[test]
	fn finds_the_documents_of_every_user() {
		let directory = tree(&[
			("drive_c/users/a/Documents/x", ""),
			("drive_c/users/b/My Documents/x", ""),
			("drive_c/users/c/x", ""),
		]);
		let prefix = directory.path();

		assert_eq!(
			documents(prefix),
			[
				prefix.join("drive_c/users/a/Documents"),
				prefix.join("drive_c/users/b/My Documents")
			]
		);
		assert_eq!(prefix_of(&prefix.join("drive_c/Games/x")), Some(prefix));
		assert_eq!(prefix_of(Path::new("/games/x")), None);
	}
}

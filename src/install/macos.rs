// SPDX-License-Identifier: BSL-1.0
//! Finds the game on a Mac.

use std::fs;
use std::path::{Path, PathBuf};

const EA_SETTINGS: &str = "Library/Application Support/Electronic Arts/EA app";
const INSTALL_FOLDER_SETTING: &str = "user.downloadinplacedir";
const APPLICATIONS: [&str; 2] = ["Sims3Launcher.app", "The Sims 3.app"];
const PACKS_FOLDER: &str = "The Sims 3 Packs";

/// Folders within an application in which the actual game can be.
const NESTED_GAMES: [&str; 2] = [
	"Contents/Resources/The Sims 3.app",
	"Contents/Resources/transgaming/c_drive/Program Files/Electronic Arts/The Sims 3",
];

/// Lists where the game can be, in the applications of the user and in those of everyone.
pub(super) fn games(home: &Path, everyone: &Path) -> Vec<PathBuf> {
	folders(home, everyone)
		.iter()
		.flat_map(|folder| APPLICATIONS.map(|application| folder.join(application)))
		.filter(|application| application.is_dir())
		.collect()
}

/// Lists where the folder with the expansions of a game can be, the likeliest first.
pub(super) fn pack_folders(game: &Path, home: &Path, everyone: &Path) -> Vec<PathBuf> {
	let beside_game = game
		.ancestors()
		.filter(|folder| {
			folder
				.extension()
				.is_some_and(|extension| extension == "app")
		})
		.last()
		.and_then(Path::parent)
		.map(Path::to_owned);
	beside_game
		.into_iter()
		.chain(folders(home, everyone))
		.map(|folder| folder.join(PACKS_FOLDER))
		.collect()
}

/// Lists the folders which can have the game's data when given that of an application.
pub(super) fn nested_games(folder: &Path) -> [PathBuf; 2] {
	NESTED_GAMES.map(|nested| folder.join(nested))
}

fn folders(home: &Path, everyone: &Path) -> Vec<PathBuf> {
	let mut folders = ea_folders(&home.join(EA_SETTINGS));
	folders.extend([
		everyone.join("EA Games"),
		home.join("Applications"),
		everyone.to_owned(),
	]);
	folders
}

/// Reads the folders in which the EA app installs games from its settings for each user.
fn ea_folders(settings: &Path) -> Vec<PathBuf> {
	let is_user = |name: &str| name.starts_with("user_") && name.ends_with(".ini");
	let entries = fs::read_dir(settings).into_iter().flatten().flatten();
	entries
		.filter(|entry| is_user(&entry.file_name().to_string_lossy()))
		.filter_map(|entry| fs::read(entry.path()).ok())
		.filter_map(|settings| {
			String::from_utf8_lossy(&settings)
				.lines()
				.filter_map(|line| line.split_once('='))
				.find(|(name, _)| name.trim() == INSTALL_FOLDER_SETTING)
				.map(|(_, folder)| PathBuf::from(folder.trim()))
		})
		.collect()
}

#[cfg(test)]
mod tests {
	use super::*;
	use crate::install::tests::tree;

	#[test]
	fn finds_the_game_where_the_ea_app_puts_it() {
		let directory = tree(&[
			("ea/Sims3Launcher.app/x", ""),
			("Applications/The Sims 3.app/x", ""),
			("home/Applications/Other.app/x", ""),
		]);
		let base = directory.path();
		let settings = base.join("home").join(EA_SETTINGS);
		fs::create_dir_all(&settings).unwrap();
		fs::write(
			settings.join("user_1.ini"),
			format!(
				"a=b\n{INSTALL_FOLDER_SETTING}={}\n",
				base.join("ea").display()
			),
		)
		.unwrap();
		fs::write(
			settings.join("other.ini"),
			format!("{INSTALL_FOLDER_SETTING}=/no"),
		)
		.unwrap();

		assert_eq!(
			games(&base.join("home"), &base.join("Applications")),
			[
				base.join("ea/Sims3Launcher.app"),
				base.join("Applications/The Sims 3.app")
			]
		);
	}

	#[test]
	fn looks_for_expansions_beside_the_outermost_application_first() {
		let home = Path::new("/home");
		let everyone = Path::new("/Applications");
		let game = Path::new("/ea/Sims3Launcher.app/Contents/Resources/The Sims 3.app");

		assert_eq!(
			pack_folders(game, home, everyone),
			[
				"/ea/The Sims 3 Packs",
				"/Applications/EA Games/The Sims 3 Packs",
				"/home/Applications/The Sims 3 Packs",
				"/Applications/The Sims 3 Packs",
			]
			.map(PathBuf::from)
		);
		assert_eq!(pack_folders(Path::new("/game"), home, everyone).len(), 3);
	}
}

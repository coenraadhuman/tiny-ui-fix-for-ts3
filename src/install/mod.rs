// SPDX-License-Identifier: BSL-1.0
//! Finds installations of the game, and the folder in which it keeps what belongs to the player.

mod macos;
mod steam;
mod vdf;
#[cfg(windows)]
mod windows;
mod wine;

use std::collections::HashSet;
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::LazyLock;
use std::time::SystemTime;

use regex::Regex;

use crate::resource_cfg::{FILE_NAME, find_entry, find_path};

/// Where the game itself keeps its data, on Windows and in an application of macOS.
const BINARY_FOLDERS: [&str; 2] = ["Game/Bin", "Contents/Resources"];
const SHARED_FOLDERS: [&str; 2] = ["GameData/Shared", "Contents/GameData/Shared"];

const PUBLISHER_FOLDER: &str = "Electronic Arts";
/// Only exists once the game has been started.
const OPTIONS_FILE: &str = "Options.ini";
/// The names of the player's folder in every language of the game.
const USER_FOLDERS: [&str; 11] = [
	"The Sims 3",
	"De Sims 3",
	"Les Sims 3",
	"Die Sims 3",
	"Os Sims 3",
	"Los Sims 3",
	"模拟人生3",
	"模擬市民3",
	"ザ･シムズ３",
	"심즈 3",
	"เดอะซิมส์ 3",
];

const STEAM_FOLDERS: [&str; 6] = [
	".local/share/Steam",
	".steam/steam",
	".steam/root",
	".var/app/com.valvesoftware.Steam/.local/share/Steam",
	"snap/steam/common/.local/share/Steam",
	"Library/Application Support/Steam",
];

static PACK_NAME: LazyLock<Regex> =
	LazyLock::new(|| Regex::new("^(?i:EP|SP)[0-9]{1,2}$").expect("the pattern is valid"));

/// An installation of the game.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Installation {
	/// The folder with the data of the base game.
	pub base_game: PathBuf,
	/// The folders of the expansions and stuff packs.
	pub game_packs: Vec<PathBuf>,
	/// The folder with saved games and mods, or `None` if the game has not made it yet.
	pub user_data: Option<PathBuf>,
}

impl Installation {
	/// Examines the installation in a folder, or returns `None` if the game is not in it.
	#[must_use]
	pub fn at(folder: &Path) -> Option<Self> {
		Self::on_host(folder, &Host::current())
	}

	/// The folder with the executable of the game, which has its own `Resource.cfg`.
	#[must_use]
	pub fn binary_folder(&self) -> Option<PathBuf> {
		with_config(&self.base_game, &BINARY_FOLDERS)
	}

	fn on_host(folder: &Path, host: &Host) -> Option<Self> {
		let base_game = std::iter::once(folder.to_owned())
			.chain(macos::nested_games(folder))
			.find(|folder| {
				with_config(folder, &BINARY_FOLDERS).is_some() && shared_folder(folder).is_some()
			})?;
		Some(Self {
			game_packs: game_packs(&base_game, host),
			user_data: user_data(&base_game, host),
			base_game,
		})
	}
}

/// Finds every installation of the game on this computer.
#[must_use]
pub fn find() -> Vec<Installation> {
	find_on_host(&Host::current())
}

/// Finds the folder of a game or an expansion which has a `Resource.cfg` for its packages.
#[must_use]
pub fn shared_folder(game: &Path) -> Option<PathBuf> {
	with_config(game, &SHARED_FOLDERS)
}

fn with_config(game: &Path, folders: &[&str]) -> Option<PathBuf> {
	folders
		.iter()
		.filter_map(|folder| find_path(game, folder))
		.find(|folder| find_entry(folder, FILE_NAME).is_some())
}

/// What an operating system knows about the user and the game.
struct Host {
	home: PathBuf,
	/// The folder with the applications of every user of a Mac.
	applications: PathBuf,
	documents: PathBuf,
	steam: Option<PathBuf>,
	registered_game: Option<PathBuf>,
	registered_packs: Vec<PathBuf>,
}

impl Host {
	fn current() -> Self {
		let home = std::env::home_dir().unwrap_or_default();
		let host = Self {
			applications: "/Applications".into(),
			documents: home.join("Documents"),
			home,
			steam: None,
			registered_game: None,
			registered_packs: Vec::new(),
		};
		#[cfg(windows)]
		let host = Self {
			documents: windows::documents().unwrap_or(host.documents),
			steam: windows::steam(),
			registered_game: windows::game(),
			registered_packs: windows::game_packs(),
			..host
		};
		host
	}
}

fn find_on_host(host: &Host) -> Vec<Installation> {
	let steam_folders = STEAM_FOLDERS.iter().map(|folder| host.home.join(folder));
	let mut candidates: Vec<_> = host.registered_game.iter().cloned().collect();
	candidates.extend(
		steam_folders
			.chain(host.steam.clone())
			.flat_map(|steam| steam::games(&steam)),
	);
	candidates.extend(
		wine::prefixes(&host.home)
			.iter()
			.flat_map(|prefix| wine::games(&prefix.join("drive_c"))),
	);
	candidates.extend(macos::games(&host.home, &host.applications));
	let mut installations: Vec<_> = candidates
		.iter()
		.filter_map(|folder| Installation::on_host(folder, host))
		.collect();
	let mut seen = HashSet::new();
	installations.retain(|installation| seen.insert(identity(&installation.base_game)));
	installations
}

/// Resolves links, so that a folder found in two ways can be recognised.
fn identity(path: &Path) -> PathBuf {
	path.canonicalize().unwrap_or_else(|_| path.to_owned())
}

fn game_packs(base_game: &Path, host: &Host) -> Vec<PathBuf> {
	let is_pack = |name: &str| PACK_NAME.is_match(name);
	let mut packs = folders_named(base_game, is_pack);
	// Those installed from discs have folders of their own.
	if let Some(parent) = base_game.parent() {
		packs.extend(folders_named(parent, |name| {
			name.starts_with("The Sims 3 ")
		}));
	}
	if host
		.registered_game
		.as_deref()
		.is_some_and(|game| identity(game) == identity(base_game))
	{
		packs.extend(host.registered_packs.iter().cloned());
	}
	if base_game.join("Contents").is_dir()
		&& let Some(folder) = macos::pack_folders(base_game, &host.home, &host.applications)
			.iter()
			.find(|folder| folder.is_dir())
	{
		packs.extend(folders_named(folder, is_pack));
	}
	let mut seen = HashSet::new();
	packs.retain(|pack| shared_folder(pack).is_some() && seen.insert(identity(pack)));
	packs
}

fn folders_named(folder: &Path, is_wanted: impl Fn(&str) -> bool) -> Vec<PathBuf> {
	let entries = fs::read_dir(folder).into_iter().flatten().flatten();
	let mut folders: Vec<_> = entries
		.filter(|entry| is_wanted(&entry.file_name().to_string_lossy()))
		.map(|entry| entry.path())
		.collect();
	folders.sort();
	folders
}

fn user_data(base_game: &Path, host: &Host) -> Option<PathBuf> {
	let prefix =
		steam::prefix_of(base_game).or_else(|| wine::prefix_of(base_game).map(Path::to_owned));
	let documents = match prefix {
		Some(prefix) => wine::documents(&prefix),
		None => vec![host.documents.clone()],
	};
	let last_used = |folder: &PathBuf| -> Option<SystemTime> {
		fs::metadata(find_entry(folder, OPTIONS_FILE)?)
			.and_then(|options| options.modified())
			.ok()
	};
	let mut folders: Vec<_> = documents
		.iter()
		.flat_map(|documents| {
			USER_FOLDERS
				.iter()
				.filter_map(|name| find_path(documents, &format!("{PUBLISHER_FOLDER}/{name}")))
		})
		.collect();
	// The first of those which are equally recent should be used.
	folders.reverse();
	folders.into_iter().max_by_key(last_used)
}

#[cfg(test)]
mod tests {
	use tempfile::TempDir;

	use super::*;

	const MANIFEST: &str = r#""AppState" { "installdir" "The Sims 3" }"#;

	pub(super) fn tree(files: &[(&str, &str)]) -> TempDir {
		let directory = tempfile::tempdir().unwrap();
		for (path, contents) in files {
			let path = directory.path().join(path);
			fs::create_dir_all(path.parent().unwrap()).unwrap();
			fs::write(path, contents).unwrap();
		}
		directory
	}

	fn host(home: &Path) -> Host {
		Host {
			home: home.to_owned(),
			applications: home.join("everyone"),
			documents: home.join("Documents"),
			steam: None,
			registered_game: None,
			registered_packs: Vec::new(),
		}
	}

	#[test]
	fn finds_the_steam_version_with_proton_once() {
		let game = ".local/share/Steam/steamapps/common/The Sims 3";
		let user = ".local/share/Steam/steamapps/compatdata/47890/pfx/drive_c/users/steamuser/Documents/Electronic Arts/The Sims 3";
		let directory = tree(&[
			(
				".local/share/Steam/steamapps/appmanifest_47890.acf",
				MANIFEST,
			),
			(&format!("{game}/Game/Bin/Resource.cfg"), ""),
			(&format!("{game}/GameData/Shared/Resource.cfg"), ""),
			(&format!("{game}/EP1/GameData/Shared/Resource.cfg"), ""),
			(&format!("{game}/EP2/unrelated"), ""),
			(&format!("{game}/Support/GameData/Shared/Resource.cfg"), ""),
			(&format!("{user}/Mods/Resource.cfg"), ""),
		]);
		let home = directory.path();
		let host = Host {
			steam: Some(home.join(".local/share/../share/Steam")),
			..host(home)
		};

		assert_eq!(
			find_on_host(&host),
			[Installation {
				base_game: home.join(game),
				game_packs: vec![home.join(game).join("EP1")],
				user_data: Some(home.join(user)),
			}]
		);
	}

	#[test]
	fn finds_the_disc_version_in_a_prefix_with_its_expansions_beside_it() {
		let publisher = ".wine/drive_c/Program Files/Electronic Arts";
		let directory = tree(&[
			(&format!("{publisher}/The Sims 3/Game/Bin/Resource.cfg"), ""),
			(
				&format!("{publisher}/The Sims 3/GameData/Shared/Resource.cfg"),
				"",
			),
			(
				&format!("{publisher}/The Sims 3 Pets/GameData/Shared/Resource.cfg"),
				"",
			),
		]);
		let home = directory.path();

		assert_eq!(
			find_on_host(&host(home)),
			[Installation {
				base_game: home.join(publisher).join("The Sims 3"),
				game_packs: vec![home.join(publisher).join("The Sims 3 Pets")],
				user_data: None,
			}]
		);
	}

	#[test]
	fn finds_the_mac_version_inside_its_launcher() {
		let game = "everyone/EA Games/Sims3Launcher.app/Contents/Resources/The Sims 3.app";
		let pack = "everyone/EA Games/The Sims 3 Packs/EP01";
		let directory = tree(&[
			(&format!("{game}/Contents/Resources/Resource.cfg"), ""),
			(&format!("{game}/Contents/GameData/Shared/Resource.cfg"), ""),
			(&format!("{pack}/GameData/Shared/Resource.cfg"), ""),
			("Documents/Electronic Arts/Die Sims 3/Options.ini", ""),
		]);
		let home = directory.path();

		let found = find_on_host(&host(home));

		assert_eq!(
			found,
			[Installation {
				base_game: home.join(game),
				game_packs: vec![home.join(pack)],
				user_data: Some(home.join("Documents/Electronic Arts/Die Sims 3")),
			}]
		);
		assert_eq!(
			found[0].binary_folder(),
			Some(home.join(game).join("Contents/Resources"))
		);
	}

	#[test]
	fn uses_registered_expansions_only_for_the_registered_game() {
		let directory = tree(&[
			("a/Game/Bin/Resource.cfg", ""),
			("a/GameData/Shared/Resource.cfg", ""),
			("b/Game/Bin/Resource.cfg", ""),
			("b/GameData/Shared/Resource.cfg", ""),
			("packs/Pets/GameData/Shared/Resource.cfg", ""),
		]);
		let home = directory.path();
		let pack = home.join("packs/Pets");
		let host = Host {
			registered_game: Some(home.join("a")),
			registered_packs: vec![pack.clone(), home.join("removed")],
			..host(home)
		};
		let packs_of = |game: &str| {
			Installation::on_host(&home.join(game), &host)
				.unwrap()
				.game_packs
		};

		assert_eq!(packs_of("a"), [pack]);
		assert!(packs_of("b").is_empty());
		assert_eq!(find_on_host(&host).len(), 1);
	}

	#[test]
	fn prefers_the_user_folder_which_the_game_has_used() {
		let directory = tree(&[
			("Documents/Electronic Arts/The Sims 3/x", ""),
			("Documents/Electronic Arts/De Sims 3/Options.ini", ""),
		]);
		let home = directory.path();
		let folders = home.join("Documents/Electronic Arts");
		let found = || user_data(&home.join("game"), &host(home));

		assert_eq!(found(), Some(folders.join("De Sims 3")));

		fs::remove_file(folders.join("De Sims 3/Options.ini")).unwrap();

		assert_eq!(found(), Some(folders.join("The Sims 3")));
	}

	#[test]
	fn does_not_mistake_another_folder_for_the_game() {
		let directory = tree(&[("Game/Bin/Resource.cfg", "")]);

		assert_eq!(Installation::at(directory.path()), None);
	}
}

// SPDX-License-Identifier: BSL-1.0
//! Finds the game in the registry of Windows.

use std::path::PathBuf;

use winreg::RegKey;
use winreg::enums::{HKEY_CURRENT_USER, HKEY_LOCAL_MACHINE, KEY_READ, KEY_WOW64_32KEY};

const GAMES: &str = r"SOFTWARE\Sims";
const BASE_GAME: &str = "The Sims 3";
const SHELL_FOLDERS: &str = r"Software\Microsoft\Windows\CurrentVersion\Explorer\Shell Folders";

fn open(path: &str) -> Option<RegKey> {
	RegKey::predef(HKEY_LOCAL_MACHINE)
		.open_subkey_with_flags(path, KEY_READ | KEY_WOW64_32KEY)
		.ok()
}

fn folder(path: &str, value: &str) -> Option<PathBuf> {
	let folder: String = open(path)?.get_value(value).ok()?;
	(!folder.is_empty()).then(|| folder.into())
}

pub(super) fn steam() -> Option<PathBuf> {
	folder(r"SOFTWARE\Valve\Steam", "InstallPath")
}

pub(super) fn game() -> Option<PathBuf> {
	folder(&format!(r"{GAMES}\{BASE_GAME}"), "Install Dir")
}

/// Lists the folders of the expansions which were not installed by Steam.
pub(super) fn game_packs() -> Vec<PathBuf> {
	let Some(games) = open(GAMES) else {
		return Vec::new();
	};
	games
		.enum_keys()
		.flatten()
		.filter(|name| name.starts_with(BASE_GAME) && name != BASE_GAME)
		.filter_map(|name| folder(&format!(r"{GAMES}\{name}"), "Install Dir"))
		.collect()
}

/// Gets the user's document folder, which can have been moved.
pub(super) fn documents() -> Option<PathBuf> {
	let folders = RegKey::predef(HKEY_CURRENT_USER)
		.open_subkey(SHELL_FOLDERS)
		.ok()?;
	let folder: String = folders.get_value("Personal").ok()?;
	Some(folder.into())
}

#[cfg(test)]
mod tests {
	use super::*;

	#[test]
	fn finds_the_document_folder() {
		assert!(documents().is_some_and(|folder| folder.is_absolute()));
	}

	#[test]
	fn finds_nothing_for_a_missing_key() {
		assert_eq!(folder(r"SOFTWARE\TinyUIFixForTS3\Missing", "x"), None);
	}
}

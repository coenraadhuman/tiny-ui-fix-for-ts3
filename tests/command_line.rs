// SPDX-License-Identifier: BSL-1.0
//! Runs the program as a player would.

use std::fs;
use std::path::Path;
use std::process::{Command, Output};

use tempfile::TempDir;
use tiny_ui_fix_for_ts3::dbpf::PackageReader;
use tiny_ui_fix_for_ts3::resource_keys::{OWN_ASSEMBLY, UI};

/// The folder of the game, for the test which needs it.
const GAME_VARIABLE: &str = "SIMS_3_FOLDER";

fn run(home: &Path, arguments: &[&str]) -> Output {
	Command::new(env!("CARGO_BIN_EXE_tiny-ui-fix-for-ts3"))
		.args(arguments)
		.env("HOME", home)
		.env("USERPROFILE", home)
		.output()
		.unwrap()
}

fn output(output: &Output) -> String {
	let text = [&output.stdout[..], &output.stderr].concat();
	String::from_utf8_lossy(&text).into_owned()
}

/// Makes what looks like an installation of the game, but has none of its packages.
fn empty_game() -> TempDir {
	let directory = tempfile::tempdir().unwrap();
	for folder in ["game/Game/Bin", "game/GameData/Shared"] {
		let folder = directory.path().join(folder);
		fs::create_dir_all(&folder).unwrap();
		fs::write(folder.join("Resource.cfg"), "").unwrap();
	}
	fs::create_dir_all(directory.path().join("user/Mods/TinyUIFix")).unwrap();
	directory
}

#[test]
fn explains_what_to_do_when_the_game_is_not_there() {
	let directory = tempfile::tempdir().unwrap();
	let folder = directory.path().to_str().unwrap();

	let result = run(
		directory.path(),
		&["generate", "--ui-scale", "2", "--game", folder],
	);

	assert!(!result.status.success());
	assert!(output(&result).contains("The Sims 3 is not in"));
}

#[test]
fn rejects_scales_which_make_no_sense() {
	let directory = tempfile::tempdir().unwrap();
	for scale in ["0", "-1", "NaN", "inf", "big"] {
		let result = run(
			directory.path(),
			&["generate", &format!("--ui-scale={scale}")],
		);

		assert!(!result.status.success(), "{scale}");
		assert!(output(&result).contains("greater than 0"), "{scale}");
	}
}

#[test]
fn never_overwrites_the_file_given_as_output() {
	let directory = empty_game();
	let file = directory.path().join("mine.package");
	fs::write(&file, "mine").unwrap();
	let game = directory.path().join("game");

	let result = run(
		directory.path(),
		&[
			"generate",
			"--ui-scale=2",
			"--game",
			game.to_str().unwrap(),
			"--output",
			file.to_str().unwrap(),
		],
	);

	assert!(!result.status.success());
	assert!(output(&result).contains("already exists"));
	assert_eq!(fs::read(&file).unwrap(), b"mine");
}

#[test]
fn changes_no_mods_when_generating_fails() {
	let directory = empty_game();
	let (game, user) = (directory.path().join("game"), directory.path().join("user"));

	let result = run(
		directory.path(),
		&[
			"generate",
			"--ui-scale=2",
			"--game",
			game.to_str().unwrap(),
			"--user-data",
			user.to_str().unwrap(),
		],
	);

	assert!(!result.status.success());
	assert!(output(&result).contains("an assembly to patch is missing"));
	assert!(!user.join("Mods/Resource.cfg").exists());
	assert!(!user.join("Mods/TinyUIFix/tiny-ui-fix.package").exists());
}

#[test]
fn uninstalls_the_package() {
	let directory = empty_game();
	let (game, user) = (directory.path().join("game"), directory.path().join("user"));
	let package = user.join("Mods/TinyUIFix/tiny-ui-fix.package");
	fs::write(&package, "").unwrap();
	let arguments = [
		"uninstall",
		"--game",
		game.to_str().unwrap(),
		"--user-data",
		user.to_str().unwrap(),
	];

	assert!(output(&run(directory.path(), &arguments)).contains("Removed"));
	assert!(!package.exists());
	assert!(output(&run(directory.path(), &arguments)).contains("no package to remove"));
}

#[test]
#[ignore = "needs the game: set SIMS_3_FOLDER to its folder"]
fn scales_the_real_game() {
	let game = std::env::var(GAME_VARIABLE).expect("SIMS_3_FOLDER is set");
	let directory = tempfile::tempdir().unwrap();
	let arguments = [
		"generate",
		"--ui-scale=1.5",
		"--game",
		&game,
		"--user-data",
		directory.path().to_str().unwrap(),
	];

	let result = run(directory.path(), &arguments);

	assert!(result.status.success(), "{}", output(&result));
	let package = directory.path().join("Mods/TinyUIFix/tiny-ui-fix.package");
	let first = fs::read(&package).unwrap();
	let config = fs::read(directory.path().join("Mods/Resource.cfg")).unwrap();
	let reader = PackageReader::open(std::io::Cursor::new(&first)).unwrap();
	for key in [OWN_ASSEMBLY, UI] {
		assert_eq!(
			reader
				.entries()
				.iter()
				.filter(|entry| entry.key == key)
				.count(),
			1
		);
	}

	assert!(run(directory.path(), &arguments).status.success());
	assert!(fs::read(&package).unwrap() == first, "the result is stable");
	assert_eq!(
		fs::read(directory.path().join("Mods/Resource.cfg")).unwrap(),
		config
	);
}

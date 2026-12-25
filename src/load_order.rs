// SPDX-License-Identifier: BSL-1.0
//! Determines which packages the game loads, and which of them take precedence.

use std::cmp::Reverse;
use std::fs;
use std::io;
use std::path::{Path, PathBuf};

use thiserror::Error;

use crate::install::{Installation, shared_folder};
use crate::mods_folder;
use crate::resource_cfg::{
	Directive, FILE_NAME, Priority, find_entry, parse_directives, resolve as resolve_config,
};

/// Packages with scripts, which the game loads without them being in a `Resource.cfg`.
const SCRIPT_PACKAGES: [&str; 3] = ["gameplay.package", SCRIPTS_PACKAGE, "simcore.package"];
/// The package with the assemblies which every version of the game has.
pub const SCRIPTS_PACKAGE: &str = "scripts.package";

/// Why it could not be determined what the game loads.
#[derive(Debug, Error)]
pub enum LoadOrderError {
	#[error("the game's own folders are missing from `{0}`")]
	NotTheGame(PathBuf),
	#[error("could not read the folder `{folder}`")]
	Io {
		folder: PathBuf,
		#[source]
		source: io::Error,
	},
}

/// A package which the game loads.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Package {
	pub path: PathBuf,
	/// The path within the `Mods` folder, with forward slashes, if it is a mod.
	pub mod_path: Option<String>,
	pub priority: Priority,
}

/// The packages which the game loads.
#[derive(Debug, Default, PartialEq, Eq)]
pub struct LoadOrder {
	/// Starts with the package which takes precedence over every other.
	pub packages: Vec<Package>,
	pub warnings: Vec<String>,
}

/// Whether the package which this program generates is part of a load order.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum OwnPackage {
	Included,
	LeftOut,
}

impl LoadOrder {
	/// Determines what an installation of the game loads.
	///
	/// # Errors
	/// Fails if the folders of the game or of the mods cannot be read.
	pub fn of(installation: &Installation, own: OwnPackage) -> Result<Self, LoadOrderError> {
		let not_the_game = || LoadOrderError::NotTheGame(installation.base_game.clone());
		let shared = shared_folder(&installation.base_game).ok_or_else(not_the_game)?;
		let binaries = installation.binary_folder().ok_or_else(not_the_game)?;
		let mut scripts = vec![Directive::Priority(Some(i32::MIN.to_string()))];
		scripts.extend(SCRIPT_PACKAGES.map(|name| Directive::PackedFile(name.to_owned())));

		let mut order = Self::default();
		order.add_folder(&shared, &[], None)?;
		order.add_folder(&binaries, &scripts, None)?;
		for pack in &installation.game_packs {
			match shared_folder(pack) {
				Some(folder) => order.add_folder(&folder, &[], None)?,
				None => order.warnings.push(format!(
					"the folder `{}` has no data of an expansion",
					pack.display()
				)),
			}
		}
		if let Some(user_data) = &installation.user_data
			&& let Some(mods) = find_entry(user_data, mods_folder::NAME)
		{
			if find_entry(&mods, FILE_NAME).is_some() {
				order.add_folder(&mods, &[], Some(own))?;
			} else {
				order.warnings.push(format!(
					"no mods are loaded, because there is no {FILE_NAME} in `{}`",
					mods.display()
				));
			}
		}
		order
			.packages
			.sort_by_key(|package| Reverse(package.priority));
		Ok(order)
	}

	/// Lists which of the packages are not certain to be overridden by the given one.
	#[must_use]
	pub fn overriding(&self, own: &Path, sources: &[PathBuf]) -> Vec<&Package> {
		let own_priority = self
			.packages
			.iter()
			.find(|package| package.path == own)
			.map(|package| package.priority);
		self.packages
			.iter()
			.take_while(|package| Some(package.priority) >= own_priority)
			.filter(|package| package.path != own && sources.contains(&package.path))
			.collect()
	}

	/// Adds the packages of a folder, which is that of the mods if `own` is given.
	fn add_folder(
		&mut self,
		folder: &Path,
		extra: &[Directive],
		own: Option<OwnPackage>,
	) -> Result<(), LoadOrderError> {
		let error = |source| LoadOrderError::Io {
			folder: folder.to_owned(),
			source,
		};
		let mut directives = match find_entry(folder, FILE_NAME) {
			Some(path) => {
				let config = fs::read(path).map_err(error)?;
				parse_directives(&String::from_utf8_lossy(&config))
			}
			None => Vec::new(),
		};
		directives.extend_from_slice(extra);
		let ignored: &[&str] = match own {
			Some(OwnPackage::LeftOut) => &[mods_folder::PACKAGE],
			_ => &[],
		};
		let is_mod = own.is_some();
		let resolved = resolve_config(&directives, folder, ignored, is_mod).map_err(error)?;
		self.warnings.extend(resolved.warnings);
		for (priority, files) in resolved.by_priority {
			self.packages.extend(files.into_iter().map(|file| Package {
				path: folder.join(&file),
				priority,
				mod_path: is_mod.then_some(file),
			}));
		}
		Ok(())
	}
}

#[cfg(test)]
pub(crate) mod tests {
	use tempfile::TempDir;

	use super::*;

	/// Makes a small installation with the given extra files.
	pub(crate) fn game_with(files: &[(&str, &[u8])]) -> (TempDir, Installation) {
		let directory = tempfile::tempdir().unwrap();
		let config = b"Priority -5\r\nPackedFile *.package\r\n".as_slice();
		let own_files = [
			("game/Game/Bin/Resource.cfg", config),
			("game/GameData/Shared/Resource.cfg", config),
			(
				"pack/GameData/Shared/Resource.cfg",
				b"Priority -3\nPackedFile *.package",
			),
		];
		for (path, contents) in own_files.iter().chain(files) {
			let path = directory.path().join(path);
			fs::create_dir_all(path.parent().unwrap()).unwrap();
			fs::write(path, contents).unwrap();
		}
		let installation = Installation {
			base_game: directory.path().join("game"),
			game_packs: vec![directory.path().join("pack")],
			user_data: Some(directory.path().join("user")),
		};
		(directory, installation)
	}

	fn names(order: &LoadOrder) -> Vec<String> {
		order
			.packages
			.iter()
			.map(|package| {
				let name = package.path.file_name().unwrap();
				name.to_string_lossy().into_owned()
			})
			.collect()
	}

	#[test]
	fn orders_mods_before_expansions_before_the_game_before_its_scripts() {
		let (_directory, installation) = game_with(&[
			("game/GameData/Shared/base.package", b""),
			("pack/GameData/Shared/pack.package", b""),
			("user/mods/Resource.cfg", b"PackedFile */*.package"),
			("user/mods/Sub/low.package", b""),
			("user/mods/Sub/Tiny-UI-Fix.package", b""),
		]);

		let order = LoadOrder::of(&installation, OwnPackage::LeftOut).unwrap();

		assert_eq!(
			names(&order),
			["low.package", "pack.package", "base.package"]
		);
		let mod_paths: Vec<_> = order
			.packages
			.iter()
			.map(|package| package.mod_path.as_deref())
			.collect();
		assert_eq!(mod_paths, [Some("Sub/low.package"), None, None]);
		assert!(order.warnings.is_empty());
		let with_own = LoadOrder::of(&installation, OwnPackage::Included).unwrap();
		assert_eq!(with_own.packages.len(), 4);
	}

	#[test]
	fn loads_the_scripts_last_even_if_no_config_has_them() {
		let (directory, installation) = game_with(&[
			("game/Game/Bin/scripts.package", b""),
			("game/Game/Bin/simcore.package", b""),
			("game/GameData/Shared/base.package", b""),
		]);
		fs::write(directory.path().join("game/Game/Bin/Resource.cfg"), "").unwrap();

		let order = LoadOrder::of(&installation, OwnPackage::LeftOut).unwrap();

		assert_eq!(
			names(&order),
			["base.package", "scripts.package", "simcore.package"]
		);
	}

	#[test]
	fn warns_about_mods_without_a_config_and_expansions_without_data() {
		let (directory, mut installation) = game_with(&[("user/Mods/a.package", b"")]);
		installation
			.game_packs
			.push(directory.path().join("removed"));

		let order = LoadOrder::of(&installation, OwnPackage::LeftOut).unwrap();

		assert!(order.packages.is_empty());
		assert_eq!(order.warnings.len(), 2);
	}

	#[test]
	fn lists_the_mods_which_override_another() {
		let (directory, installation) = game_with(&[
			(
				"user/Mods/Resource.cfg",
				b"Priority 5\nPackedFile a.package\nPackedFile own.package\nPackedFile x.package\nPriority 1\nPackedFile *.package",
			),
			("user/Mods/a.package", b""),
			("user/Mods/own.package", b""),
			("user/Mods/x.package", b""),
			("user/Mods/low.package", b""),
		]);
		let mods = directory.path().join("user/Mods");
		let order = LoadOrder::of(&installation, OwnPackage::Included).unwrap();
		let sources = ["a.package", "low.package"].map(|name| mods.join(name));

		let overriding = order.overriding(&mods.join("own.package"), &sources);

		let paths: Vec<_> = overriding.iter().map(|package| &package.path).collect();
		assert_eq!(paths, [&sources[0]]);
	}

	#[test]
	fn fails_without_the_game() {
		let (directory, mut installation) = game_with(&[]);
		installation.base_game = directory.path().join("removed");

		assert!(matches!(
			LoadOrder::of(&installation, OwnPackage::LeftOut),
			Err(LoadOrderError::NotTheGame(_))
		));
	}
}

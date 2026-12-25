// SPDX-License-Identifier: BSL-1.0
//! Adds the generated package to the player's mods, and removes it.

use std::fs::{self, File};
use std::io::{self, Write};
use std::path::{Path, PathBuf};

use thiserror::Error;

use crate::resource_cfg::{FILE_NAME, find_entry, packed_files, parse_directives};

/// The folder of the mods, in that of the player's data.
pub const NAME: &str = "Mods";
/// The file name of the generated package.
pub const PACKAGE: &str = "tiny-ui-fix.package";
const FOLDER: &str = "TinyUIFix";
/// Where the package was put by version 1.0.3 and older.
const OLD_FOLDER: &str = "Overrides";
const DIRECTIVE: &str = "TinyUIFix/tiny-ui-fix.package";
const FIRST_PRIORITY: i32 = 10_000;
const PRIORITY_STEP: i32 = 100;
const BYTE_ORDER_MARK: &[u8] = b"\xEF\xBB\xBF";

/// Why the mods could not be changed.
#[derive(Debug, Error)]
#[error("could not change `{path}`")]
pub struct ModsFolderError {
	path: PathBuf,
	#[source]
	source: io::Error,
}

/// Makes an error out of what went wrong with a path.
fn at(path: &Path) -> impl FnOnce(io::Error) -> ModsFolderError {
	let path = path.to_owned();
	|source| ModsFolderError { path, source }
}

/// The folder with the player's mods.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ModsFolder(PathBuf);

impl ModsFolder {
	/// Refers to the folder in that of the player's data, which does not have to exist yet.
	#[must_use]
	pub fn of(user_data: &Path) -> Self {
		Self(entry(user_data, NAME))
	}

	/// Where the generated package is or will be.
	#[must_use]
	pub fn package(&self) -> PathBuf {
		entry(&entry(&self.0, FOLDER), PACKAGE)
	}

	/// Adds the package, or replaces the one which was generated before, and has the game load it.
	///
	/// # Errors
	/// Fails if a folder or file cannot be changed, in which case the file is as it was.
	pub fn install(&self, package: &[u8]) -> Result<PathBuf, ModsFolderError> {
		let path = self.package();
		if let Some(folder) = path.parent() {
			fs::create_dir_all(folder).map_err(at(folder))?;
		}
		replace(&path, package)?;
		self.remove_old_package()?;

		let config = self.config()?;
		let directives = parse_directives(&String::from_utf8_lossy(&config.contents));
		let packed_files = packed_files(&directives, &self.0).map_err(at(&self.0))?;
		let is_own = |glob: &str| glob.replace('\\', "/").eq_ignore_ascii_case(DIRECTIVE);
		if !packed_files
			.iter()
			.any(|file| file.depth == 0 && is_own(&file.glob))
		{
			let greatest = packed_files.iter().map(|file| file.level).max();
			config.prepend(priority_above(greatest.map(|level| level.max(0))))?;
		}
		Ok(path)
	}

	/// Has the game load the package after everything with the given priority.
	///
	/// # Errors
	/// Fails if the `Resource.cfg` file cannot be changed.
	pub fn load_after(&self, level: i32) -> Result<(), ModsFolderError> {
		self.config()?.prepend(priority_above(Some(level)))
	}

	/// Removes the package, and returns whether there was one.
	///
	/// The `Resource.cfg` file is left alone, as a missing package does not matter to the game.
	///
	/// # Errors
	/// Fails if the package cannot be removed.
	pub fn uninstall(&self) -> Result<bool, ModsFolderError> {
		let path = self.package();
		let removed_old = self.remove_old_package()?;
		let removed = remove(&path)?;
		if let Some(folder) = path.parent().filter(|_| removed) {
			// Anything else in the folder is not this program's to remove.
			let _ = fs::remove_dir(folder);
		}
		Ok(removed || removed_old)
	}

	fn remove_old_package(&self) -> Result<bool, ModsFolderError> {
		remove(&entry(&entry(&self.0, OLD_FOLDER), PACKAGE))
	}

	fn config(&self) -> Result<Config, ModsFolderError> {
		let path = entry(&self.0, FILE_NAME);
		let contents = match fs::read(&path) {
			Err(error) if error.kind() == io::ErrorKind::NotFound => Vec::new(),
			// Any other error must not lead to the file being replaced as if it were empty.
			contents => contents.map_err(at(&path))?,
		};
		Ok(Config { path, contents })
	}
}

struct Config {
	path: PathBuf,
	contents: Vec<u8>,
}

impl Config {
	fn prepend(&self, level: i32) -> Result<(), ModsFolderError> {
		let (mark, rest) = match self.contents.strip_prefix(BYTE_ORDER_MARK) {
			Some(rest) => (BYTE_ORDER_MARK, rest),
			None => (&[][..], &self.contents[..]),
		};
		let has_unix_lines = !rest.is_empty() && !rest.contains(&b'\r');
		let line_end = if has_unix_lines { "\n" } else { "\r\n" };
		let mut added = format!("Priority {level}\nPackedFile {DIRECTIVE}\nPriority 0\n");
		if !rest.is_empty() {
			added.push('\n');
		}
		let added = added.replace('\n', line_end);
		replace(&self.path, &[mark, added.as_bytes(), rest].concat())
	}
}

const fn priority_above(level: Option<i32>) -> i32 {
	match level {
		Some(level) => level.saturating_add(PRIORITY_STEP),
		None => FIRST_PRIORITY,
	}
}

/// Finds an entry regardless of case, or gives the path it would have.
fn entry(folder: &Path, name: &str) -> PathBuf {
	find_entry(folder, name).unwrap_or_else(|| folder.join(name))
}

fn remove(path: &Path) -> Result<bool, ModsFolderError> {
	match fs::remove_file(path) {
		Ok(()) => Ok(true),
		Err(error) if error.kind() == io::ErrorKind::NotFound => Ok(false),
		Err(error) => Err(at(path)(error)),
	}
}

/// Replaces a file as a whole, so that it is never left half written.
fn replace(path: &Path, contents: &[u8]) -> Result<(), ModsFolderError> {
	// A link, as mod managers make them, has to stay one.
	let path = &path.canonicalize().unwrap_or_else(|_| path.to_owned());
	let mut name = path.as_os_str().to_owned();
	name.push(".partial");
	let partial = PathBuf::from(name);
	let write = || {
		let mut file = File::create(&partial)?;
		file.write_all(contents)?;
		if let Ok(metadata) = fs::metadata(path) {
			file.set_permissions(metadata.permissions())?;
		}
		file.sync_all()?;
		drop(file);
		fs::rename(&partial, path)
	};
	write().map_err(|error| {
		let _ = fs::remove_file(&partial);
		at(path)(error)
	})
}

#[cfg(test)]
mod tests {
	use tempfile::TempDir;

	use super::*;

	fn folder(config: Option<&str>) -> (TempDir, ModsFolder) {
		let directory = tempfile::tempdir().unwrap();
		if let Some(config) = config {
			fs::create_dir(directory.path().join("Mods")).unwrap();
			fs::write(directory.path().join("Mods/Resource.cfg"), config).unwrap();
		}
		let mods = ModsFolder::of(directory.path());
		(directory, mods)
	}

	fn config_after_installing(config: Option<&str>) -> String {
		let (directory, mods) = folder(config);
		mods.install(b"package").unwrap();
		assert_eq!(fs::read(mods.package()).unwrap(), b"package");
		fs::read_to_string(directory.path().join("Mods/Resource.cfg")).unwrap()
	}

	#[test]
	fn makes_a_config_when_there_is_none() {
		assert_eq!(
			config_after_installing(None),
			"Priority 10000\r\nPackedFile TinyUIFix/tiny-ui-fix.package\r\nPriority 0\r\n"
		);
	}

	#[test]
	fn takes_precedence_over_what_is_in_the_config_and_keeps_it() {
		assert_eq!(
			config_after_installing(Some("Priority 500\nPackedFile Packages/*.package\n")),
			"Priority 600\nPackedFile TinyUIFix/tiny-ui-fix.package\nPriority 0\n\n\
			Priority 500\nPackedFile Packages/*.package\n"
		);
		assert_eq!(
			config_after_installing(Some("\u{feff}Priority -5\r\nPackedFile a.package")),
			"\u{feff}Priority 100\r\nPackedFile TinyUIFix/tiny-ui-fix.package\r\nPriority 0\r\n\r\n\
			Priority -5\r\nPackedFile a.package"
		);
	}

	#[test]
	fn leaves_a_config_which_already_has_the_package() {
		for config in [
			"PackedFile tinyuifix\\tiny-ui-fix.package",
			"Priority 5\nPackedFile \"TinyUIFix/tiny-ui-fix.package\"\n",
		] {
			assert_eq!(config_after_installing(Some(config)), config);
		}
	}

	#[test]
	fn never_exceeds_the_greatest_priority() {
		let config = format!("Priority {}\nPackedFile a.package", i32::MAX);

		assert!(
			config_after_installing(Some(&config))
				.starts_with(&format!("Priority {}\nPackedFile Tiny", i32::MAX))
		);
	}

	#[test]
	fn can_be_loaded_after_another_mod() {
		let (directory, mods) = folder(Some("a\n"));

		mods.load_after(700).unwrap();

		assert_eq!(
			fs::read_to_string(directory.path().join("Mods/Resource.cfg")).unwrap(),
			"Priority 800\nPackedFile TinyUIFix/tiny-ui-fix.package\nPriority 0\n\na\n"
		);
	}

	#[test]
	fn replaces_the_packages_of_this_and_of_old_versions() {
		let (directory, mods) = folder(Some(""));
		let old = directory.path().join("Mods/overrides/tiny-ui-fix.package");
		fs::create_dir(old.parent().unwrap()).unwrap();
		fs::write(&old, "").unwrap();
		mods.install(b"first").unwrap();

		mods.install(b"second").unwrap();

		assert_eq!(fs::read(mods.package()).unwrap(), b"second");
		assert!(!old.exists() && old.parent().unwrap().exists());
		let left = fs::read_dir(mods.package().parent().unwrap()).unwrap();
		assert_eq!(left.count(), 1);
	}

	#[test]
	fn uninstalls_only_what_it_installed() {
		let (directory, mods) = folder(None);
		assert!(!mods.uninstall().unwrap());

		mods.install(b"").unwrap();
		assert!(mods.uninstall().unwrap());
		assert!(!directory.path().join("Mods/TinyUIFix").exists());

		mods.install(b"").unwrap();
		let other = directory.path().join("Mods/TinyUIFix/other.package");
		fs::write(&other, "").unwrap();
		assert!(mods.uninstall().unwrap());
		assert!(other.exists());
	}

	#[test]
	fn reports_which_path_could_not_be_changed() {
		let directory = tempfile::tempdir().unwrap();
		fs::write(directory.path().join("Mods"), "a file").unwrap();

		let error = ModsFolder::of(directory.path()).install(b"").unwrap_err();

		assert!(error.to_string().contains("TinyUIFix"));
	}

	#[cfg(unix)]
	#[test]
	fn does_not_replace_a_config_which_cannot_be_read() {
		let (directory, mods) = folder(Some(""));
		let config = directory.path().join("Mods/Resource.cfg");
		fs::remove_file(&config).unwrap();
		std::os::unix::fs::symlink(&config, &config).unwrap();

		assert!(mods.load_after(0).is_err());
		assert!(config.is_symlink());
	}

	#[cfg(unix)]
	#[test]
	fn keeps_a_linked_config_linked() {
		let (directory, mods) = folder(Some("a\n"));
		let link = directory.path().join("Mods/Resource.cfg");
		let target = directory.path().join("elsewhere.cfg");
		fs::rename(&link, &target).unwrap();
		std::os::unix::fs::symlink(&target, &link).unwrap();

		mods.load_after(0).unwrap();

		assert!(link.is_symlink());
		assert!(fs::read_to_string(target).unwrap().ends_with("a\n"));
	}
}

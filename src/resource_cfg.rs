// SPDX-License-Identifier: BSL-1.0
//! Resolves which packages a `Resource.cfg` file makes the game load, and in what order.

use std::collections::{BTreeMap, BTreeSet, HashSet};
use std::fs;
use std::io;
use std::path::{Path, PathBuf};
use std::sync::LazyLock;

use icu_collator::options::CollatorOptions;
use icu_collator::{Collator, CollatorBorrowed};
use regex::{Regex, RegexBuilder};

pub const FILE_NAME: &str = "Resource.cfg";
const WILDCARDS: [char; 2] = ['*', '?'];

static LINE: LazyLock<Regex> = LazyLock::new(|| {
	const OPERAND: &str = r#"(?:\s+[^"\s]+|\s*"[^"]*")?"#;
	RegexBuilder::new(&format!(
		"^\\s*(DirectoryFiles|End|FileType|Group|PackedFile|Priority|Scan|Select|StopScan)\
		(?:\\s+(?<bare>[^\"\\s]+)|\\s*\"(?<quoted>[^\"]*)\")?(?:{OPERAND}(?:\\s*,{OPERAND})*)?\\s*$"
	))
	.case_insensitive(true)
	.build()
	.expect("the pattern is valid")
});

// .NET's invariant culture orders text by the root collation.
static COLLATOR: LazyLock<CollatorBorrowed<'static>> = LazyLock::new(|| {
	Collator::try_new(Default::default(), CollatorOptions::default())
		.expect("the root collation is built in")
});

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Directive {
	Priority(Option<String>),
	PackedFile(String),
	DirectoryFiles(String),
	Scan(String),
	StopScan,
	Select,
}

/// Extracts the directives which affect the loading of packages, ignoring anything else.
#[must_use]
pub fn parse_directives(text: &str) -> Vec<Directive> {
	text.lines().filter_map(parse_directive).collect()
}

fn parse_directive(line: &str) -> Option<Directive> {
	let captures = LINE.captures(line)?;
	let operand = captures
		.name("bare")
		.or_else(|| captures.name("quoted"))
		.map(|operand| operand.as_str().to_owned());
	match captures[1].to_ascii_lowercase().as_str() {
		"priority" => Some(Directive::Priority(operand)),
		"packedfile" => operand.map(Directive::PackedFile),
		"directoryfiles" => operand.map(Directive::DirectoryFiles),
		"scan" => operand.map(Directive::Scan),
		"stopscan" => Some(Directive::StopScan),
		"select" => Some(Directive::Select),
		_ => None,
	}
}

/// The precedence of a package, where the greatest wins.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct Priority {
	pub is_mod: bool,
	pub level: i32,
	pub depth: usize,
}

/// The packages which a `Resource.cfg` file makes the game load.
#[derive(Debug, Default, PartialEq, Eq)]
pub struct ResolvedFiles {
	/// Paths relative to the base directory, delimited by `/`, in order of precedence.
	pub by_priority: BTreeMap<Priority, Vec<String>>,
	pub warnings: Vec<String>,
}

/// Finds an entry of a directory, regardless of case, as the game expects.
#[must_use]
pub fn find_entry(directory: &Path, name: &str) -> Option<PathBuf> {
	let lowercase_name = name.to_lowercase();
	let mut found = None;
	for entry in fs::read_dir(directory).ok()?.filter_map(Result::ok) {
		let entry_name = entry.file_name();
		if entry_name == name {
			return Some(entry.path());
		}
		if found.is_none() && entry_name.to_string_lossy().to_lowercase() == lowercase_name {
			found = Some(entry.path());
		}
	}
	found
}

/// Finds a path below a directory, delimited by `/`, regardless of case.
#[must_use]
pub fn find_path(directory: &Path, path: &str) -> Option<PathBuf> {
	path.split('/')
		.try_fold(directory.to_owned(), |directory, name| {
			find_entry(&directory, name)
		})
}

fn join(prefix: &str, name: &str) -> String {
	if prefix.is_empty() {
		name.to_owned()
	} else {
		format!("{prefix}/{name}")
	}
}

fn has_wildcard(segment: &str) -> bool {
	segment.contains(WILDCARDS)
}

fn split_path(path: &str) -> impl Iterator<Item = &str> {
	path.split(['/', '\\'])
}

fn has_drive(path: &str) -> bool {
	matches!(path.as_bytes(), [letter, b':', ..] if letter.is_ascii_alphabetic())
}

/// Splits a glob into segments without `.` or resolvable `..`, or `None` when it is absolute.
fn resolve_glob(glob: &str) -> Option<Vec<&str>> {
	let mut resolved = Vec::new();
	let mut ascents = 0;
	for segment in split_path(glob) {
		match segment {
			"." => {}
			".." if resolved.len() > ascents => {
				resolved.pop();
			}
			".." => {
				ascents += 1;
				resolved.push(segment);
			}
			_ if has_drive(segment) => return None,
			_ => resolved.push(segment),
		}
	}
	Some(resolved)
}

/// Compiles glob segments, where a run of `?` matches a single character like in the original.
fn compile_glob(segments: &[&str]) -> Regex {
	let mut pattern = String::from("^");
	for (index, segment) in segments.iter().enumerate() {
		if index > 0 {
			pattern.push('/');
		}
		let mut previous = None;
		for character in segment.chars() {
			match character {
				'*' | '?' if previous == Some(character) => {}
				'*' => pattern.push_str("[^/]*"),
				'?' => pattern.push_str("[^/]"),
				_ => pattern.push_str(&regex::escape(character.encode_utf8(&mut [0; 4]))),
			}
			previous = Some(character);
		}
	}
	pattern.push('$');
	RegexBuilder::new(&pattern)
		.case_insensitive(true)
		.size_limit(usize::MAX)
		.build()
		.expect("everything but the wildcards is escaped")
}

struct Child {
	name: String,
	path: PathBuf,
	is_directory: bool,
}

fn children_of(directory: &Path) -> io::Result<Vec<Child>> {
	let mut children = fs::read_dir(directory)?
		.map(|entry| {
			let entry = entry?;
			let path = entry.path();
			Ok(Child {
				name: entry.file_name().to_string_lossy().into_owned(),
				is_directory: path.is_dir(),
				path,
			})
		})
		.collect::<io::Result<Vec<_>>>()?;
	children.sort_by(|a, b| COLLATOR.compare(&a.name, &b.name));
	Ok(children)
}

/// A `PackedFile` directive.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PackedFile {
	/// Relative to the base directory.
	pub glob: String,
	/// How many directories deep the `Resource.cfg` file with the directive is.
	pub depth: usize,
	pub level: i32,
}

struct Gatherer<'a> {
	base: &'a Path,
	level: i32,
	packed_files: Vec<PackedFile>,
	excluded_directories: BTreeSet<String>,
	warnings: Vec<String>,
}

/// Where a `Resource.cfg` file is, relative to the base directory.
#[derive(Clone, Copy)]
struct Location<'a> {
	directory: &'a Path,
	prefix: &'a str,
	depth: usize,
}

impl Gatherer<'_> {
	/// Gathers directives, and returns whether scanning of the directory should stop.
	fn gather(&mut self, directives: &[Directive], location: Location<'_>) -> io::Result<bool> {
		let mut stopped = false;
		for directive in directives {
			match directive {
				Directive::Priority(level) => self.set_level(level.as_deref()),
				Directive::PackedFile(glob) | Directive::DirectoryFiles(glob) => {
					if matches!(directive, Directive::PackedFile(_)) {
						self.packed_files.push(PackedFile {
							glob: join(location.prefix, glob),
							depth: location.depth,
							level: self.level,
						});
					}
					if !stopped && let Some(segments) = resolve_glob(glob) {
						self.scan(&segments, location)?;
					}
				}
				Directive::Scan(path) => self.scan_directory(path, location)?,
				Directive::StopScan => {
					self.excluded_directories.insert(location.prefix.to_owned());
					stopped = true;
				}
				Directive::Select => self.warnings.push(format!(
					"the `Select` directive in the {FILE_NAME} of `{}` is not supported",
					location.directory.display()
				)),
			}
		}
		Ok(stopped)
	}

	fn set_level(&mut self, level: Option<&str>) {
		match level.map_or(Ok(0), str::parse) {
			Ok(level) => self.level = level,
			Err(_) => self.warnings.push(format!(
				"a {FILE_NAME} file had an invalid `Priority` of `{}`",
				level.unwrap_or_default()
			)),
		}
	}

	fn gather_from(&mut self, location: Location<'_>) -> io::Result<bool> {
		match find_entry(location.directory, FILE_NAME).filter(|path| path.is_file()) {
			Some(path) => {
				let text = String::from_utf8_lossy(&fs::read(path)?).into_owned();
				self.gather(&parse_directives(&text), location)
			}
			None => Ok(false),
		}
	}

	fn scan(&mut self, segments: &[&str], location: Location<'_>) -> io::Result<()> {
		let Some((segment, rest)) = segments.split_first() else {
			return Ok(());
		};
		let glob = compile_glob(&[segment]);
		for child in children_of(location.directory)? {
			if !child.is_directory || !glob.is_match(&child.name) {
				continue;
			}
			let prefix = join(location.prefix, &child.name);
			let location = Location {
				directory: &child.path,
				prefix: &prefix,
				depth: location.depth + 1,
			};
			if !self.gather_from(location)? {
				self.scan(rest, location)?;
			}
		}
		Ok(())
	}

	fn scan_directory(&mut self, path: &str, location: Location<'_>) -> io::Result<()> {
		let is_absolute = path.starts_with(['/', '\\']) || has_drive(path);
		let relative = if is_absolute {
			match Path::new(path).strip_prefix(self.base) {
				Ok(relative) => relative.to_string_lossy().into_owned(),
				Err(_) => return Ok(()),
			}
		} else {
			join(location.prefix, path)
		};
		let Some(segments) = resolve_glob(&relative) else {
			return Ok(());
		};

		let mut directory = self.base.to_owned();
		let mut names = Vec::new();
		for segment in segments.into_iter().filter(|segment| !segment.is_empty()) {
			let Some(found) =
				find_entry(&directory, segment).filter(|path| segment != ".." && path.is_dir())
			else {
				return Ok(());
			};
			names.extend(
				found
					.file_name()
					.map(|name| name.to_string_lossy().into_owned()),
			);
			directory = found;
		}
		if names.is_empty() {
			return Ok(());
		}
		self.gather_from(Location {
			directory: &directory,
			prefix: &names.join("/"),
			depth: location.depth + 1 + names.len(),
		})?;
		Ok(())
	}
}

fn precedes(a: &PackedFile, b: &PackedFile) -> bool {
	if a.depth != b.depth {
		return a.depth > b.depth;
	}
	let a: Vec<_> = split_path(&a.glob).collect();
	let b: Vec<_> = split_path(&b.glob).collect();
	let directories = a.len().min(b.len()) - 1;
	a[..directories]
		.iter()
		.zip(&b[..directories])
		.map(|(a, b)| (has_wildcard(a), has_wildcard(b)))
		.find(|(a, b)| a != b)
		.is_some_and(|(a, _)| !a)
}

/// Sorts by precedence, which is not a total order, so the standard sort might panic.
fn sort_by_precedence(files: Vec<PackedFile>) -> Vec<PackedFile> {
	let mut sorted: Vec<PackedFile> = Vec::with_capacity(files.len());
	for file in files {
		let after = sorted.iter().rposition(|other| !precedes(&file, other));
		sorted.insert(after.map_or(0, |index| index + 1), file);
	}
	sorted
}

struct FileLister<'a> {
	excluded_directories: &'a BTreeSet<String>,
	greatest_depth: usize,
	files_by_depth: BTreeMap<usize, HashSet<String>>,
}

impl FileLister<'_> {
	fn list(&mut self, directory: &Path, prefix: &str, depth: usize) -> io::Result<()> {
		if self.excluded_directories.contains(prefix) {
			return Ok(());
		}
		for child in children_of(directory)? {
			let path = join(prefix, &child.name);
			if !child.is_directory {
				self.files_by_depth.entry(depth).or_default().insert(path);
			} else if depth < self.greatest_depth {
				self.list(&child.path, &path, depth + 1)?;
			}
		}
		Ok(())
	}
}

fn gather<'a>(directives: &[Directive], base: &'a Path) -> io::Result<Gatherer<'a>> {
	let mut gatherer = Gatherer {
		base,
		level: 0,
		packed_files: Vec::new(),
		excluded_directories: BTreeSet::new(),
		warnings: Vec::new(),
	};
	gatherer.gather(
		directives,
		Location {
			directory: base,
			prefix: "",
			depth: 0,
		},
	)?;
	Ok(gatherer)
}

/// Gets the `PackedFile` directives of the `Resource.cfg` in `base`, and those it leads to.
///
/// # Errors
/// Fails if a directory or `Resource.cfg` file cannot be read.
pub fn packed_files(directives: &[Directive], base: &Path) -> io::Result<Vec<PackedFile>> {
	Ok(gather(directives, base)?.packed_files)
}

/// Resolves the files loaded because of the directives of the `Resource.cfg` in `base`.
///
/// Files with a name in `ignored_names` are left out.
///
/// # Errors
/// Fails if a directory or `Resource.cfg` file cannot be read.
pub fn resolve(
	directives: &[Directive],
	base: &Path,
	ignored_names: &[&str],
	is_mod: bool,
) -> io::Result<ResolvedFiles> {
	let gatherer = gather(directives, base)?;
	let packed_files = sort_by_precedence(gatherer.packed_files);
	let globs: Vec<_> = packed_files
		.iter()
		.filter_map(|file| Some((resolve_glob(&file.glob)?, file.level)))
		.filter(|(segments, _)| !segments.is_empty())
		.collect();
	let mut lister = FileLister {
		excluded_directories: &gatherer.excluded_directories,
		greatest_depth: globs
			.iter()
			.map(|(segments, _)| segments.len())
			.max()
			.unwrap_or(0),
		files_by_depth: BTreeMap::new(),
	};
	lister.list(base, "", 0)?;

	let mut by_priority: BTreeMap<Priority, Vec<String>> = BTreeMap::new();
	for (segments, level) in globs {
		let depth = segments.len() - 1;
		let Some(candidates) = lister.files_by_depth.get_mut(&depth) else {
			continue;
		};
		let glob = compile_glob(&segments);
		let files = by_priority
			.entry(Priority {
				is_mod,
				level,
				depth,
			})
			.or_default();
		files.extend(
			candidates
				.extract_if(|file| glob.is_match(file))
				.filter(|file| {
					let name = file.rsplit('/').next().unwrap_or(file).to_lowercase();
					!ignored_names
						.iter()
						.any(|ignored| ignored.to_lowercase() == name)
				}),
		);
	}
	by_priority.retain(|_, files| !files.is_empty());
	for files in by_priority.values_mut() {
		files.sort_by(|a, b| COLLATOR.compare(a, b).then_with(|| a.cmp(b)));
	}
	Ok(ResolvedFiles {
		by_priority,
		warnings: gatherer.warnings,
	})
}

#[cfg(test)]
mod tests {
	use tempfile::TempDir;

	use super::*;

	fn tree(files: &[(&str, &str)]) -> TempDir {
		let directory = tempfile::tempdir().unwrap();
		for (path, contents) in files {
			let path = directory.path().join(path);
			fs::create_dir_all(path.parent().unwrap()).unwrap();
			fs::write(path, contents).unwrap();
		}
		directory
	}

	fn resolve_in(files: &[(&str, &str)], cfg: &str) -> Vec<(i32, usize, Vec<String>)> {
		let directory = tree(files);
		resolve(
			&parse_directives(cfg),
			directory.path(),
			&["ignored.package"],
			true,
		)
		.unwrap()
		.by_priority
		.into_iter()
		.map(|(priority, files)| (priority.level, priority.depth, files))
		.collect()
	}

	fn owned(files: &[&str]) -> Vec<String> {
		files.iter().map(|&file| file.to_owned()).collect()
	}

	#[test]
	fn parses_directives_with_bare_and_quoted_operands() {
		assert_eq!(
			parse_directives(
				"# x\n priority 5\r\nPackedFile \"a b/*.package\", c\nGroup x\nStopScan\nPackedFile\nPriority\nnonsense"
			),
			[
				Directive::Priority(Some("5".into())),
				Directive::PackedFile("a b/*.package".into()),
				Directive::StopScan,
				Directive::Priority(None),
			]
		);
	}

	#[test]
	fn finds_paths_regardless_of_case() {
		let directory = tree(&[("GameData/shared/Resource.cfg", "")]);
		let base = directory.path();

		assert_eq!(
			find_path(base, "gamedata/Shared"),
			Some(base.join("GameData/shared"))
		);
		assert_eq!(find_path(base, "GameData/Missing"), None);
	}

	#[test]
	fn lists_the_packed_file_directives_of_every_config() {
		let directory = tree(&[("Sub/Resource.cfg", "Priority 7\nPackedFile *.package")]);
		let directives = parse_directives("Priority 5\nPackedFile a.package\nDirectoryFiles Sub/x");

		let packed_files = packed_files(&directives, directory.path()).unwrap();

		assert_eq!(
			packed_files,
			[
				PackedFile {
					glob: "a.package".into(),
					depth: 0,
					level: 5
				},
				PackedFile {
					glob: "Sub/*.package".into(),
					depth: 1,
					level: 7
				},
			]
		);
	}

	#[test]
	fn assigns_each_file_the_priority_of_the_first_matching_directive() {
		let files = [
			("Packages/b.package", ""),
			("Packages/A.package", ""),
			("Packages/sub/c.package", ""),
			("Packages/ignored.package", ""),
			("x.txt", ""),
		];

		assert_eq!(
			resolve_in(
				&files,
				"Priority 500\nPackedFile Packages\\*.package\nPriority 10\nPackedFile */*/*.package\nPackedFile */*.package"
			),
			[
				(10, 2, owned(&["Packages/sub/c.package"])),
				(500, 1, owned(&["Packages/A.package", "Packages/b.package"]))
			]
		);
	}

	#[test]
	fn follows_nested_configuration_files() {
		let files = [
			("Mods/resource.CFG", "Priority 7\nPackedFile deep/*.package"),
			("Mods/deep/a.package", ""),
			("Other/Resource.cfg", "StopScan"),
			("Other/b.package", ""),
			(
				"Scanned/inner/Resource.cfg",
				"Priority 9\nPackedFile *.package",
			),
			("Scanned/inner/c.package", ""),
		];

		assert_eq!(
			resolve_in(
				&files,
				"PackedFile */*.package\nScan scanned/inner\nScan ../elsewhere\nScan missing"
			),
			[
				(7, 2, owned(&["Mods/deep/a.package"])),
				(9, 2, owned(&["Scanned/inner/c.package"]))
			]
		);
	}

	#[test]
	fn warns_about_what_it_does_not_understand() {
		let directory = tree(&[]);

		let resolved = resolve(
			&parse_directives("Priority high\nSelect x"),
			directory.path(),
			&[],
			false,
		)
		.unwrap();

		assert_eq!(resolved.warnings.len(), 2);
		assert!(resolved.by_priority.is_empty());
	}

	#[test]
	fn resolves_relative_segments_of_globs() {
		assert_eq!(resolve_glob("a/./b/../c"), Some(vec!["a", "c"]));
		assert_eq!(resolve_glob("../../a"), Some(vec!["..", "..", "a"]));
		assert_eq!(resolve_glob("C:\\a"), None);
	}

	#[test]
	fn finds_entries_by_their_real_names() {
		let directory = tree(&[("Mods/Resource.cfg", "")]);

		let found = find_entry(directory.path(), "mods").unwrap();

		assert_eq!(found.file_name().unwrap(), "Mods");
		assert_eq!(find_entry(directory.path(), "missing"), None);
		assert_eq!(find_entry(&directory.path().join("missing"), "x"), None);
	}

	#[test]
	fn mods_outrank_the_game() {
		let game = Priority {
			is_mod: false,
			level: i32::MAX,
			depth: 9,
		};
		let modification = Priority {
			is_mod: true,
			level: i32::MIN,
			depth: 0,
		};

		assert!(modification > game);
	}
}

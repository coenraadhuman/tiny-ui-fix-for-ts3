// SPDX-License-Identifier: BSL-1.0
//! Generates the resources of a package which scales the game's UI.

use std::collections::HashSet;
use std::fs::File;
use std::io::BufReader;
use std::path::{Path, PathBuf};

use thiserror::Error;

use crate::dbpf::{PackageError, PackageReader};
use crate::dotnet::DotNetError;
use crate::dotnet::assemblies::Assemblies;
use crate::dotnet::module::Module;
use crate::in_game::Settings;
use crate::layout::{LayoutError, LocatedWinProc, scale_layout};
use crate::load_order::{LoadOrder, Package, SCRIPTS_PACKAGE};
use crate::patchsets::mods;
use crate::patchsets::nucleus::{self, FingerprintedMod, NucleusError};
use crate::patchsets::vanilla_core;
use crate::resource_key::ResourceKey;
use crate::resource_keys::{CSS, LAYO, OWN_ASSEMBLY, S3SA, SIM_IFACE, STYLE_GUIDE_LAYOUT};
use crate::script_resource::{ScriptMetadata, ScriptResource, ScriptResourceError};
use crate::style_sheet::scale_style_sheet;
use crate::xml::{Document, XmlError};

/// Why no package could be generated.
#[derive(Debug, Error)]
pub enum GenerateError {
	#[error("the game's assemblies could not be patched")]
	Patch(#[from] DotNetError),
	#[error("the mod's own resources could not be made")]
	Nucleus(#[from] NucleusError),
	#[error("a patched assembly could not be stored")]
	Script(#[from] ScriptResourceError),
}

/// The contents of a package which scales the game's UI.
#[derive(Debug, Default)]
pub struct Generated {
	pub resources: Vec<(ResourceKey, Vec<u8>)>,
	pub layouts: usize,
	pub style_sheets: usize,
	pub assemblies: usize,
	/// The packages which something was taken from, and which the generated one must override.
	pub sources: Vec<PathBuf>,
	pub warnings: Vec<String>,
}

/// Generates a package for what the game loads.
///
/// What cannot be scaled is left as it is, with a warning.
///
/// # Errors
/// Fails if one of the assemblies of the game which have to be patched is missing or not as expected.
pub fn generate(
	order: &LoadOrder,
	settings: Settings,
	text_scale: f32,
) -> Result<Generated, GenerateError> {
	let mut generated = Generated::default();
	let sources = gather(order, &mut generated.warnings);

	let mut win_procs = Vec::new();
	let mut assemblies = Assemblies::default();
	for source in &sources {
		for (key, data) in &source.resources {
			let warning = match key.resource_type {
				LAYO if *key == STYLE_GUIDE_LAYOUT => continue,
				LAYO => scaled_layout(*key, data, settings.ui_scale).map(|(layout, found)| {
					generated.resources.push((*key, layout));
					generated.layouts += 1;
					win_procs.extend(found);
				}),
				CSS => scaled_style_sheet(data, text_scale).map(|style_sheet| {
					generated.resources.push((*key, style_sheet));
					generated.style_sheets += 1;
				}),
				_ => assembly(data).map(|module| assemblies.insert(*key, module)),
			}
			.err();
			if let Some(error) = warning {
				generated.warnings.push(format!(
					"resource {key} of `{}` was left as it is: {}",
					source.package.path.display(),
					causes(&error)
				));
			}
		}
	}

	let metadata = game_metadata(order).unwrap_or_else(|| {
		generated.warnings.push(
			"the version of the game could not be determined, so it may warn about unofficial modifications"
				.to_owned(),
		);
		ScriptMetadata::default()
	});
	generated.resources.extend(nucleus::own_resources(
		settings,
		&metadata,
		&fingerprinted_mods(&sources),
	)?);

	generated
		.warnings
		.extend(nucleus::patch_assemblies(&mut assemblies, win_procs)?);
	generated
		.warnings
		.extend(vanilla_core::patch_assemblies(&mut assemblies)?);
	generated
		.warnings
		.extend(mods::patch_assemblies(&mut assemblies));
	for assembly in assemblies.as_slice() {
		if assembly.module.is_edited() {
			let resource = ScriptResource {
				metadata: metadata.clone(),
				assembly: assembly.module.write()?,
			};
			generated
				.resources
				.push((assembly.key, resource.to_bytes()?));
			generated.assemblies += 1;
		}
	}
	generated.sources = sources
		.into_iter()
		.map(|source| source.package.path.clone())
		.collect();
	Ok(generated)
}

/// Describes an error with everything that caused it.
fn causes(error: &dyn std::error::Error) -> String {
	let causes: Vec<_> = std::iter::successors(Some(error), |error| error.source())
		.map(ToString::to_string)
		.collect();
	causes.join(": ")
}

/// Why a resource could not be scaled or read.
#[derive(Debug, Error)]
enum ResourceError {
	#[error("the XML is invalid")]
	Xml(#[from] XmlError),
	#[error("the layout is invalid")]
	Layout(#[from] LayoutError),
	#[error("the style sheet is not UTF-8")]
	Text(#[from] std::str::Utf8Error),
	#[error("the script resource is invalid")]
	Script(#[from] ScriptResourceError),
	#[error("the assembly is invalid")]
	Assembly(#[from] DotNetError),
}

/// A package, and those of its resources which the game uses and this program needs.
struct Source<'a> {
	package: &'a Package,
	/// The keys of everything in the package, whether or not it is needed.
	keys: Vec<ResourceKey>,
	resources: Vec<(ResourceKey, Vec<u8>)>,
}

/// Reads every layout, style sheet and assembly as the game would find it.
fn gather<'a>(order: &'a LoadOrder, warnings: &mut Vec<String>) -> Vec<Source<'a>> {
	let mut seen = HashSet::new();
	let mut sources = Vec::new();
	for package in &order.packages {
		let mut warn = |what: &str, error: &PackageError| {
			warnings.push(format!(
				"{what} of `{}` could not be read: {}",
				package.path.display(),
				causes(error)
			));
		};
		let mut reader = match open(&package.path) {
			Ok(reader) => reader,
			Err(error) => {
				warn("the contents", &error);
				continue;
			}
		};
		let entries = reader.entries().to_vec();
		if entries.iter().any(|entry| entry.key == OWN_ASSEMBLY) {
			warnings.push(format!(
				"`{}` was made by the Tiny UI Fix, and is skipped: please remove it",
				package.path.display()
			));
			continue;
		}
		let mut resources = Vec::new();
		for entry in &entries {
			let is_wanted = matches!(entry.key.resource_type, LAYO | CSS | S3SA);
			if !is_wanted || !seen.insert(entry.key) || entry.is_deletion_marker() {
				continue;
			}
			match reader.read(entry) {
				Ok(data) => resources.push((entry.key, data)),
				Err(error) => warn(&format!("resource {}", entry.key), &error),
			}
		}
		if !resources.is_empty() {
			sources.push(Source {
				package,
				keys: entries.iter().map(|entry| entry.key).collect(),
				resources,
			});
		}
	}
	sources
}

fn open(path: &Path) -> Result<PackageReader<BufReader<File>>, PackageError> {
	PackageReader::open(BufReader::new(File::open(path)?))
}

fn scaled_layout(
	key: ResourceKey,
	data: &[u8],
	scale: f32,
) -> Result<(Vec<u8>, impl Iterator<Item = LocatedWinProc>), ResourceError> {
	let mut layout = Document::parse(data)?;
	vanilla_core::prepare_layout(key, &mut layout)?;
	let found = scale_layout(&mut layout, scale)?;
	let win_procs = found
		.scrollbars
		.into_values()
		.chain(found.sliders.into_values());
	Ok((layout.to_xml().into_bytes(), win_procs.flatten()))
}

fn scaled_style_sheet(data: &[u8], scale: f32) -> Result<Vec<u8>, ResourceError> {
	let text = std::str::from_utf8(data)?;
	let text = text.strip_prefix('\u{feff}').unwrap_or(text);
	Ok(scale_style_sheet(text, scale).into_bytes())
}

fn assembly(data: &[u8]) -> Result<Module, ResourceError> {
	Ok(Module::read(ScriptResource::parse(data)?.assembly)?)
}

/// Gets the metadata of an assembly of the game itself, as mods do not always have the right one.
fn game_metadata(order: &LoadOrder) -> Option<ScriptMetadata> {
	order
		.packages
		.iter()
		.filter(|package| {
			package.mod_path.is_none()
				&& package
					.path
					.file_name()
					.is_some_and(|name| name.eq_ignore_ascii_case(SCRIPTS_PACKAGE))
		})
		.find_map(|package| {
			let mut reader = open(&package.path).ok()?;
			let entry = *reader
				.entries()
				.iter()
				.find(|entry| entry.key == SIM_IFACE)?;
			let resource = ScriptResource::parse(&reader.read(&entry).ok()?).ok()?;
			Some(resource.metadata)
		})
}

fn fingerprinted_mods(sources: &[Source<'_>]) -> Vec<FingerprintedMod> {
	sources
		.iter()
		.filter_map(|source| {
			Some(FingerprintedMod {
				path: source.package.mod_path.clone()?,
				keys: source.keys.clone(),
				has_assemblies: source
					.resources
					.iter()
					.any(|(key, _)| key.resource_type == S3SA),
			})
		})
		.collect()
}

#[cfg(test)]
mod tests {
	use super::*;
	use crate::dbpf::{Compression, write_package};
	use crate::load_order::OwnPackage;
	use crate::load_order::tests::game_with;
	use crate::resource_keys::PNG;

	const LAYOUT: &[u8] =
		b"<graph><object cls=\"Window\"><prop name=\"Area\" value=\"0,0,10,20\"/></object></graph>";
	const SETTINGS: Settings = Settings {
		ui_scale: 2.0,
		cursor_scale: 1.0,
		checks_for_mismatched_mods: true,
		enhances_sliders: false,
	};

	fn package(resources: &[(ResourceKey, &[u8])]) -> Vec<u8> {
		let mut package = Vec::new();
		write_package(
			&mut package,
			resources.iter().copied(),
			Compression::RefPack,
		)
		.unwrap();
		package
	}

	fn key(resource_type: u32, instance: u64) -> ResourceKey {
		ResourceKey::new(resource_type, 0, instance)
	}

	fn script(game_version: &str) -> Vec<u8> {
		ScriptResource {
			metadata: ScriptMetadata {
				version: 2,
				game_version: game_version.to_owned(),
				unknown2: 1,
			},
			assembly: include_bytes!("../tests/fixtures/Fixture.dll").to_vec(),
		}
		.to_bytes()
		.unwrap()
	}

	#[test]
	fn takes_each_resource_from_the_package_with_the_greatest_precedence() {
		let (_directory, installation) = game_with(&[
			(
				"game/GameData/Shared/base.package",
				&package(&[(key(LAYO, 1), b"base"), (key(LAYO, 2), b"base")]),
			),
			("user/Mods/Resource.cfg", b"PackedFile *.package"),
			(
				"user/Mods/mod.package",
				&package(&[(key(PNG, 7), b"image"), (key(LAYO, 1), b"mod")]),
			),
			(
				"user/Mods/unrelated.package",
				&package(&[(key(PNG, 8), b"")]),
			),
		]);
		let order = LoadOrder::of(&installation, OwnPackage::LeftOut).unwrap();
		let mut warnings = Vec::new();

		let sources = gather(&order, &mut warnings);

		let resources: Vec<_> = sources.iter().flat_map(|s| s.resources.clone()).collect();
		assert_eq!(
			resources,
			[
				(key(LAYO, 1), b"mod".to_vec()),
				(key(LAYO, 2), b"base".to_vec())
			]
		);
		assert_eq!(
			fingerprinted_mods(&sources),
			[FingerprintedMod {
				path: "mod.package".to_owned(),
				keys: vec![key(PNG, 7), key(LAYO, 1)],
				has_assemblies: false,
			}]
		);
		assert!(warnings.is_empty());
	}

	#[test]
	fn skips_unreadable_packages_and_other_copies_of_itself() {
		let (_directory, installation) = game_with(&[
			("user/Mods/Resource.cfg", b"PackedFile *.package"),
			("user/Mods/a.package", b"not a package"),
			(
				"user/Mods/renamed.package",
				&package(&[(OWN_ASSEMBLY, b""), (key(LAYO, 1), b"scaled")]),
			),
		]);
		let order = LoadOrder::of(&installation, OwnPackage::LeftOut).unwrap();
		let mut warnings = Vec::new();

		assert!(gather(&order, &mut warnings).is_empty());
		assert_eq!(warnings.len(), 2);
		assert!(warnings[0].contains("a.package"));
		assert!(warnings[1].contains("renamed.package"));
	}

	#[test]
	fn takes_the_version_of_the_game_from_its_own_scripts() {
		let (_directory, installation) = game_with(&[
			("user/Mods/Resource.cfg", b"PackedFile *.package"),
			(
				"user/Mods/scripts.package",
				&package(&[(SIM_IFACE, &script("mod"))]),
			),
			(
				"game/Game/Bin/scripts.package",
				&package(&[(SIM_IFACE, &script("game"))]),
			),
		]);
		let order = LoadOrder::of(&installation, OwnPackage::LeftOut).unwrap();

		assert_eq!(game_metadata(&order).unwrap().game_version, "game");
	}

	#[test]
	fn scales_layouts_and_style_sheets() {
		let (layout, win_procs) = scaled_layout(key(LAYO, 1), LAYOUT, 2.0).unwrap();
		assert!(
			String::from_utf8(layout)
				.unwrap()
				.contains("20.000000000,40.000000000")
		);
		assert_eq!(win_procs.count(), 0);

		let css = "\u{feff}a { font-size: 10px; }".as_bytes();
		let scaled = String::from_utf8(scaled_style_sheet(css, 2.0).unwrap()).unwrap();
		assert!(scaled.starts_with("a {") && scaled.contains("20"));
		assert!(scaled_style_sheet(b"\xFF", 2.0).is_err());
	}

	#[test]
	fn fails_without_the_assemblies_of_the_game() {
		let (_directory, installation) = game_with(&[]);
		let order = LoadOrder::of(&installation, OwnPackage::LeftOut).unwrap();

		let error = generate(&order, SETTINGS, 2.0).unwrap_err();

		assert!(matches!(error, GenerateError::Patch(_)));
	}

	#[test]
	fn describes_every_cause_of_an_error() {
		let error = ResourceError::from(Document::parse(b"<a").unwrap_err());

		assert!(causes(&error).starts_with("the XML is invalid: "));
	}
}

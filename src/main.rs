// SPDX-License-Identifier: BSL-1.0
//! The command line of the Tiny UI Fix.

use std::fs;
use std::path::{Path, PathBuf};

use anyhow::{Context, Result, bail};
use clap::{Args, Parser, Subcommand};

use tiny_ui_fix_for_ts3::dbpf::{Compression, write_package};
use tiny_ui_fix_for_ts3::generate::{Generated, generate};
use tiny_ui_fix_for_ts3::in_game::Settings;
use tiny_ui_fix_for_ts3::install::{self, Installation};
use tiny_ui_fix_for_ts3::load_order::{LoadOrder, OwnPackage};
use tiny_ui_fix_for_ts3::mods_folder::ModsFolder;

/// Scales the user interface of The Sims 3.
#[derive(Debug, Parser)]
#[command(version)]
struct Cli {
	#[command(subcommand)]
	command: Command,
}

#[derive(Debug, Subcommand)]
enum Command {
	/// Show the installations of the game which can be found
	Find,
	/// Make a package which scales the user interface, and add it to the mods
	Generate(GenerateOptions),
	/// Remove the package from the mods
	Uninstall(GameOptions),
}

#[derive(Debug, Args)]
struct GameOptions {
	/// The folder in which the game is installed, if it cannot be found by itself
	#[arg(long, value_name = "FOLDER")]
	game: Option<PathBuf>,
	/// The folder in which the game keeps saves and mods, if it cannot be found by itself
	#[arg(long, value_name = "FOLDER")]
	user_data: Option<PathBuf>,
}

#[derive(Debug, Args)]
struct GenerateOptions {
	/// How much larger to make the user interface, such as 1.5
	#[arg(long, value_name = "FACTOR", value_parser = scale)]
	ui_scale: f32,
	/// How much larger to make text, which is the same as the rest by default
	#[arg(long, value_name = "FACTOR", value_parser = scale)]
	text_scale: Option<f32>,
	/// Let sliders be changed with the keyboard, and by typing a value after a right-click
	#[arg(long)]
	slider_enhancements: bool,
	/// Do not warn in the game when the installed mods have changed
	#[arg(long)]
	no_mod_check: bool,
	/// Change Resource.cfg if other mods would undo the scaling
	#[arg(long, conflicts_with = "output")]
	load_last: bool,
	/// Do not compress the package
	#[arg(long)]
	uncompressed: bool,
	/// Write the package to this file, which must not exist yet, instead of adding it to the mods
	#[arg(long, value_name = "FILE")]
	output: Option<PathBuf>,
	#[command(flatten)]
	game: GameOptions,
}

fn scale(text: &str) -> Result<f32, String> {
	match text.parse::<f32>() {
		Ok(scale) if scale.is_finite() && scale > 0.0 => Ok(scale),
		_ => Err("it has to be a number greater than 0, such as 1.5".to_owned()),
	}
}

fn main() -> Result<()> {
	match Cli::parse().command {
		Command::Find => {
			show_installations(&install::find());
			Ok(())
		}
		Command::Generate(options) => generate_package(options),
		Command::Uninstall(options) => uninstall(options),
	}
}

fn show_installations(installations: &[Installation]) {
	if installations.is_empty() {
		println!("The Sims 3 was not found. Its folder can be given with --game.");
	}
	for installation in installations {
		println!("{}", installation.base_game.display());
		println!(
			"  Expansions and stuff packs: {}",
			installation.game_packs.len()
		);
		match &installation.user_data {
			Some(folder) => println!("  Saves and mods: {}", folder.display()),
			None => println!("  Saves and mods: not found, the game may never have been started"),
		}
	}
}

fn choose_installation(options: GameOptions) -> Result<Installation> {
	let mut installation = if let Some(folder) = options.game {
		Installation::at(&folder)
			.with_context(|| format!("The Sims 3 is not in `{}`", folder.display()))?
	} else {
		let mut found = install::find();
		match found.len() {
			0 => bail!("The Sims 3 was not found: give its folder with --game"),
			1 => found.remove(0),
			_ => {
				show_installations(&found);
				bail!("there is more than one installation: choose one with --game");
			}
		}
	};
	if let Some(folder) = options.user_data {
		if !folder.is_dir() {
			bail!("the folder `{}` does not exist", folder.display());
		}
		installation.user_data = Some(folder);
	}
	Ok(installation)
}

fn mods_of(installation: &Installation) -> Result<ModsFolder> {
	let user_data = installation.user_data.as_deref().context(
		"the folder with saves and mods was not found: start the game once, or give the folder with --user-data",
	)?;
	Ok(ModsFolder::of(user_data))
}

fn warn(warnings: &[String]) {
	for warning in warnings {
		eprintln!("Warning: {warning}");
	}
}

fn generate_package(options: GenerateOptions) -> Result<()> {
	let installation = choose_installation(options.game)?;
	// These are checked first, so as not to do the work in vain.
	match &options.output {
		Some(path) if path.exists() => bail!("`{}` already exists", path.display()),
		Some(_) => {}
		None => {
			mods_of(&installation)?;
		}
	}
	println!("Scaling the UI of `{}`", installation.base_game.display());
	let order = LoadOrder::of(&installation, OwnPackage::LeftOut)?;
	warn(&order.warnings);
	let settings = Settings {
		ui_scale: options.ui_scale,
		cursor_scale: 1.0,
		checks_for_mismatched_mods: !options.no_mod_check,
		enhances_sliders: options.slider_enhancements,
	};
	let text_scale = options.text_scale.unwrap_or(options.ui_scale);
	let generated = generate(&order, settings, text_scale)?;
	warn(&generated.warnings);
	println!(
		"Scaled {} layouts and {} style sheets, and patched {} assemblies, out of {} packages",
		generated.layouts,
		generated.style_sheets,
		generated.assemblies,
		order.packages.len()
	);

	let compression = if options.uncompressed {
		Compression::None
	} else {
		Compression::RefPack
	};
	let mut package = Vec::new();
	let resources = generated.resources.iter();
	write_package(
		&mut package,
		resources.map(|(key, data)| (*key, data.as_slice())),
		compression,
	)?;
	let path = match options.output {
		Some(path) => {
			write_new(&path, &package)?;
			path
		}
		None => add_to_mods(&installation, &generated, &package, options.load_last)?,
	};
	println!("Saved the package to `{}`", path.display());
	Ok(())
}

fn write_new(path: &Path, contents: &[u8]) -> Result<()> {
	use std::io::Write;

	fs::File::create_new(path)
		.and_then(|mut file| file.write_all(contents))
		.with_context(|| format!("could not write `{}`", path.display()))
}

fn add_to_mods(
	installation: &Installation,
	generated: &Generated,
	package: &[u8],
	load_last: bool,
) -> Result<PathBuf> {
	let mods = mods_of(installation)?;
	let path = mods.install(package)?;
	let order = LoadOrder::of(installation, OwnPackage::Included)?;
	let overriding = order.overriding(&path, &generated.sources);
	let Some(strongest) = overriding.first() else {
		return Ok(path);
	};
	if load_last {
		mods.load_after(strongest.priority.level)?;
		println!("Changed Resource.cfg to load the package after every other mod");
	} else {
		for package in &overriding {
			eprintln!(
				"Warning: `{}` can undo the scaling of what is in it",
				package.path.display()
			);
		}
		eprintln!("To load the scaled package after those, use --load-last");
	}
	Ok(path)
}

fn uninstall(options: GameOptions) -> Result<()> {
	let mods = mods_of(&choose_installation(options)?)?;
	if mods.uninstall()? {
		println!("Removed the package from the mods");
	} else {
		println!("There was no package to remove");
	}
	Ok(())
}

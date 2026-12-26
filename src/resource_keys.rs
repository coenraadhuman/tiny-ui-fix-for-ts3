// SPDX-License-Identifier: BSL-1.0
//! The resources of the game which need special treatment.

use crate::resource_key::ResourceKey;

/// The type of layouts.
pub const LAYO: u32 = 0x025C_95B6;
/// The type of style sheets.
pub const CSS: u32 = 0x025C_90A6;
/// The type of XML files.
pub const XML: u32 = 0x0333_406C;
/// The type of PNG images.
pub const PNG: u32 = 0x2F7D_0004;
/// The type of files which assign keys to actions.
pub const TRIG: u32 = 0xF0FF_5598;
/// The type of assemblies.
pub const S3SA: u32 = 0x073F_AA07;

/// The assembly whose metadata tells which version of the game this is.
pub const SIM_IFACE: ResourceKey = ResourceKey::new(S3SA, 0, 0xC356_DF69_B70A_DD42);
pub const UI: ResourceKey = ResourceKey::new(S3SA, 0, 0xF7C3_ADE8_96D4_E765);
pub const GAMEPLAY_SYSTEMS: ResourceKey = ResourceKey::new(S3SA, 0, 0x03D6_C8D9_03CE_868C);
pub const GAMEPLAY_OBJECTS: ResourceKey = ResourceKey::new(S3SA, 0, 0xB9C9_0FDC_6793_BC0A);
pub const STORE_OBJECTS: ResourceKey = ResourceKey::new(S3SA, 0, 0x0CAE_1C36_1E05_B2B3);

/// Shows every style of text, and is of no use to players.
pub const STYLE_GUIDE_LAYOUT: ResourceKey = ResourceKey::new(LAYO, 0, 0x0A5E_033D_7797_BDE8);
pub const OPTIONS_DIALOG_LAYOUT: ResourceKey = ResourceKey::new(LAYO, 0, 0xBE89_9B75_F7F9_536D);
pub const CAS_TATTOO_LAYOUT: ResourceKey = ResourceKey::new(LAYO, 0, 0xF2D6_61E4_0C4A_404B);

/// The group of the mod's own resources, except for those which the game itself has to find.
const OWN_GROUP: u32 = 2_223_337_553;

pub const OWN_ASSEMBLY: ResourceKey = ResourceKey::new(S3SA, 0, 0x9289_AE00_8066_179F);
pub const OWN_CORE_BRIDGE: ResourceKey = ResourceKey::new(S3SA, 0, 0x50B4_A8B4_5526_40A5);
/// Makes the game load the mod's own assembly.
pub const OWN_TUNING: ResourceKey = ResourceKey::new(XML, 0, 0xFB0E_B7B6_DB39_B53F);
pub const VERTICAL_SCROLLBAR: ResourceKey =
	ResourceKey::new(LAYO, OWN_GROUP, 0x81AE_F1DB_D798_95F8);
pub const HORIZONTAL_SCROLLBAR: ResourceKey =
	ResourceKey::new(LAYO, OWN_GROUP, 0xCD5E_4225_F2EE_C646);
pub const VERTICAL_SLIDER: ResourceKey = ResourceKey::new(LAYO, OWN_GROUP, 0x92E4_874F_8B9F_3D39);
pub const HORIZONTAL_SLIDER: ResourceKey = ResourceKey::new(LAYO, OWN_GROUP, 0xB307_3809_3ABB_4EAB);
pub const MOD_FINGERPRINTS: ResourceKey = ResourceKey::new(0, OWN_GROUP, 0x746F_FAA2_5210_5165);
pub const SLIDER_TRIGGERS: ResourceKey = ResourceKey::new(TRIG, 0, 0x2E05_46F8_4F99_CFCD);

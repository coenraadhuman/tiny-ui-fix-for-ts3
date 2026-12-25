// SPDX-License-Identifier: BSL-1.0
//! The resources of the game which need special treatment.

use crate::resource_key::ResourceKey;

/// The type of layouts.
pub const LAYO: u32 = 0x025C_95B6;
/// The type of assemblies.
pub const S3SA: u32 = 0x073F_AA07;

pub const UI: ResourceKey = ResourceKey::new(S3SA, 0, 0xF7C3_ADE8_96D4_E765);
pub const GAMEPLAY_SYSTEMS: ResourceKey = ResourceKey::new(S3SA, 0, 0x03D6_C8D9_03CE_868C);
pub const GAMEPLAY_OBJECTS: ResourceKey = ResourceKey::new(S3SA, 0, 0xB9C9_0FDC_6793_BC0A);
pub const STORE_OBJECTS: ResourceKey = ResourceKey::new(S3SA, 0, 0x0CAE_1C36_1E05_B2B3);

pub const OPTIONS_DIALOG_LAYOUT: ResourceKey = ResourceKey::new(LAYO, 0, 0xBE89_9B75_F7F9_536D);
pub const CAS_TATTOO_LAYOUT: ResourceKey = ResourceKey::new(LAYO, 0, 0xF2D6_61E4_0C4A_404B);

// SPDX-License-Identifier: BSL-1.0
//! What to scale in each method of the game.

use super::super::scaling_of;
use crate::patching::scaling::Patch;
use crate::patching::scaling::Scale::{
	Float, FloatAt, FloatThenNext, InstanceField, Integer, StaticField, TruncatedFloat,
	UnsignedInteger,
};

pub(super) const UI: &[Patch] = &[
	scaling_of(
		"System.Void Sims3.UI.CAS.CASBeard::PopulateBeardPresets(System.Boolean)",
		&[Float(165.0), Float(182.0), Float(447.0)],
	),
	scaling_of(
		"System.Void Sims3.UI.CAS.CASBodyHair::PopulateColorPresets(System.Boolean)",
		&[Float(17.0), Float(628.0)],
	),
	scaling_of(
		"System.Void Sims3.UI.CAS.CASFacialBlendPanel::SetupTab(Sims3.UI.TabControl)",
		&[Float(10.0)],
	),
	scaling_of(
		"System.Void Sims3.UI.CAS.CASFacialDetails::SetShortPanelHeight(System.Boolean)",
		&[Float(448.0), Float(545.0)],
	),
	scaling_of(
		"System.Void Sims3.UI.CAS.CAP.CAPCoat::PopulateColors(System.Boolean)",
		&[Float(21.0)],
	),
	scaling_of(
		"System.Void Sims3.UI.CAS.CAP.CAPFBDBasic::SetShortPanelHeight(System.Boolean)",
		&[Float(448.0), Float(545.0)],
	),
	scaling_of(
		"System.Void Sims3.UI.CAS.CAP.CAPFBDBasic::SetLongPanelHeight(System.Boolean,System.Single)",
		&[Float(595.0), Float(616.0)],
	),
	scaling_of(
		"System.Void Sims3.UI.CAS.CASEyebrows::PopulateColorPresets(System.Boolean)",
		&[Float(17.0), Float(628.0)],
	),
	scaling_of(
		"System.Void Sims3.UI.CAS.CASEyes::PopulateEyeColorGrid()",
		&[Float(500.0), Float(521.0)],
	),
	scaling_of(
		"System.Void Sims3.UI.CAS.CASMakeup::PopulatePresetsGrid(Sims3.SimIFace.CAS.BodyTypes,Sims3.SimIFace.CAS.CASPart,System.Boolean)",
		&[Float(40.0), Float(500.0), Float(521.0)],
	),
	scaling_of(
		"System.Void Sims3.UI.CAS.CASMakeup::SetCategory(Sims3.SimIFace.CAS.BodyTypes)",
		&[Float(570.0)],
	),
	scaling_of(
		"System.Void Sims3.UI.CAS.CASMirror::SetLongPanelHeight(System.Boolean)",
		&[Float(595.0), Float(616.0)],
	),
	scaling_of(
		"System.Void Sims3.UI.CAS.CASPhysical::SetLongPanelHeight(System.Boolean)",
		&[Float(595.0), Float(616.0)],
	),
	scaling_of(
		"System.Void Sims3.UI.CAS.CAP.CAPColoringTMH::PopulateColors(System.Boolean)",
		&[Float(21.0)],
	),
	scaling_of(
		"System.Single Sims3.UI.CAS.CASClothing::SetHeight(System.Single)",
		&[StaticField("kMinHeight")],
	),
	scaling_of(
		"System.Void Sims3.UI.CAS.CASHair::PopulateHairPresetsInternal()",
		&[Float(161.0), Float(182.0), Float(621.0), Float(642.0)],
	),
	scaling_of(
		"System.Void Sims3.UI.CAS.CASHair::SetHairTypeCategory(Sims3.UI.CAS.CASHair/HairType)",
		&[Float(395.0), Float(421.0)],
	),
	scaling_of(
		"System.Single Sims3.UI.InGameBrowser::SetupBreadCrumbButton(System.Int32,System.Boolean,System.String,System.Single,System.Boolean)",
		&[TruncatedFloat(16.0), Integer(16), Integer(782)],
	),
	scaling_of(
		"System.Single Sims3.UI.MapTagGameEntryTooltip::ResizeTextControl(Sims3.UI.Text)",
		&[Float(14.0), Float(280.0)],
	),
	scaling_of(
		"System.Void Sims3.UI.BBCatalogPreviewPanelController::AdjustForGridScrollbar()",
		&[StaticField("kScrollbarOffset")],
	),
	scaling_of(
		"System.Void Sims3.UI.BBCatalogPreviewPanelController::AdjustForHiddenPanels(System.Boolean)",
		&[Float(-76.0), Float(-186.0)],
	),
	scaling_of(
		"System.Void Sims3.UI.BBCatalogPreviewPanelController::ResizePreviewForItem()",
		&[
			Float(-5.0),
			Float(10.0),
			Float(25.0),
			Float(93.0),
			Float(117.0),
			Float(193.0),
			StaticField("kScrollbarOffset"),
		],
	),
	scaling_of(
		"System.Void Sims3.UI.BBCatalogPreviewPanelController::SetWorkingObject()",
		&[
			Float(-5.0),
			Float(5.0),
			Float(10.0),
			Float(25.0),
			Float(93.0),
			Float(117.0),
			Float(150.0),
			Float(193.0),
			StaticField("kScrollbarOffset"),
		],
	),
	scaling_of(
		"System.Void Sims3.UI.BBCatalogPreviewPanelController::SetWorkingProduct()",
		&[
			Float(-5.0),
			Float(10.0),
			Float(25.0),
			Float(93.0),
			Float(150.0),
			StaticField("kScrollbarOffset"),
		],
	),
	scaling_of(
		"System.Boolean Sims3.UI.BlueprintController::AddGridItem(Sims3.UI.ItemGrid,System.Object,Sims3.SimIFace.ResourceKey,System.Object)",
		&[Float(54.0)],
	),
	scaling_of(
		"System.Void Sims3.UI.BlueprintController::ResizeCatalogGrid(Sims3.UI.WindowBase,Sims3.UI.ItemGrid,System.Single,System.UInt32,System.Int32,System.Boolean)",
		&[InstanceField("SCROLL_BAR_WIDTH")],
	),
	scaling_of(
		"System.Void Sims3.UI.BlueprintController::UpdateMiddlePuckSize(System.Boolean,System.Single)",
		&[
			InstanceField("MIDDLE_PUCK_PADDING"),
			InstanceField("PUCK_EXTRA"),
		],
	),
	scaling_of(
		"System.Void Sims3.UI.BlueprintController::ResizeGrid(System.UInt32)",
		&[
			InstanceField("GRID_ROOM_CONCISE_DIMENSIONS.y"),
			InstanceField("MIDDLE_PUCK_MIN_SIZE"),
			InstanceField("PUCK_EXTRA"),
			InstanceField("SCROLL_BAR_WIDTH"),
		],
	),
	scaling_of(
		"Sims3.UI.Tooltip Sims3.UI.BlueprintController::Sims3.UI.ITooltippable.CreateTooltip(Sims3.SimIFace.Vector2,Sims3.UI.WindowBase,Sims3.SimIFace.Vector2&)",
		&[
			StaticField("Sims3.UI.TooltipManager::TOOLTIP_OFFSET.x"),
			StaticField("Sims3.UI.TooltipManager::TOOLTIP_OFFSET.y"),
		],
	),
	scaling_of(
		"System.Void Sims3.UI.BuildController::ResizeCatalogGrid(Sims3.UI.ItemGrid,System.Int32,Sims3.UI.Window,Sims3.UI.Window,System.Boolean)",
		&[Float(4.0), Float(37.0), Float(100.0)],
	),
	scaling_of(
		"System.UInt32 Sims3.UI.BuildController::GetNumColumnsToDisplay(Sims3.UI.ItemGrid)",
		&[Float(16.0)],
	),
	scaling_of(
		"System.Void Sims3.UI.BuildController::SetToolState(Sims3.UI.BuildController/ToolState)",
		&[Float(132.0), Float(168.0)],
	),
	scaling_of(
		"System.Void Sims3.UI.BuildController/BuildItemTooltip::.ctor(Sims3.SimIFace.BuildBuy.BuildBuyProduct,System.Boolean,Sims3.SimIFace.ResourceKey,Sims3.SimIFace.CustomContent.ResourceKeyContentCategory)",
		&[Float(25.0)],
	),
	scaling_of(
		"Sims3.UI.Tooltip Sims3.UI.BuildController::Sims3.UI.ITooltippable.CreateTooltip(Sims3.SimIFace.Vector2,Sims3.UI.WindowBase,Sims3.SimIFace.Vector2&)",
		&[
			StaticField("Sims3.UI.TooltipManager::TOOLTIP_OFFSET.x"),
			StaticField("Sims3.UI.TooltipManager::TOOLTIP_OFFSET.y"),
		],
	),
	scaling_of(
		"System.Boolean Sims3.UI.BuyController::AddGridItem(Sims3.UI.ItemGrid,System.Object,Sims3.UI.WindowBase,System.Object)",
		&[Float(54.0)],
	),
	scaling_of(
		"System.Void Sims3.UI.BuyController::ResizeCatalogGrid(Sims3.UI.WindowBase,Sims3.UI.ExpandableCatalogGrid,System.Single,System.UInt32,System.Int32,System.Boolean)",
		&[Float(30.0), Float(43.0), InstanceField("SCROLL_BAR_WIDTH")],
	),
	scaling_of(
		"System.Void Sims3.UI.BuyController::UpdateMiddlePuckSize(System.Boolean,System.Single)",
		&[
			InstanceField("MIDDLE_PUCK_MIN_SIZE"),
			InstanceField("MIDDLE_PUCK_PADDING"),
			InstanceField("PUCK_EXTRA"),
		],
	),
	scaling_of(
		"System.Void Sims3.UI.BuyController::ResizeGrid(System.UInt32)",
		&[
			InstanceField("GRID_CATEGORY_CONCISE_DIMENSIONS.y"),
			InstanceField("GRID_ROOM_CONCISE_DIMENSIONS.y"),
			InstanceField("GRID_INVENTORY_CONCISE_DIMENSIONS.y"),
			InstanceField("MIDDLE_PUCK_MIN_SIZE"),
			InstanceField("PUCK_EXTRA"),
			InstanceField("PUCK_EXTRA_INVENTORY"),
			InstanceField("SCROLL_BAR_WIDTH"),
		],
	),
	scaling_of(
		"System.Void Sims3.UI.BuyController/BuyItemTooltip::.ctor(System.String,System.String,System.Single)",
		&[Float(15.0)],
	),
	scaling_of(
		"Sims3.UI.Tooltip Sims3.UI.BuyController::Sims3.UI.ITooltippable.CreateTooltip(Sims3.SimIFace.Vector2,Sims3.UI.WindowBase,Sims3.SimIFace.Vector2&)",
		&[
			StaticField("Sims3.UI.TooltipManager::TOOLTIP_OFFSET.x"),
			StaticField("Sims3.UI.TooltipManager::TOOLTIP_OFFSET.y"),
		],
	),
	scaling_of(
		"System.Void Sims3.UI.CAS.CAP.CAPUnicorn::PopulateBeardColors()",
		&[Float(21.0)],
	),
	scaling_of(
		"System.Void Sims3.UI.CAS.CAP.CAPUnicorn::PopulateHornColors()",
		&[Float(21.0)],
	),
	scaling_of(
		"System.Void Sims3.UI.CAS.CASBasics::SetupWindowHeight()",
		&[Float(588.0)],
	),
	scaling_of(
		"System.Void Sims3.UI.CAS.CASBasics::SetupWindowHeightFromVisibleSliderCount()",
		&[Integer(30), Integer(50), Integer(438)],
	),
	scaling_of(
		"System.Void Sims3.UI.CAS.CASCharacter::SelectWish(Sims3.UI.Hud.IInitialMajorWish)",
		&[Float(10.0)],
	),
	scaling_of(
		"System.Void Sims3.UI.CAS.CASFacialDetails::SetLongPanelHeight(System.Boolean,System.Single)",
		&[Float(595.0), Float(616.0)],
	),
	scaling_of(
		"System.Void Sims3.UI.CAS.CASPlasticSurgeryBody::SetupWindowHeightFromVisibleSliderCount()",
		&[Integer(30), Integer(50), Integer(438)],
	),
	scaling_of(
		"System.Void Sims3.UI.CAS.CASPuck::HideAdvancedCAPPuck()",
		&[Float(55.0)],
	),
	scaling_of(
		"System.Void Sims3.UI.CAS.CASPuck::ShowAdvancedCAPPuck(Sims3.UI.CAS.CASState)",
		&[Float(55.0)],
	),
	scaling_of(
		"System.Void Sims3.UI.CAS.CASPuck::UpdateSimButtons()",
		&[Float(55.0), Float(432.0)],
	),
	scaling_of(
		"System.Void Sims3.UI.CAS.CASRequiredItemsDialog::SelectWish(Sims3.UI.Hud.IInitialMajorWish)",
		&[Float(10.0)],
	),
	scaling_of(
		"System.Void Sims3.UI.ColorPicker::UpdateSelectorPositionPoint(Sims3.SimIFace.Vector2)",
		&[Float(-2.0), Float(12.0), Float(76.5)],
	),
	scaling_of(
		"System.Void Sims3.UI.ColorPicker::UpdateColorChange()",
		&[Float(12.0)],
	),
	scaling_of(
		"System.Void Sims3.UI.ColorPicker::UpdateSelector()",
		&[Float(12.0)],
	),
	scaling_of(
		"Sims3.SimIFace.Vector2 Sims3.UI.ColorPicker::PointFromHueSaturation(System.Single,System.Single)",
		&[Float(76.5)],
	),
	scaling_of(
		"System.Void Sims3.UI.ColorPicker::HueSaturationFromPoint(Sims3.SimIFace.Vector2,System.Single&,System.Single&)",
		&[Float(76.5)],
	),
	scaling_of(
		"System.Void Sims3.UI.ConnectedNewComment::Show()",
		&[StaticField("kMaxSize")],
	),
	scaling_of(
		"System.Void Sims3.UI.ConnectedNewPost::Show()",
		&[StaticField("kMaxSize")],
	),
	scaling_of(
		"System.Void Sims3.UI.ConnectedOfflineMsg::Show()",
		&[StaticField("kMaxSize")],
	),
	scaling_of(
		"System.Void Sims3.UI.ConnectedPassportMsg::Show()",
		&[StaticField("kMaxSize")],
	),
	scaling_of(
		"System.Void Sims3.UI.Controller.HUD.HUDClassSchedule::.ctor()",
		&[Float(50.0)],
	),
	scaling_of(
		"System.Void Sims3.UI.CustomContentIcon::UpdateSize()",
		&[
			StaticField("kCutoffHeight"),
			StaticField("kTinyCutoffHeight"),
		],
	),
	scaling_of(
		"System.Void Sims3.UI.FriendProfileController::.ctor(System.Int64)",
		&[Float(25.0), Float(125.0)],
	),
	scaling_of(
		"System.Void Sims3.UI.FriendProfileController::ShowIndividualPost(System.Object)",
		&[Float(111.0)],
	),
	scaling_of(
		"System.Void Sims3.UI.GameEntry.MainMenu::PopulateWorldFileComboBox()",
		&[Float(15.0), Float(27.0), Float(205.0), Float(227.0)],
	),
	scaling_of(
		"System.Void Sims3.UI.GameEntry.MainMenu::UpdateFsiWorldPurchaseVisibility()",
		&[Float(40.0)],
	),
	scaling_of(
		"System.Void Sims3.UI.GenieWishSelectionDialog::.ctor(System.Collections.Generic.List`1<Sims3.UI.Hud.IGenieWish>)",
		&[Float(50.0)],
	),
	scaling_of(
		"System.Void Sims3.UI.Hud.AdventureRewardsShopDialog::.ctor()",
		&[Float(50.0)],
	),
	scaling_of(
		"System.Void Sims3.UI.Hud.CareerPanel::UpdateHolidays(System.UInt32,System.UInt32,Sims3.UI.WindowBase,System.UInt32,System.Single)",
		&[Float(22.0)],
	),
	scaling_of(
		"System.Void Sims3.UI.Hud.CollectionJournalDialog::BuildStatsList()",
		&[StaticField("kChallegeHeightBuffer")],
	),
	scaling_of(
		"System.Void Sims3.UI.Hud.FestivalTicketDialog::.ctor()",
		&[Float(50.0)],
	),
	scaling_of(
		"System.Void Sims3.UI.HUD.HUDPerformanceCareerGigSchedule::.ctor()",
		&[Float(50.0)],
	),
	scaling_of(
		"System.Void Sims3.UI.Hud.InteractionQueueItem::Layout(System.Single)",
		&[
			StaticField("kProgressBarStretchableBaseWidth"),
			StaticField("kProgressBarStretchableTonesBaseWidth"),
			StaticField("kQueueButtonNormalHeight"),
			StaticField("kQueueButtonProgressHeight"),
			StaticField("kQueueButtonVerticalOffset"),
			InstanceField("mInteractionStyleWidths"),
		],
	),
	scaling_of(
		"System.Void Sims3.UI.Hud.InteractionQueueItem::UpdateInteractionBG()",
		&[
			StaticField("kProgressBarNormalWidth"),
			StaticField("kProgressBarStretchableBaseWidth"),
			StaticField("kProgressBarStretchableTonesBaseWidth"),
			StaticField("kProgressBarTonesWidth"),
		],
	),
	scaling_of(
		"System.Void Sims3.UI.Hud.InteractionQueueItem::UpdateProgressBar(Sims3.UI.Hud.IInteractionInstance)",
		&[
			StaticField("kProgressBarNormalWidth"),
			StaticField("kProgressBarStretchableBaseWidth"),
			StaticField("kProgressBarStretchableTonesBaseWidth"),
			StaticField("kProgressBarTonesWidth"),
		],
	),
	scaling_of(
		"System.Void Sims3.UI.Hud.InteractionQueueItem::UpdateDraggerWidth(System.Single)",
		&[
			StaticField("kQueueDraggerSnapDistance"),
			InstanceField("mInteractionStyleWidths"),
		],
	),
	scaling_of(
		"System.Single Sims3.UI.Hud.InteractionQueueItem::UpdatePosition(System.Single,System.Single,System.Single)",
		&[
			Float(0.01),
			StaticField("kQueueAcceleration"),
			StaticField("kQueueMovementSpeed"),
		],
	),
	scaling_of(
		"System.Void Sims3.UI.Hud.InteractionQueue::UpdateQueue()",
		&[StaticField("kQueueButtonHorizontalOffset")],
	),
	scaling_of(
		"System.Void Sims3.UI.Hud.InteractionQueue::UpdateQueueFull()",
		&[StaticField("kQueueButtonHorizontalOffset")],
	),
	scaling_of(
		"System.Void Sims3.UI.Hud.OpportunitiesPanel::FillOpportunintyData(System.Int32,Sims3.UI.WindowBase)",
		&[Float(1.0)],
	),
	scaling_of(
		"System.Void Sims3.UI.Hud.OpportunitiesPanel::Init()",
		&[Float(30.0)],
	),
	scaling_of(
		"System.Void Sims3.UI.Hud.PieMenu::CreateSimHead(Sims3.SimIFace.ObjectGuid)",
		&[Float(128.0)],
	),
	scaling_of(
		"System.Int32 Sims3.UI.Hud.PieMenu::GetButtonIndex(Sims3.SimIFace.Vector2)",
		&[Float(30.0)],
	),
	scaling_of(
		"System.Void Sims3.UI.Hud.PieMenu::OnPickerPopulationFinished()",
		&[Float(4.0)],
	),
	scaling_of(
		"Sims3.SimIFace.Rect Sims3.UI.Hud.PieMenu::SetupButton(Sims3.UI.Hud.MenuItem,System.UInt32,Sims3.SimIFace.Vector2,Sims3.SimIFace.Vector2)",
		&[Float(2.0), Float(4.0), Float(55.0)],
	),
	scaling_of(
		"System.Void Sims3.UI.Hud.PieMenu::ComputeRadialLocations(Sims3.SimIFace.Vector2[]&,System.UInt32)",
		&[Float(80.0), Float(160.0)],
	),
	scaling_of(
		"System.Void Sims3.UI.Hud.RelationshipsPanel::OnMouseMoveEvent(Sims3.UI.WindowBase,Sims3.UI.UIMouseEventArgs)",
		&[FloatAt {
			value: 2.0,
			index: 0,
		}],
	),
	scaling_of(
		"System.Void Sims3.UI.Hud.RewardTraitsShopDialog::.ctor()",
		&[Float(50.0)],
	),
	scaling_of(
		"System.Void Sims3.UI.Hud.SimDisplay::OnMotivesChanged(Sims3.UI.Hud.SimInfo)",
		&[Float(0.005)],
	),
	scaling_of(
		"System.Void Sims3.UI.Hud.SimDisplay::UpdateQuestTracker(System.Boolean)",
		&[
			StaticField("kQuestWindowInteractionButtonNoJournalButtonPosition"),
			StaticField("kQuestWindowInteractionButtonWithJournalPosition"),
		],
	),
	scaling_of(
		"System.Void Sims3.UI.Hud.Skewer::PopulateHouseholdSkewer()",
		&[Float(60.0), Float(118.0)],
	),
	scaling_of(
		"System.Void Sims3.UI.Hud.Skewer::PopulatePetSkewer()",
		&[Float(46.0), Float(100.0)],
	),
	scaling_of(
		"System.Void Sims3.UI.Hud.SkillsPanel::OnMouseMoveEvent(Sims3.UI.WindowBase,Sims3.UI.UIMouseEventArgs)",
		&[Float(20.0)],
	),
	scaling_of(
		"System.Void Sims3.UI.CelebrityTooltip::.ctor(System.String,System.UInt32)",
		&[Integer(100)],
	),
	scaling_of(
		"System.Void Sims3.UI.InfluentialCelebrityTooltip::.ctor(System.String,System.UInt32,System.Int32,System.Int32,System.Int32)",
		&[Integer(100), StaticField("kSocialGroupHeightBuffer")],
	),
	scaling_of(
		"System.Void Sims3.UI.MapTagCarTooltip::.ctor(System.String,System.Collections.Generic.List`1<Sims3.SimIFace.ObjectGuid>)",
		&[Float(10.0), Float(250.0)],
	),
	scaling_of(
		"System.Void Sims3.UI.MapTagLotTooltip::.ctor(System.String,System.String,System.String,System.Collections.Generic.List`1<Sims3.SimIFace.ObjectGuid>)",
		&[Float(10.0), Float(250.0)],
	),
	scaling_of(
		"System.Void Sims3.UI.MapTagRabbitHoleTooltip::.ctor(System.String,System.String,System.String,System.Collections.Generic.List`1<Sims3.SimIFace.ObjectGuid>,System.Boolean)",
		&[Float(10.0), Float(250.0)],
	),
	scaling_of(
		"System.Boolean Sims3.UI.ObjectPicker::CreateRow(Sims3.UI.TableContainer,Sims3.UI.TableRow,System.Object)",
		&[TruncatedFloat(20.0)],
	),
	scaling_of(
		"System.Void Sims3.UI.ObjectPicker::RepopulateHeaders()",
		&[
			Float(20.0),
			UnsignedInteger(20),
			UnsignedInteger(30),
			UnsignedInteger(32),
			Integer(40),
			UnsignedInteger(40),
			Integer(50),
			UnsignedInteger(50),
			UnsignedInteger(60),
			Integer(65),
			Integer(92),
			Integer(100),
			Integer(125),
			Integer(150),
			Integer(160),
			Integer(200),
		],
	),
	scaling_of(
		"System.Void Sims3.UI.ObjectPickerDialog::.ctor(System.Boolean,Sims3.UI.ModalDialog/PauseMode,System.String,System.String,System.String,System.Collections.Generic.List`1<Sims3.UI.ObjectPicker/TabInfo>,System.Collections.Generic.List`1<Sims3.UI.ObjectPicker/HeaderInfo>,System.Int32,Sims3.SimIFace.Vector2,System.Boolean,System.Collections.Generic.List`1<Sims3.UI.ObjectPicker/RowInfo>,System.Boolean,System.Boolean)",
		&[Float(50.0), Float(64.0)],
	),
	scaling_of(
		"System.Void Sims3.UI.OptionsMenu::.ctor()",
		&[Float(768.0), Integer(33)],
	),
	scaling_of(
		"Sims3.SimIFace.Vector2 Sims3.UI.PassportBookController::GetStampStartPos(System.Int32)",
		&[Float(110.0), Float(670.0), Float(790.0), Float(910.0)],
	),
	scaling_of(
		"System.Void Sims3.UI.PopupMenu::.ctor(System.String[],Sims3.SimIFace.Vector2)",
		&[Integer(33)],
	),
	scaling_of(
		"System.Void Sims3.UI.PlayerProfileController::AddWallPosts()",
		&[Float(35.0), Float(64.0), Float(186.0)],
	),
	scaling_of(
		"System.Void Sims3.UI.ProgressDialog::.ctor(System.String,Sims3.SimIFace.Vector2,Sims3.UI.ModalDialog/PauseMode,System.Boolean,System.Boolean,System.Boolean)",
		&[Float(200.0)],
	),
	scaling_of(
		"System.Void Sims3.UI.RelationshipTooltip::.ctor(System.String,System.Single,System.String,System.String,System.UInt32)",
		&[Float(4.0)],
	),
	scaling_of(
		"System.Void Sims3.UI.ScrollWindow::UpdateScrollBars(Sims3.SimIFace.Rect)",
		&[Float(15.0)],
	),
	scaling_of(
		"System.Void Sims3.UI.SimpleTextTooltip::.ctor(System.String,System.Boolean,System.String,System.Int32)",
		&[Integer(180)],
	),
	scaling_of(
		"System.Void Sims3.UI.SimpleTextTooltip::UpdateTooltipText(System.String)",
		&[Float(1.0)],
	),
	scaling_of(
		"Sims3.SimIFace.Vector2 Sims3.UI.SimpleTextTooltip::ResizeTooltipWidth(System.Int32)",
		&[Float(10.0)],
	),
	scaling_of(
		"Sims3.SimIFace.Vector2 Sims3.UI.CelebrityTooltip::ResizeTooltipWidth(System.Int32)",
		&[Float(10.0)],
	),
	scaling_of(
		"Sims3.SimIFace.Vector2 Sims3.UI.InfluentialCelebrityTooltip::ResizeTooltipWidth(System.Int32)",
		&[Float(10.0)],
	),
	scaling_of(
		"System.Void Sims3.UI.InGameWallController::AddWallPosts()",
		&[Float(64.0), Float(186.0)],
	),
	scaling_of(
		"System.Void Sims3.UI.InGameWallController::ShowIndividualPost(System.Object)",
		&[Float(5.0), Float(100.0), Float(110.0)],
	),
	scaling_of(
		"System.Void Sims3.UI.InGameWallController::UpdateNews(System.Object)",
		&[Float(20.0)],
	),
	scaling_of(
		"Sims3.UI.Tooltip Sims3.UI.TraitChipDialog/TraitChipDialogRowController::CreateTooltip(Sims3.SimIFace.Vector2,Sims3.UI.WindowBase,Sims3.SimIFace.Vector2&)",
		&[Integer(320)],
	),
	scaling_of(
		"System.Void Sims3.UI.StoreListNotification::Show()",
		&[Float(5.0)],
	),
	scaling_of(
		"System.Void Sims3.UI.StyledNotification::Show()",
		&[StaticField("kButtonPadding")],
	),
	scaling_of(
		"System.Void Sims3.UI.TableContainer::UpdateGridSize()",
		&[Float(1.0)],
	),
	scaling_of(
		"System.Void Sims3.UI.TableRelationshipController::set_ImageSize(System.Single)",
		&[
			Float(3.0),
			FloatThenNext {
				value: 8.0,
				next: 2.0,
			},
		],
	),
	scaling_of(
		"System.Void Sims3.UI.TableRelationshipController::set_Number(System.Single)",
		&[Float(35.0)],
	),
	scaling_of(
		"System.Void Sims3.UI.AlchemyDialog/AlchemyDialogRowController::.ctor(Sims3.UI.TableRow,Sims3.UI.TableContainer,Sims3.UI.AlchemyRecipeEntry,System.Boolean)",
		&[Float(31.0)],
	),
	scaling_of(
		"System.Void Sims3.UI.DownloadDashboardInventoryRowController::set_ItemImageKey(Sims3.SimIFace.ResourceKey)",
		&[Float(90.0)],
	),
	scaling_of(
		"System.Void Sims3.UI.DownloadDashboardInventoryRowController::UpdateItemThumbnail(System.Boolean)",
		&[Float(64.0)],
	),
	scaling_of(
		"System.Void Sims3.UI.MoveDialogBase::AddItemGridItem(Sims3.UI.ItemGrid,Sims3.UI.CAS.ISimDescription,System.Boolean,System.Boolean)",
		&[Float(31.0)],
	),
	scaling_of(
		"System.Void Sims3.UI.ObjectPicker/PickerRowController::.ctor(Sims3.UI.TableRow,Sims3.UI.TableContainer,Sims3.UI.ObjectPicker/RowInfo)",
		&[Float(16.0), Float(32.0)],
	),
	scaling_of(
		"System.Void Sims3.UI.PartyPickerDialog/PartyPickerRowController::.ctor(Sims3.UI.TableRow,Sims3.UI.TableContainer,Sims3.UI.PhoneSimPicker/SimPickerInfo)",
		&[Float(16.0), Float(40.0)],
	),
	scaling_of(
		"System.Void Sims3.UI.TripPlannerDialog::AddItemGridItem(Sims3.UI.ItemGrid,Sims3.UI.TripPlannerDialog/ISimTravelInfo,System.Boolean,System.Boolean)",
		&[Float(31.0)],
	),
	scaling_of(
		"System.Void Sims3.UI.Dialogs.AnnounceProtestDialog/ProtestCauseRowController::.ctor(Sims3.UI.TableRow,Sims3.UI.TableContainer,Sims3.UI.Dialogs.AnnounceProtestDialog/ProtestOptionData)",
		&[Float(40.0)],
	),
	scaling_of(
		"System.Void Sims3.UI.Hud.CollectionJournalDialog/CollectableRowController::.ctor(Sims3.UI.TableRow,Sims3.UI.TableContainer,Sims3.UI.Hud.CollectionRowInfo)",
		&[Float(24.0), Float(48.0)],
	),
	scaling_of(
		"System.Void Sims3.UI.View.DualPaneSimPicker/DualPaneSimPickerRowController::.ctor(Sims3.UI.TableRow,Sims3.UI.TableContainer,Sims3.UI.PhoneSimPicker/SimPickerInfo)",
		&[Float(40.0)],
	),
	scaling_of(
		"System.Collections.Generic.List`1<System.Object> Sims3.UI.PhoneSimPicker::Show(System.Boolean,Sims3.UI.ModalDialog/PauseMode,System.Collections.Generic.List`1<Sims3.UI.PhoneSimPicker/SimPickerInfo>,System.String,System.String,System.String,System.Int32,Sims3.SimIFace.Vector2,System.Boolean)",
		&[Integer(40), Integer(230)],
	),
	scaling_of(
		"System.Void Sims3.UI.TableThumbAndMiniAndTextController::set_ImageSize(System.Single)",
		&[Float(3.0), Float(8.0)],
	),
	scaling_of(
		"System.Void Sims3.UI.TableThumbAndTextController::set_ImageSize(System.Single)",
		&[Float(3.0), Float(8.0)],
	),
	scaling_of(
		"System.Void Sims3.UI.TableThumbAndTwoTextController::set_ImageSize(System.Single)",
		&[Float(3.0), Float(8.0)],
	),
	scaling_of(
		"System.Void Sims3.UI.TableThumbTextButtonController::set_ImageSize(System.Single)",
		&[Float(3.0), Float(8.0)],
	),
	scaling_of(
		"System.Void Sims3.UI.TitleDescriptionTooltip::.ctor(System.String,System.String)",
		&[Integer(180)],
	),
	scaling_of(
		"Sims3.UI.Tooltip Sims3.UI.Hud.ActiveCareerPanel::CreateTooltip(Sims3.SimIFace.Vector2,Sims3.UI.WindowBase,Sims3.SimIFace.Vector2&)",
		&[Integer(300)],
	),
	scaling_of(
		"Sims3.UI.Tooltip Sims3.UI.Hud.CareerPanel::CreateTooltip(Sims3.SimIFace.Vector2,Sims3.UI.WindowBase,Sims3.SimIFace.Vector2&)",
		&[Integer(300)],
	),
	scaling_of(
		"System.Void Sims3.UI.TripPlannerDialog::.ctor(System.Collections.Generic.List`1<Sims3.UI.TripPlannerDialog/IDestinationInfo>,System.Collections.Generic.List`1<System.Int32>,System.Collections.Generic.List`1<Sims3.UI.TripPlannerDialog/ISimTravelInfo>,Sims3.UI.TripPlannerDialog/ISimTravelInfo,Sims3.UI.ModalDialog/PauseMode)",
		&[Float(1.0), Float(10.0), Float(180.0)],
	),
	scaling_of(
		"System.Void Sims3.UI.TripPlannerDialog::UpdateSlider(System.Int32,System.Boolean)",
		&[Float(10.0), Float(20.0)],
	),
	scaling_of(
		"Sims3.SimIFace.Vector2 Sims3.UI.TooltipManager::CalculateTooltipPosition(Sims3.SimIFace.Vector2)",
		&[
			StaticField("Sims3.UI.TooltipManager::TOOLTIP_OFFSET.x"),
			StaticField("Sims3.UI.TooltipManager::TOOLTIP_OFFSET.y"),
		],
	),
	scaling_of(
		"Sims3.SimIFace.Rect Sims3.UI.CAS.CASFamilyScreen::ConnectBounds(Sims3.SimIFace.Rect,Sims3.SimIFace.Rect,System.Boolean,Sims3.SimIFace.Color)",
		&[
			Float(1.0),
			Float(4.0),
			Float(5.0),
			Float(6.0),
			StaticField("HORIZONTAL_BAR_INC"),
		],
	),
	scaling_of(
		"Sims3.SimIFace.Rect Sims3.UI.CAS.CASFamilyScreen::ConnectBoundsH(Sims3.SimIFace.Rect,Sims3.SimIFace.Rect,System.Boolean,System.Boolean,Sims3.SimIFace.Color)",
		&[Float(1.0), Float(2.0)],
	),
	scaling_of(
		"Sims3.SimIFace.Rect Sims3.UI.FamilyTreeDialog::ConnectBoundsH(Sims3.SimIFace.Rect,Sims3.SimIFace.Rect,System.Boolean,Sims3.SimIFace.Color)",
		&[Float(1.0)],
	),
	scaling_of(
		"Sims3.SimIFace.Rect Sims3.UI.FamilyTreeDialog::ConnectBoundsV(Sims3.SimIFace.Rect,Sims3.SimIFace.Rect,System.Boolean,Sims3.SimIFace.Color)",
		&[Float(1.0)],
	),
	scaling_of(
		"Sims3.SimIFace.Rect Sims3.UI.FamilyTreeDialog::ConnectSims(Sims3.UI.SimTreeInfo,Sims3.UI.SimTreeInfo,System.Boolean,System.Boolean,System.Boolean,Sims3.SimIFace.Color)",
		&[Float(1.0), Float(4.0), Float(5.0)],
	),
	scaling_of(
		"Sims3.SimIFace.Rect Sims3.UI.CAS.CASFamilyScreen::RecurseLayoutDescendants(Sims3.UI.CAS.CASFamilyScreen/SimTreeInfo,System.Single,System.Single)",
		&[StaticField("Y_DIST_BETWEEN_THUMBS")],
	),
	scaling_of(
		"System.Void Sims3.UI.CAS.CASFamilyScreen::RefreshFamily()",
		&[StaticField("Y_DIST_BETWEEN_THUMBS")],
	),
	scaling_of(
		"System.Void Sims3.UI.FamilyTreeDialog::Layout(System.Int32,System.Int32)",
		&[
			Float(1.0),
			Float(10.0),
			StaticField("X_DIST_BETWEEN_THUMBS"),
			StaticField("Sims3.UI.FamilyTreeThumb::kRegularArea.x"),
		],
	),
	scaling_of(
		"Sims3.SimIFace.Rect Sims3.UI.FamilyTreeDialog::GenericLayoutParents(System.Int32,System.Int32,Sims3.UI.SimTreeInfo,Sims3.UI.SimTreeInfo,System.Boolean,System.Boolean)",
		&[StaticField("X_DIST_BETWEEN_THUMBS")],
	),
	scaling_of(
		"Sims3.SimIFace.Rect Sims3.UI.FamilyTreeDialog::RecurseLayoutParents(System.Int32,System.Int32,Sims3.UI.SimTreeInfo,System.Int32)",
		&[
			StaticField("X_DIST_BETWEEN_THUMBS"),
			StaticField("Y_DIST_BETWEEN_THUMBS"),
			StaticField("Sims3.UI.FamilyTreeThumb::kRegularArea.x"),
			StaticField("Sims3.UI.FamilyTreeThumb::kRegularArea.y"),
		],
	),
	scaling_of(
		"Sims3.SimIFace.Rect Sims3.UI.FamilyTreeDialog::RecurseLayoutChildren(System.Int32,System.Int32,Sims3.UI.SimTreeInfo,Sims3.UI.SimTreeInfo,System.Int32,System.Boolean,System.Boolean)",
		&[
			StaticField("X_DIST_BETWEEN_THUMBS"),
			StaticField("Y_DIST_BETWEEN_THUMBS"),
			StaticField("Sims3.UI.FamilyTreeThumb::kRegularArea.x"),
		],
	),
	scaling_of(
		"System.Void Sims3.UI.FamilyTreeDialog::RefreshTree(Sims3.UI.CAS.IMiniSimDescription)",
		&[
			Float(15.0),
			Integer(5),
			StaticField("BUFFER"),
			StaticField("SCROLL_BUFFER"),
			StaticField("MIN_WIDTH"),
			StaticField("MIN_HEIGHT"),
		],
	),
	scaling_of(
		"System.Void Sims3.UI.FamilyTreeThumb::set_SelectedThumb(System.Boolean)",
		&[
			StaticField("Sims3.UI.FamilyTreeThumb::kRegularArea.x"),
			StaticField("Sims3.UI.FamilyTreeThumb::kRegularArea.y"),
			StaticField("Sims3.UI.FamilyTreeThumb::kSelectedArea.x"),
			StaticField("Sims3.UI.FamilyTreeThumb::kSelectedArea.y"),
		],
	),
	scaling_of(
		"System.Void Sims3.UI.Hud.AdventureRewardsShopDialog::CompletePurchase(System.Int32,Sims3.UI.Hud.AdventureRewardStoreInventoryRowController,Sims3.UI.Hud.IUIAdventureReward)",
		&[Float(10.0)],
	),
	scaling_of(
		"System.Void Sims3.UI.Hud.AdventureJournalDialog::.ctor()",
		&[Float(10.0)],
	),
	scaling_of(
		"System.Void Sims3.UI.Hud.FestivalTicketDialog::CompletePurchase(System.Int32,Sims3.UI.Hud.FestivalTicketInventoryRowController,Sims3.UI.Hud.IUIFestivalTicketReward)",
		&[Float(10.0)],
	),
	scaling_of(
		"System.Void Sims3.UI.Hud.OpportunitiesPanel::OnHouseholdAncientCoinCountChanged(System.Int32,System.Int32)",
		&[Float(10.0), Float(50.0)],
	),
	scaling_of(
		"System.Void Sims3.UI.Hud.OpportunityDialog::BeginZoop()",
		&[Float(10.0), Float(50.0)],
	),
	scaling_of(
		"System.Void Sims3.UI.Hud.RewardTraitsPanel::StartWishFulfilledZoop(Sims3.UI.Hud.IDreamAndPromise)",
		&[Float(10.0), Float(50.0)],
	),
	scaling_of(
		"System.Void Sims3.UI.Hud.RewardTraitsShopDialog::CompletePurchase(System.Int32,Sims3.UI.Hud.RewardTraitStoreInventoryRowController,Sims3.UI.Hud.RewardTraitAdditionResult)",
		&[Float(10.0)],
	),
	scaling_of(
		"System.Void Sims3.UI.BlogAppDialog::OnTick(Sims3.UI.WindowBase,Sims3.UI.UIEventArgs)",
		&[StaticField("kTickerTextRate")],
	),
	scaling_of(
		"System.Void Sims3.UI.BuyController::OnTogglePageClicked(Sims3.UI.WindowBase,Sims3.UI.UIButtonClickEventArgs)",
		&[Float(51.0)],
	),
	scaling_of(
		"System.Void Sims3.UI.CAS.CAP.CAPCharacter::UpdateTraitIconPositions()",
		&[FloatAt {
			value: 0.5,
			index: 3,
		}],
	),
	scaling_of(
		"System.Void Sims3.UI.CAS.CASCharacter::UpdateTraitIconPositions()",
		&[FloatAt {
			value: 0.5,
			index: 3,
		}],
	),
	scaling_of(
		"System.Void Sims3.UI.CAS.CASClothingCategory::HideUnusedIcons()",
		&[Float(-3.0), Float(39.0), Float(42.0), Float(159.0)],
	),
	scaling_of(
		"System.Void Sims3.UI.CAS.CASHair::HideUnusedIcons()",
		&[Float(-2.0), Float(40.0), Float(42.0), Float(210.0)],
	),
	scaling_of(
		"System.Void Sims3.UI.CAS.CASMakeup::HideUnusedIcons()",
		&[Float(-3.0), Float(39.0), Float(42.0), Float(110.0)],
	),
	scaling_of(
		"System.Void Sims3.UI.CAS.CASRequiredItemsDialog::UpdateTraitIconPositions()",
		&[FloatAt {
			value: 0.5,
			index: 3,
		}],
	),
	scaling_of(
		"System.Void Sims3.UI.Hud.ActiveCareerPanel::UpdateDaysofWeek()",
		&[Float(-35.0)],
	),
	scaling_of(
		"System.Void Sims3.UI.Hud.InteractionQueueItem::ToneSelectionChange(Sims3.UI.WindowBase,Sims3.UI.UISelectionChangeEventArgs)",
		&[StaticField("kGreyedOutTooltipOffset")],
	),
	scaling_of(
		"System.Void Sims3.UI.Hud.MapviewHoverButton::OnCameraAtMaxZoom(System.Boolean)",
		&[StaticField("kOffsetFromMouseCursor")],
	),
	scaling_of(
		"System.Void Sims3.UI.Hud.SimDisplay::CheckSkewerDisplacement()",
		&[
			StaticField("kSkewerDisplacement"),
			StaticField("kSkewerPadding"),
		],
	),
	scaling_of(
		"System.Void Sims3.UI.ScreenGrabController::UpdateCameraParameters()",
		&[Float(10.0)],
	),
	scaling_of(
		"System.Boolean Sims3.UI.ScreenGrabController::Init(System.UInt32,System.UInt32,System.UInt32,System.UInt32)",
		&[Float(1024.0), Float(768.0)],
	),
	scaling_of(
		"Sims3.UI.Tooltip Sims3.UI.TraitsPickerDialog::CreateTraitsTooltip(Sims3.SimIFace.Vector2,Sims3.UI.WindowBase,Sims3.SimIFace.Vector2&)",
		&[Float(10.0)],
	),
	scaling_of(
		"Sims3.UI.Tooltip Sims3.UI.TraitsPickerDialog::CreateAppliedTraitsTooltip(Sims3.SimIFace.Vector2,Sims3.UI.WindowBase,Sims3.SimIFace.Vector2&)",
		&[Float(10.0), Float(60.0), Float(120.0)],
	),
	scaling_of(
		"Sims3.UI.Tooltip Sims3.UI.WishPickerDialog::CreateWishesTooltip(Sims3.SimIFace.Vector2,Sims3.UI.WindowBase,Sims3.SimIFace.Vector2&)",
		&[Float(10.0), Float(60.0), Float(120.0)],
	),
	scaling_of(
		"Sims3.UI.Tooltip Sims3.UI.Hud.OpportunitiesPanel::CreateTooltip(Sims3.SimIFace.Vector2,Sims3.UI.WindowBase,Sims3.SimIFace.Vector2&)",
		&[Float(30.0)],
	),
];

pub(super) const UI_CURSORS: &[Patch] = &[
	scaling_of(
		"System.Void Sims3.UI.SceneMgrWindow::RegisterCameraCursors()",
		&[Float(15.0)],
	),
	scaling_of(
		"System.Void Sims3.UI.CAS.CAPSmallMultiColorPickerDialog::.ctor(Sims3.SimIFace.Color[],System.Int32,System.Boolean,System.String,Sims3.UI.CAS.CAPSmallMultiColorPickerDialog/PickerType,Sims3.SimIFace.CAS.CASPart[],Sims3.SimIFace.CAS.CASPart,Sims3.SimIFace.Vector2)",
		&[Float(18.0)],
	),
	scaling_of(
		"System.Void Sims3.UI.CAS.CASCompositorController::InitCursors()",
		&[Float(18.0), Float(20.0), Float(22.0), Float(35.0)],
	),
	scaling_of(
		"System.Void Sims3.UI.CAS.CASFamilyScreen::Init()",
		&[Float(25.0)],
	),
	scaling_of(
		"System.Void Sims3.UI.CAS.CASHairAdvancedDialog::.ctor(Sims3.SimIFace.CAS.BodyTypes,System.Collections.Generic.List`1<Sims3.SimIFace.Color>,System.String,System.Boolean)",
		&[Float(18.0)],
	),
	scaling_of(
		"System.Void Sims3.UI.CAS.CASMultiColorPickerDialog::.ctor(Sims3.SimIFace.Color[],System.Int32,System.Boolean,System.String,Sims3.UI.CAS.CASMultiColorPickerDialog/PickerType,Sims3.SimIFace.CAS.CASPart[],Sims3.SimIFace.CAS.CASPart,Sims3.SimIFace.Vector2)",
		&[Float(18.0)],
	),
	scaling_of("System.Void Sims3.UI.CAS.CASScales::Init()", &[Float(18.0)]),
	scaling_of(
		"System.Void Sims3.UI.CAS.CASTattoo::InitCursors()",
		&[Float(20.0), Float(22.0)],
	),
	scaling_of(
		"System.Void Sims3.UI.CAS.CAP.CAPCCMAdvanced::InitCursors()",
		&[Float(20.0), Float(22.0)],
	),
	scaling_of(
		"System.Void Sims3.UI.Controller.OrganizeCollectionsDialog::InitCursors()",
		&[Float(20.0), Float(22.0)],
	),
	scaling_of(
		"System.Void Sims3.UI.GameEntry.EditTownTool::InitCursors()",
		&[Float(20.0), Float(22.0)],
	),
	scaling_of(
		"System.Void Sims3.UI.GameEntry.PlayFlowController::InitCursors()",
		&[Float(20.0), Float(22.0)],
	),
];

pub(super) const GAMEPLAY_SYSTEMS: &[Patch] = &[
	scaling_of(
		"Sims3.Gameplay.Objects.FoodObjects.Recipe Sims3.Gameplay.Objects.Vehicles.FoodTruckBase/OrderFood::ShowBuyFoodDialog()",
		&[Integer(200)],
	),
	scaling_of(
		"Sims3.Gameplay.Objects.FoodObjects.Recipe Sims3.Gameplay.Objects.Vehicles.IceCreamTruck/OrderIceCream::ShowBuyFoodDialog()",
		&[Integer(200)],
	),
	scaling_of(
		"Sims3.Gameplay.Objects.Vehicles.Vehicle/VehicleInfo Sims3.Gameplay.Objects.Vehicles.Vehicle::ShowBuyDialog(Sims3.Gameplay.Actors.Sim,Sims3.Gameplay.Interfaces.ISupportsBuyingVehicles)",
		&[Integer(200)],
	),
	scaling_of(
		"System.Boolean Sims3.Gameplay.ActorSystems.OccultGenie/MakeWish::MakeSimLoveMe()",
		&[Integer(500)],
	),
	scaling_of(
		"System.Boolean Sims3.Gameplay.ActorSystems.OccultGenie/MakeWish::RessurectSim()",
		&[Integer(500)],
	),
	scaling_of(
		"System.Boolean Sims3.Gameplay.Objects.Fishing.Fish/FishDonatableDefinition::CustomAction(Sims3.Gameplay.ObjectComponents.IDonatableDefinition)",
		&[Integer(256)],
	),
	scaling_of(
		"System.Boolean Sims3.Gameplay.Skills.Bartending/NameDrinkAfterSim::Run()",
		&[Integer(256), Integer(92)],
	),
	scaling_of(
		"System.Collections.Generic.List`1<Sims3.Gameplay.Actors.Sim> Sims3.Gameplay.Actors.Sim/CreateStudyGroup::PopPicker(System.Collections.Generic.List`1<Sims3.Gameplay.Actors.Sim>)",
		&[Integer(230)],
	),
	scaling_of(
		"System.Collections.Generic.List`1<Sims3.UI.ObjectPicker/HeaderInfo> Sims3.Gameplay.Skills.Bartending::HeaderInfo(System.Int32)",
		&[Integer(225), Integer(384), Integer(90)],
	),
	scaling_of(
		"System.Collections.Generic.List`1<Sims3.UI.ObjectPicker/HeaderInfo> Sims3.Gameplay.Skills.BotBuildingSkill::HeaderInfo(System.Int32)",
		&[Integer(200), Integer(102), Integer(80)],
	),
	scaling_of(
		"System.Collections.Generic.List`1<Sims3.UI.ObjectPicker/HeaderInfo> Sims3.Gameplay.Skills.Consignment::HeaderInfo(System.Int32)",
		&[Integer(125), Integer(275)],
	),
	scaling_of(
		"System.Collections.Generic.List`1<Sims3.UI.ObjectPicker/HeaderInfo> Sims3.Gameplay.Skills.Cooking::HeaderInfo(System.Int32)",
		&[Integer(102), Integer(200), Integer(70), Integer(115)],
	),
	scaling_of(
		"System.Collections.Generic.List`1<Sims3.UI.ObjectPicker/HeaderInfo> Sims3.Gameplay.Skills.Fishing::HeaderInfo(System.Int32)",
		&[Integer(70), Integer(160), Integer(130)],
	),
	scaling_of(
		"System.Collections.Generic.List`1<Sims3.UI.ObjectPicker/HeaderInfo> Sims3.Gameplay.Skills.Gardening::HeaderInfo(System.Int32)",
		&[Integer(200)],
	),
	scaling_of(
		"System.Collections.Generic.List`1<Sims3.UI.ObjectPicker/HeaderInfo> Sims3.Gameplay.Skills.Handiness::HeaderInfo(System.Int32)",
		&[Integer(125), Integer(275)],
	),
	scaling_of(
		"System.Collections.Generic.List`1<Sims3.UI.ObjectPicker/HeaderInfo> Sims3.Gameplay.Skills.InventingSkill::HeaderInfo(System.Int32)",
		&[Integer(70), Integer(200), Integer(80)],
	),
	scaling_of(
		"System.Collections.Generic.List`1<Sims3.UI.ObjectPicker/HeaderInfo> Sims3.Gameplay.Skills.Jumping::HeaderInfo(System.Int32)",
		&[Integer(50), Integer(70), Integer(200), Integer(180)],
	),
	scaling_of(
		"System.Collections.Generic.List`1<Sims3.UI.ObjectPicker/HeaderInfo> Sims3.Gameplay.Skills.LogicSkill::HeaderInfo(System.Int32)",
		&[Integer(70), Integer(170), Integer(200)],
	),
	scaling_of(
		"System.Collections.Generic.List`1<Sims3.UI.ObjectPicker/HeaderInfo> Sims3.Gameplay.Skills.NectarSkill::HeaderInfo(System.Int32)",
		&[Integer(275), Integer(125)],
	),
	scaling_of(
		"System.Collections.Generic.List`1<Sims3.UI.ObjectPicker/HeaderInfo> Sims3.Gameplay.Skills.Photography::HeaderInfo(System.Int32)",
		&[Integer(200), Integer(60)],
	),
	scaling_of(
		"System.Collections.Generic.List`1<Sims3.UI.ObjectPicker/HeaderInfo> Sims3.Gameplay.Skills.Racing::HeaderInfo(System.Int32)",
		&[Integer(70), Integer(180), Integer(50), Integer(200)],
	),
	scaling_of(
		"System.Collections.Generic.List`1<Sims3.UI.ObjectPicker/HeaderInfo> Sims3.Gameplay.Skills.RidingSkill::HeaderInfo(System.Int32)",
		&[Integer(180), Integer(200)],
	),
	scaling_of(
		"System.Collections.Generic.List`1<Sims3.UI.ObjectPicker/HeaderInfo> Sims3.Gameplay.Skills.RockBand::HeaderInfo(System.Int32)",
		&[StaticField("kColumnWidthSize")],
	),
	scaling_of(
		"System.Collections.Generic.List`1<Sims3.UI.ObjectPicker/HeaderInfo> Sims3.Gameplay.Skills.SpellcraftSkill::HeaderInfo(System.Int32)",
		&[Integer(80), Integer(102), Integer(200)],
	),
	scaling_of(
		"System.Collections.Generic.List`1<Sims3.UI.ObjectPicker/HeaderInfo> Sims3.Gameplay.Skills.Writing::HeaderInfo(System.Int32)",
		&[Integer(120), Integer(160), Integer(155)],
	),
	scaling_of(
		"System.Void Sims3.Gameplay.ActiveCareer.ActiveCareers.SingerCareer/PerformSong/Definition::PopulatePieMenuPicker(Sims3.Gameplay.Interactions.InteractionInstanceParameters&,System.Collections.Generic.List`1<Sims3.UI.ObjectPicker/TabInfo>&,System.Collections.Generic.List`1<Sims3.UI.ObjectPicker/HeaderInfo>&,System.Int32&)",
		&[Integer(500)],
	),
	scaling_of(
		"System.Void Sims3.Gameplay.ActiveCareer.AddActiveCareer/Definition::PopulatePieMenuPicker(Sims3.Gameplay.Interactions.InteractionInstanceParameters&,System.Collections.Generic.List`1<Sims3.UI.ObjectPicker/TabInfo>&,System.Collections.Generic.List`1<Sims3.UI.ObjectPicker/HeaderInfo>&,System.Int32&)",
		&[Integer(230)],
	),
	scaling_of(
		"System.Void Sims3.Gameplay.Actors.Sim/AddBuff/Definition::PopulatePieMenuPicker(Sims3.Gameplay.Interactions.InteractionInstanceParameters&,System.Collections.Generic.List`1<Sims3.UI.ObjectPicker/TabInfo>&,System.Collections.Generic.List`1<Sims3.UI.ObjectPicker/HeaderInfo>&,System.Int32&)",
		&[Integer(256)],
	),
	scaling_of(
		"System.Void Sims3.Gameplay.Actors.Sim/DEBUG_PlayReaperAnim/Definition::PopulatePieMenuPicker(Sims3.Gameplay.Interactions.InteractionInstanceParameters&,System.Collections.Generic.List`1<Sims3.UI.ObjectPicker/TabInfo>&,System.Collections.Generic.List`1<Sims3.UI.ObjectPicker/HeaderInfo>&,System.Int32&)",
		&[Integer(50), Integer(230)],
	),
	scaling_of(
		"System.Void Sims3.Gameplay.Actors.Sim/FeedHarvestable::PopulateHarvestablePicker(Sims3.Gameplay.Interactions.InteractionInstanceParameters&,System.Collections.Generic.List`1<Sims3.UI.ObjectPicker/TabInfo>&,System.Collections.Generic.List`1<Sims3.UI.ObjectPicker/HeaderInfo>&,System.Int32&)",
		&[Integer(250)],
	),
	scaling_of(
		"System.Void Sims3.Gameplay.Actors.Sim/GoForWalkWithDog/Definition::PopulatePieMenuPicker(Sims3.Gameplay.Interactions.InteractionInstanceParameters&,System.Collections.Generic.List`1<Sims3.UI.ObjectPicker/TabInfo>&,System.Collections.Generic.List`1<Sims3.UI.ObjectPicker/HeaderInfo>&,System.Int32&)",
		&[Integer(250)],
	),
	scaling_of(
		"System.Void Sims3.Gameplay.Actors.Sim/OfferBug/Definition::PopulatePieMenuPicker(Sims3.Gameplay.Interactions.InteractionInstanceParameters&,System.Collections.Generic.List`1<Sims3.UI.ObjectPicker/TabInfo>&,System.Collections.Generic.List`1<Sims3.UI.ObjectPicker/HeaderInfo>&,System.Int32&)",
		&[Integer(256)],
	),
	scaling_of(
		"System.Void Sims3.Gameplay.ActorSystems.OccultFairy/PickNewWings/Definition::PopulatePieMenuPicker(Sims3.Gameplay.Interactions.InteractionInstanceParameters&,System.Collections.Generic.List`1<Sims3.UI.ObjectPicker/TabInfo>&,System.Collections.Generic.List`1<Sims3.UI.ObjectPicker/HeaderInfo>&,System.Int32&)",
		&[Integer(6), Integer(230)],
	),
	scaling_of(
		"System.Void Sims3.Gameplay.ActorSystems.OccultGenie/SummonFood/Definition::PopulatePieMenuPicker(Sims3.Gameplay.Interactions.InteractionInstanceParameters&,System.Collections.Generic.List`1<Sims3.UI.ObjectPicker/TabInfo>&,System.Collections.Generic.List`1<Sims3.UI.ObjectPicker/HeaderInfo>&,System.Int32&)",
		&[Integer(500)],
	),
	scaling_of(
		"System.Void Sims3.Gameplay.Careers.SkillBasedCareer/AddSkillBasedCareer/Definition::PopulatePieMenuPicker(Sims3.Gameplay.Interactions.InteractionInstanceParameters&,System.Collections.Generic.List`1<Sims3.UI.ObjectPicker/TabInfo>&,System.Collections.Generic.List`1<Sims3.UI.ObjectPicker/HeaderInfo>&,System.Int32&)",
		&[Integer(230)],
	),
	scaling_of(
		"System.Void Sims3.Gameplay.Core.Mailbox/ReturnStolenItem/Definition::PopulatePieMenuPicker(Sims3.Gameplay.Interactions.InteractionInstanceParameters&,System.Collections.Generic.List`1<Sims3.UI.ObjectPicker/TabInfo>&,System.Collections.Generic.List`1<Sims3.UI.ObjectPicker/HeaderInfo>&,System.Int32&)",
		&[Integer(250)],
	),
	scaling_of(
		"System.Void Sims3.Gameplay.ObjectComponents.DonatableComponent/DonateInteraction`1/Definition`1::PopulatePieMenuPicker(Sims3.Gameplay.Interactions.InteractionInstanceParameters&,System.Collections.Generic.List`1<Sims3.UI.ObjectPicker/TabInfo>&,System.Collections.Generic.List`1<Sims3.UI.ObjectPicker/HeaderInfo>&,System.Int32&)",
		&[Integer(250)],
	),
	scaling_of(
		"System.Void Sims3.Gameplay.ObjectComponents.TreasureComponent/SetTreasureInfo/Definition::PopulatePieMenuPicker(Sims3.Gameplay.Interactions.InteractionInstanceParameters&,System.Collections.Generic.List`1<Sims3.UI.ObjectPicker/TabInfo>&,System.Collections.Generic.List`1<Sims3.UI.ObjectPicker/HeaderInfo>&,System.Int32&)",
		&[Integer(32), Integer(500)],
	),
	scaling_of(
		"System.Void Sims3.Gameplay.Objects.Bookshelf_ReadToToddler/Definition::PopulatePieMenuPicker(Sims3.Gameplay.Interactions.InteractionInstanceParameters&,System.Collections.Generic.List`1<Sims3.UI.ObjectPicker/TabInfo>&,System.Collections.Generic.List`1<Sims3.UI.ObjectPicker/HeaderInfo>&,System.Int32&)",
		&[Integer(250)],
	),
	scaling_of(
		"System.Void Sims3.Gameplay.Objects.Fishing.FishWithSelectedBait/Definition::PopulatePieMenuPicker(Sims3.Gameplay.Interactions.InteractionInstanceParameters&,System.Collections.Generic.List`1<Sims3.UI.ObjectPicker/TabInfo>&,System.Collections.Generic.List`1<Sims3.UI.ObjectPicker/HeaderInfo>&,System.Int32&)",
		&[Integer(210)],
	),
	scaling_of(
		"System.Void Sims3.Gameplay.Objects.FoodObjects.Herb::PopulatePickerWithHerbs(Sims3.Gameplay.Interactions.InteractionInstanceParameters&,System.Collections.Generic.List`1<Sims3.UI.ObjectPicker/TabInfo>&,System.Collections.Generic.List`1<Sims3.UI.ObjectPicker/HeaderInfo>&,System.Int32&)",
		&[Integer(256)],
	),
	scaling_of(
		"System.Void Sims3.Gameplay.Objects.Gardening.OmniPlant/Feed/Definition::PopulatePieMenuPicker(Sims3.Gameplay.Interactions.InteractionInstanceParameters&,System.Collections.Generic.List`1<Sims3.UI.ObjectPicker/TabInfo>&,System.Collections.Generic.List`1<Sims3.UI.ObjectPicker/HeaderInfo>&,System.Int32&)",
		&[Integer(215)],
	),
	scaling_of(
		"System.Void Sims3.Gameplay.Objects.Gardening.Plant/FertilizePlant/Definition::PopulatePieMenuPicker(Sims3.Gameplay.Interactions.InteractionInstanceParameters&,System.Collections.Generic.List`1<Sims3.UI.ObjectPicker/TabInfo>&,System.Collections.Generic.List`1<Sims3.UI.ObjectPicker/HeaderInfo>&,System.Int32&)",
		&[Integer(170)],
	),
	scaling_of(
		"System.Void Sims3.Gameplay.Objects.Island.Houseboat/DEBUG_SetHouseboatLot/Definition::PopulatePieMenuPicker(Sims3.Gameplay.Interactions.InteractionInstanceParameters&,System.Collections.Generic.List`1<Sims3.UI.ObjectPicker/TabInfo>&,System.Collections.Generic.List`1<Sims3.UI.ObjectPicker/HeaderInfo>&,System.Int32&)",
		&[Integer(250)],
	),
	scaling_of(
		"System.Void Sims3.Gameplay.Objects.Island.Houseboat/DEBUG_SetPortLotTo/Definition::PopulatePieMenuPicker(Sims3.Gameplay.Interactions.InteractionInstanceParameters&,System.Collections.Generic.List`1<Sims3.UI.ObjectPicker/TabInfo>&,System.Collections.Generic.List`1<Sims3.UI.ObjectPicker/HeaderInfo>&,System.Int32&)",
		&[Integer(250)],
	),
	scaling_of(
		"System.Void Sims3.Gameplay.Objects.Misc.MosquitoRepellent/SpraySim/Definition::PopulatePieMenuPicker(Sims3.Gameplay.Interactions.InteractionInstanceParameters&,System.Collections.Generic.List`1<Sims3.UI.ObjectPicker/TabInfo>&,System.Collections.Generic.List`1<Sims3.UI.ObjectPicker/HeaderInfo>&,System.Int32&)",
		&[Integer(230)],
	),
	scaling_of(
		"System.Void Sims3.Gameplay.Objects.Miscellaneous.FacePaintingBooth/GetPainted/Definition::PopulatePieMenuPicker(Sims3.Gameplay.Interactions.InteractionInstanceParameters&,System.Collections.Generic.List`1<Sims3.UI.ObjectPicker/TabInfo>&,System.Collections.Generic.List`1<Sims3.UI.ObjectPicker/HeaderInfo>&,System.Int32&)",
		&[Integer(210)],
	),
	scaling_of(
		"System.Void Sims3.Gameplay.OnlineGiftingSystem.OnlineGiftingManager::DEBUG_ShowGiftPicker(System.String,System.Boolean)",
		&[Integer(64), Integer(256)],
	),
	scaling_of(
		"System.Void Sims3.Gameplay.Skills.DEBUG_AddSkillOrSetLevel/Definition::PopulatePieMenuPicker(Sims3.Gameplay.Interactions.InteractionInstanceParameters&,System.Collections.Generic.List`1<Sims3.UI.ObjectPicker/TabInfo>&,System.Collections.Generic.List`1<Sims3.UI.ObjectPicker/HeaderInfo>&,System.Int32&)",
		&[Integer(250), Integer(150)],
	),
	scaling_of(
		"System.Collections.Generic.List`1<Sims3.UI.ObjectPicker/TabInfo> Sims3.Gameplay.Skills.NectarSkill::get_SecondaryTabs()",
		&[Integer(50)],
	),
	scaling_of(
		"System.Collections.Generic.List`1<Sims3.UI.ObjectPicker/TabInfo> Sims3.Gameplay.Skills.Writing::get_SecondaryTabs()",
		&[Integer(50)],
	),
	scaling_of(
		"System.Void Sims3.Gameplay.Interactions.InteractionDefinition`3::PopulateSimPicker(Sims3.Gameplay.Actors.Sim,Sims3.Gameplay.Interactions.InteractionInstanceParameters&,System.Collections.Generic.List`1<Sims3.UI.ObjectPicker/TabInfo>&,System.Collections.Generic.List`1<Sims3.UI.ObjectPicker/HeaderInfo>&,System.Collections.Generic.List`1<Sims3.Gameplay.Actors.Sim>,System.Boolean,System.Boolean)",
		&[Integer(40), Integer(230)],
	),
	scaling_of(
		"System.Void Sims3.Gameplay.Interactions.InteractionDefinition`3::PopulateSimPicker(Sims3.Gameplay.Interactions.InteractionInstanceParameters&,System.Collections.Generic.List`1<Sims3.UI.ObjectPicker/TabInfo>&,System.Collections.Generic.List`1<Sims3.UI.ObjectPicker/HeaderInfo>&,System.Collections.Generic.List`1<Sims3.Gameplay.CAS.SimDescription>,System.Boolean,System.Collections.Generic.List`1<Sims3.Gameplay.Interactions.InteractionDefinition`3/SimPickerAdditionalTextColumn<TActor,TTarget,TInteraction>>)",
		&[Integer(40), Integer(230), Integer(270)],
	),
	scaling_of(
		"System.Void Sims3.Gameplay.Objects.Bookshelf_Read/Definition::PopulatePieMenuPicker(Sims3.Gameplay.Interactions.InteractionInstanceParameters&,System.Collections.Generic.List`1<Sims3.UI.ObjectPicker/TabInfo>&,System.Collections.Generic.List`1<Sims3.UI.ObjectPicker/HeaderInfo>&,System.Int32&)",
		&[Integer(250)],
	),
	scaling_of(
		"System.Void Sims3.Gameplay.Objects.TownieMaker::BuildSimPicker(System.Collections.Generic.List`1<Sims3.UI.ObjectPicker/TabInfo>&,System.Collections.Generic.List`1<Sims3.UI.ObjectPicker/HeaderInfo>&,System.Collections.Generic.List`1<Sims3.Gameplay.CAS.SimDescription>)",
		&[Integer(230)],
	),
	scaling_of(
		"System.Void Sims3.Gameplay.Actors.Sim/GiveGift/Definition::PopulatePieMenuPicker(Sims3.Gameplay.Interactions.InteractionInstanceParameters&,System.Collections.Generic.List`1<Sims3.UI.ObjectPicker/TabInfo>&,System.Collections.Generic.List`1<Sims3.UI.ObjectPicker/HeaderInfo>&,System.Int32&)",
		&[Integer(500)],
	),
	scaling_of(
		"System.Void Sims3.Gameplay.UI.HudModel::ShowDegreePicker(Sims3.Gameplay.Actors.Sim,System.Object)",
		&[Integer(230)],
	),
	scaling_of(
		"System.Void Sims3.Gameplay.CAS.OutfitUtils::PopulatePieMenuPickerWithOutfits(Sims3.Gameplay.Actors.Sim,System.Collections.Generic.List`1<Sims3.UI.ObjectPicker/TabInfo>&,System.Collections.Generic.List`1<Sims3.UI.ObjectPicker/HeaderInfo>&,System.Int32&,Sims3.Gameplay.CAS.OutfitUtils/GreyedOutOutfitCallback)",
		&[Integer(50), Integer(250)],
	),
	scaling_of(
		"System.Void Sims3.Gameplay.CelebritySystem.DeflectScandal/Definition::PopulatePieMenuPicker(Sims3.Gameplay.Interactions.InteractionInstanceParameters&,System.Collections.Generic.List`1<Sims3.UI.ObjectPicker/TabInfo>&,System.Collections.Generic.List`1<Sims3.UI.ObjectPicker/HeaderInfo>&,System.Int32&)",
		&[Integer(120)],
	),
	scaling_of(
		"System.Void Sims3.Gameplay.CelebritySystem.NameDrop/Definition::PopulatePieMenuPicker(Sims3.Gameplay.Interactions.InteractionInstanceParameters&,System.Collections.Generic.List`1<Sims3.UI.ObjectPicker/TabInfo>&,System.Collections.Generic.List`1<Sims3.UI.ObjectPicker/HeaderInfo>&,System.Int32&)",
		&[Integer(120)],
	),
	scaling_of(
		"System.Void Sims3.Gameplay.UI.MovingWorldDialog::PopulateWorldFileComboBox()",
		&[Float(15.0), Float(27.0), Float(205.0), Float(227.0)],
	),
	scaling_of(
		"System.Boolean Sims3.Gameplay.UI.ColorWheelSelector::UpdateSelectorPosition()",
		&[Float(10.0)],
	),
	scaling_of(
		"System.Boolean Sims3.Gameplay.UI.ColorWheelSelector::UpdateSelectorPosition(Sims3.SimIFace.Vector2)",
		&[Float(3.0), Float(10.0), Float(75.0)],
	),
	scaling_of(
		"System.Void Sims3.Gameplay.UI.ColorWheelSelector::ColorFromPoint(Sims3.SimIFace.Vector2,System.Single&,System.Single&,System.Single&)",
		&[Float(75.0)],
	),
	scaling_of(
		"Sims3.SimIFace.Vector2 Sims3.Gameplay.UI.ColorWheelSelector::PointFromColor(System.Single,System.Single)",
		&[Float(75.0)],
	),
	scaling_of(
		"Sims3.SimIFace.Vector3[] Sims3.Gameplay.UI.ColorWheelSelector::GetCompoundColors(System.Single,System.Single,System.Single,Sims3.SimIFace.Vector2[]&)",
		&[Float(75.0)],
	),
	scaling_of(
		"Sims3.SimIFace.Vector3[] Sims3.Gameplay.UI.ColorWheelSelector::GetTriadColors(System.Single,System.Single,System.Single,Sims3.SimIFace.Vector2[]&)",
		&[Float(75.0)],
	),
	scaling_of(
		"Sims3.SimIFace.Vector3[] Sims3.Gameplay.UI.ColorWheelSelector::GetAnalogousColors(System.Single,System.Single,System.Single,Sims3.SimIFace.Vector2[]&)",
		&[Float(75.0)],
	),
	scaling_of(
		"System.Boolean Sims3.Gameplay.Objects.Vehicles.Vehicle/BuyVehicleFromISupportsBuyingVehicles::Run()",
		&[Float(10.0), Float(150.0)],
	),
];

pub(super) const GAMEPLAY_OBJECTS: &[Patch] = &[
	scaling_of(
		"System.Void Sims3.Gameplay.Objects.Electronics.Computer/PurchaseWrittenBooks/Definition::PopulatePieMenuPicker(Sims3.Gameplay.Interactions.InteractionInstanceParameters&,System.Collections.Generic.List`1<Sims3.UI.ObjectPicker/TabInfo>&,System.Collections.Generic.List`1<Sims3.UI.ObjectPicker/HeaderInfo>&,System.Int32&)",
		&[Integer(50), Integer(230)],
	),
	scaling_of(
		"Sims3.Gameplay.Objects.Electronics.Jukebox/SongData Sims3.Gameplay.Objects.Electronics.Jukebox/ChangeSong::ShowChangeSongDialog()",
		&[Integer(200)],
	),
	scaling_of(
		"Sims3.Gameplay.Objects.FoodObjects.Recipe Sims3.Gameplay.Objects.Register.ShoppingRegister::ShowBuyFoodDialog(Sims3.Gameplay.Actors.Sim)",
		&[Integer(200)],
	),
	scaling_of(
		"Sims3.Gameplay.Objects.Urnstone Sims3.Gameplay.Objects.Alchemy.PhilosopherStone/BindGhost::PopPicker(System.Collections.Generic.List`1<Sims3.Gameplay.Objects.Urnstone>)",
		&[Integer(230)],
	),
	scaling_of(
		"System.Collections.Generic.List`1<Sims3.Gameplay.Interfaces.IGameObject> Sims3.Gameplay.Objects.HobbiesSkills.GemCuttingMachine/CutGemWithMachine::ShowGemSelectionDialog()",
		&[Integer(250)],
	),
	scaling_of(
		"System.Collections.Generic.List`1<Sims3.Gameplay.Objects.ScientificSample> Sims3.Gameplay.Objects.HobbiesSkills.ScienceResearchStation::ShowSingleSampleSelectionDialog(Sims3.Gameplay.Actors.Sim,System.String,System.String,System.String,System.String,System.String,Sims3.Gameplay.Objects.HobbiesSkills.ScienceResearchStation/SelectionDelegate)",
		&[Integer(250)],
	),
	scaling_of(
		"System.Collections.Generic.List`1<T> Sims3.Gameplay.Objects.HobbiesSkills.ScienceResearchStation::ShowItemStackSelectionDialog(Sims3.Gameplay.Actors.Sim,System.String,System.String,System.String,System.String,System.String,Sims3.Gameplay.Objects.HobbiesSkills.ScienceResearchStation/SelectionDelegate)",
		&[Integer(250)],
	),
	scaling_of(
		"System.Boolean Sims3.Gameplay.Objects.Miscellaneous.FestivalTicket::GrantFestivalTickets(Sims3.Gameplay.Actors.Sim,System.Int32)",
		&[Float(100.0)],
	),
	scaling_of(
		"System.UInt16 Sims3.Gameplay.Objects.Miscellaneous.Shopping.BaseFoodStand::ShowBuyFoodDialog(Sims3.Gameplay.Actors.Sim)",
		&[Integer(200)],
	),
	scaling_of(
		"System.Void Sims3.Gameplay.Objects.CookingObjects.Cake/HaveBirthdayFor/Definition::PopulatePieMenuPicker(Sims3.Gameplay.Interactions.InteractionInstanceParameters&,System.Collections.Generic.List`1<Sims3.UI.ObjectPicker/TabInfo>&,System.Collections.Generic.List`1<Sims3.UI.ObjectPicker/HeaderInfo>&,System.Int32&)",
		&[Integer(230)],
	),
	scaling_of(
		"System.Void Sims3.Gameplay.Objects.Counters.BarAdvanced::PopulatePickerWithNectar(Sims3.Gameplay.Interactions.InteractionInstanceParameters&,System.Collections.Generic.List`1<Sims3.UI.ObjectPicker/TabInfo>&,System.Collections.Generic.List`1<Sims3.UI.ObjectPicker/HeaderInfo>&,System.Int32&)",
		&[Integer(256)],
	),
	scaling_of(
		"System.Void Sims3.Gameplay.Objects.Decorations.BirdCage/TeachToTalk/Definition::PopulatePieMenuPicker(Sims3.Gameplay.Interactions.InteractionInstanceParameters&,System.Collections.Generic.List`1<Sims3.UI.ObjectPicker/TabInfo>&,System.Collections.Generic.List`1<Sims3.UI.ObjectPicker/HeaderInfo>&,System.Int32&)",
		&[Integer(250)],
	),
	scaling_of(
		"System.Void Sims3.Gameplay.Objects.Decorations.DigitalFishTank/RemoveFish/Definition::PopulatePieMenuPicker(Sims3.Gameplay.Interactions.InteractionInstanceParameters&,System.Collections.Generic.List`1<Sims3.UI.ObjectPicker/TabInfo>&,System.Collections.Generic.List`1<Sims3.UI.ObjectPicker/HeaderInfo>&,System.Int32&)",
		&[Integer(256)],
	),
	scaling_of(
		"System.Void Sims3.Gameplay.Objects.Decorations.DigitalFishTank/Stock/Definition::PopulatePieMenuPicker(Sims3.Gameplay.Interactions.InteractionInstanceParameters&,System.Collections.Generic.List`1<Sims3.UI.ObjectPicker/TabInfo>&,System.Collections.Generic.List`1<Sims3.UI.ObjectPicker/HeaderInfo>&,System.Int32&)",
		&[Integer(256)],
	),
	scaling_of(
		"System.Void Sims3.Gameplay.Objects.Electronics.Computer/HackOntoClubListing/Definition::PopulatePieMenuPicker(Sims3.Gameplay.Interactions.InteractionInstanceParameters&,System.Collections.Generic.List`1<Sims3.UI.ObjectPicker/TabInfo>&,System.Collections.Generic.List`1<Sims3.UI.ObjectPicker/HeaderInfo>&,System.Int32&)",
		&[Integer(210)],
	),
	scaling_of(
		"System.Void Sims3.Gameplay.Objects.Electronics.TV::PopulatePiePickerForDataDiscs(Sims3.Gameplay.Interactions.InteractionInstanceParameters&,System.Collections.Generic.List`1<Sims3.UI.ObjectPicker/TabInfo>&,System.Collections.Generic.List`1<Sims3.UI.ObjectPicker/HeaderInfo>&,System.Int32&)",
		&[Integer(250)],
	),
	scaling_of(
		"System.Void Sims3.Gameplay.Objects.Environment.Sandbox/BuryObject/Definition::PopulatePieMenuPicker(Sims3.Gameplay.Interactions.InteractionInstanceParameters&,System.Collections.Generic.List`1<Sims3.UI.ObjectPicker/TabInfo>&,System.Collections.Generic.List`1<Sims3.UI.ObjectPicker/HeaderInfo>&,System.Int32&)",
		&[Integer(250)],
	),
	scaling_of(
		"System.Void Sims3.Gameplay.Objects.MinorPets.MinorPetTerrarium/PutAway/Definition::PopulatePieMenuPicker(Sims3.Gameplay.Interactions.InteractionInstanceParameters&,System.Collections.Generic.List`1<Sims3.UI.ObjectPicker/TabInfo>&,System.Collections.Generic.List`1<Sims3.UI.ObjectPicker/HeaderInfo>&,System.Int32&)",
		&[Integer(250)],
	),
	scaling_of(
		"System.Void Sims3.Gameplay.Objects.Miscellaneous.TreasureChestEP10/AssignTreasure/Definition::PopulatePieMenuPicker(Sims3.Gameplay.Interactions.InteractionInstanceParameters&,System.Collections.Generic.List`1<Sims3.UI.ObjectPicker/TabInfo>&,System.Collections.Generic.List`1<Sims3.UI.ObjectPicker/HeaderInfo>&,System.Int32&)",
		&[Integer(150)],
	),
	scaling_of(
		"System.Void Sims3.Gameplay.Objects.Pets.PetBowl/FeedPetGourmet/FeedGourmetDefinition::PopulatePieMenuPicker(Sims3.Gameplay.Interactions.InteractionInstanceParameters&,System.Collections.Generic.List`1<Sims3.UI.ObjectPicker/TabInfo>&,System.Collections.Generic.List`1<Sims3.UI.ObjectPicker/HeaderInfo>&,System.Int32&)",
		&[Integer(210)],
	),
	scaling_of(
		"System.Void Sims3.Gameplay.Objects.RabbitHoles.MovieSet/SellScriptChoose/Definition::PopulatePieMenuPicker(Sims3.Gameplay.Interactions.InteractionInstanceParameters&,System.Collections.Generic.List`1<Sims3.UI.ObjectPicker/TabInfo>&,System.Collections.Generic.List`1<Sims3.UI.ObjectPicker/HeaderInfo>&,System.Int32&)",
		&[Integer(125), Integer(215)],
	),
	scaling_of(
		"System.Void Sims3.Gameplay.Objects.RabbitHoles.ScienceLab/SellInsectChoose/Definition::PopulatePieMenuPicker(Sims3.Gameplay.Interactions.InteractionInstanceParameters&,System.Collections.Generic.List`1<Sims3.UI.ObjectPicker/TabInfo>&,System.Collections.Generic.List`1<Sims3.UI.ObjectPicker/HeaderInfo>&,System.Int32&)",
		&[Integer(215), Integer(125)],
	),
	scaling_of(
		"System.Void Sims3.Gameplay.Objects.RabbitHoles.ScienceLab/SellSamplesChoose/Definition::PopulatePieMenuPicker(Sims3.Gameplay.Interactions.InteractionInstanceParameters&,System.Collections.Generic.List`1<Sims3.UI.ObjectPicker/TabInfo>&,System.Collections.Generic.List`1<Sims3.UI.ObjectPicker/HeaderInfo>&,System.Int32&)",
		&[Integer(215), Integer(125)],
	),
	scaling_of(
		"System.Void Sims3.Gameplay.Objects.RabbitHoles.ScienceLab/SellSpiritChoose/Definition::PopulatePieMenuPicker(Sims3.Gameplay.Interactions.InteractionInstanceParameters&,System.Collections.Generic.List`1<Sims3.UI.ObjectPicker/TabInfo>&,System.Collections.Generic.List`1<Sims3.UI.ObjectPicker/HeaderInfo>&,System.Int32&)",
		&[Integer(215), Integer(125)],
	),
	scaling_of(
		"System.Void Sims3.Gameplay.Objects.TombObjects.TreasureChest/SetTreasureChestInfo/Definition::PopulatePieMenuPicker(Sims3.Gameplay.Interactions.InteractionInstanceParameters&,System.Collections.Generic.List`1<Sims3.UI.ObjectPicker/TabInfo>&,System.Collections.Generic.List`1<Sims3.UI.ObjectPicker/HeaderInfo>&,System.Int32&)",
		&[Integer(500)],
	),
	scaling_of(
		"System.Boolean Sims3.Gameplay.Objects.Beds.BedDreamPod::ShowDreamSelectionDialog(Sims3.Gameplay.Actors.Sim,Sims3.Gameplay.Actors.Sim,Sims3.Gameplay.Interfaces.DreamIdentification&)",
		&[Integer(256)],
	),
	scaling_of(
		"System.Void Sims3.Gameplay.Objects.Decorations.FishTank/Stock/Definition::PopulatePieMenuPicker(Sims3.Gameplay.Interactions.InteractionInstanceParameters&,System.Collections.Generic.List`1<Sims3.UI.ObjectPicker/TabInfo>&,System.Collections.Generic.List`1<Sims3.UI.ObjectPicker/HeaderInfo>&,System.Int32&)",
		&[Integer(256)],
	),
];

pub(super) const STORE_OBJECTS: &[Patch] = &[
	scaling_of(
		"Sims3.UI.Tooltip Sims3.Store.Objects.Turnstile::CreateTooltip(Sims3.SimIFace.Vector2,Sims3.UI.WindowBase,Sims3.SimIFace.Vector2&)",
		&[Integer(400)],
	),
	scaling_of(
		"System.Void Sims3.Store.Objects.BabyDragon/DEBUG_SetDragonType/Definition::PopulatePieMenuPicker(Sims3.Gameplay.Interactions.InteractionInstanceParameters&,System.Collections.Generic.List`1<Sims3.UI.ObjectPicker/TabInfo>&,System.Collections.Generic.List`1<Sims3.UI.ObjectPicker/HeaderInfo>&,System.Int32&)",
		&[Integer(256)],
	),
	scaling_of(
		"System.Void Sims3.Store.Objects.ChocolateFountain/ChangeChocolate/Definition::PopulatePieMenuPicker(Sims3.Gameplay.Interactions.InteractionInstanceParameters&,System.Collections.Generic.List`1<Sims3.UI.ObjectPicker/TabInfo>&,System.Collections.Generic.List`1<Sims3.UI.ObjectPicker/HeaderInfo>&,System.Int32&)",
		&[Integer(256)],
	),
	scaling_of(
		"System.Void Sims3.Store.Objects.IceCreamMaker/MakeIceCream/Definition::PopulatePieMenuPicker(Sims3.Gameplay.Interactions.InteractionInstanceParameters&,System.Collections.Generic.List`1<Sims3.UI.ObjectPicker/TabInfo>&,System.Collections.Generic.List`1<Sims3.UI.ObjectPicker/HeaderInfo>&,System.Int32&)",
		&[Integer(256)],
	),
	scaling_of(
		"System.Void Sims3.Store.Objects.IceCreamMaker/RemoveCustomFlavor/Definition::PopulatePieMenuPicker(Sims3.Gameplay.Interactions.InteractionInstanceParameters&,System.Collections.Generic.List`1<Sims3.UI.ObjectPicker/TabInfo>&,System.Collections.Generic.List`1<Sims3.UI.ObjectPicker/HeaderInfo>&,System.Int32&)",
		&[Integer(256)],
	),
	scaling_of(
		"System.Void Sims3.Store.Objects.IndustrialOven/FixQuickMeal/Definition::PopulatePieMenuPicker(Sims3.Gameplay.Interactions.InteractionInstanceParameters&,System.Collections.Generic.List`1<Sims3.UI.ObjectPicker/TabInfo>&,System.Collections.Generic.List`1<Sims3.UI.ObjectPicker/HeaderInfo>&,System.Int32&)",
		&[Integer(500)],
	),
	scaling_of(
		"System.Void Sims3.Store.Objects.IndustrialOven/Menu/OrderFood/Definition::PopulatePieMenuPicker(Sims3.Gameplay.Interactions.InteractionInstanceParameters&,System.Collections.Generic.List`1<Sims3.UI.ObjectPicker/TabInfo>&,System.Collections.Generic.List`1<Sims3.UI.ObjectPicker/HeaderInfo>&,System.Int32&)",
		&[Integer(500)],
	),
	scaling_of(
		"System.Void Sims3.Store.Objects.IndustrialOven/SetMenuChoices/Definition::PopulatePieMenuPicker(Sims3.Gameplay.Interactions.InteractionInstanceParameters&,System.Collections.Generic.List`1<Sims3.UI.ObjectPicker/TabInfo>&,System.Collections.Generic.List`1<Sims3.UI.ObjectPicker/HeaderInfo>&,System.Int32&)",
		&[Integer(500)],
	),
	scaling_of(
		"System.Void Sims3.Store.Objects.LemonadeStand/Purchase/Definition::PopulatePieMenuPicker(Sims3.Gameplay.Interactions.InteractionInstanceParameters&,System.Collections.Generic.List`1<Sims3.UI.ObjectPicker/TabInfo>&,System.Collections.Generic.List`1<Sims3.UI.ObjectPicker/HeaderInfo>&,System.Int32&)",
		&[Integer(256)],
	),
	scaling_of(
		"System.Void Sims3.Store.Objects.SpellBook/CastSpell/Definition::PopulatePieMenuPicker(Sims3.Gameplay.Interactions.InteractionInstanceParameters&,System.Collections.Generic.List`1<Sims3.UI.ObjectPicker/TabInfo>&,System.Collections.Generic.List`1<Sims3.UI.ObjectPicker/HeaderInfo>&,System.Int32&)",
		&[Integer(230)],
	),
	scaling_of(
		"System.Void Sims3.Store.Objects.Tablet::PopulateAudioPrograms(Sims3.Gameplay.Actors.Sim,Sims3.Gameplay.Interactions.InteractionInstanceParameters&,System.Collections.Generic.List`1<Sims3.UI.ObjectPicker/TabInfo>&,System.Collections.Generic.List`1<Sims3.UI.ObjectPicker/HeaderInfo>&,System.Int32&)",
		&[Integer(250)],
	),
	scaling_of(
		"System.Void Sims3.Store.Objects.Tablet/ChooseBookOnTablet/Definition::PopulatePieMenuPicker(Sims3.Gameplay.Interactions.InteractionInstanceParameters&,System.Collections.Generic.List`1<Sims3.UI.ObjectPicker/TabInfo>&,System.Collections.Generic.List`1<Sims3.UI.ObjectPicker/HeaderInfo>&,System.Int32&)",
		&[Integer(250)],
	),
	scaling_of(
		"System.Void Sims3.Store.Objects.TreeOfProsperity::PopulateImbueTypes(Sims3.Gameplay.Interactions.InteractionInstanceParameters&,System.Collections.Generic.List`1<Sims3.UI.ObjectPicker/TabInfo>&,System.Collections.Generic.List`1<Sims3.UI.ObjectPicker/HeaderInfo>&,System.Int32&)",
		&[Integer(250)],
	),
	scaling_of(
		"System.Void Sims3.Store.Objects.VoodooDoll/Bind/Definition::PopulatePieMenuPicker(Sims3.Gameplay.Interactions.InteractionInstanceParameters&,System.Collections.Generic.List`1<Sims3.UI.ObjectPicker/TabInfo>&,System.Collections.Generic.List`1<Sims3.UI.ObjectPicker/HeaderInfo>&,System.Int32&)",
		&[Integer(230)],
	),
];

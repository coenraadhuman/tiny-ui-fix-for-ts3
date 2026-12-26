// SPDX-License-Identifier: BSL-1.0
// Stands in for a mod of NRaas. Compiled with `mcs -optimize+ -target:library -out:NRaasPortraitPanel.dll PortraitPanel.cs`.
namespace NRaas
{
	public class VersionStamp {}
}

namespace NRaas.CommonSpace.Dialogs
{
	public class ObjectPickerDialogEx
	{
		public float height;

		public void ResizeWindow (bool center) {this.height = this.height * 20f + 50f;}
	}
}

namespace NRaas.PortraitPanelSpace.Dialogs
{
	public class SkewerEx
	{
		public float x;

		public void PopulateSkewers (bool force) {this.x = this.x * 60f + 118f;}
	}
}

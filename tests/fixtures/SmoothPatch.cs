// SPDX-License-Identifier: BSL-1.0
// Stands in for LazyDuchess's Smooth Patch. Compiled with `mcs -optimize+ -target:library -r:Interface.dll -out:LazyDuchess.SmoothPatch.dll SmoothPatch.cs`.
using Sims3.UI;

namespace LazyDuchess.SmoothPatch
{
	public class ClothingPerformance
	{
		public static double position;

		public static void ItemGrid_Tick (WindowBase sender, UIEventArgs eventArgs) {position = position / 135.0;}
	}
}

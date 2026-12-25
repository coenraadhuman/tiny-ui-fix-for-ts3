// SPDX-License-Identifier: BSL-1.0
// Compiled to ScalingLibrary.dll, which stands in for an assembly that patched ones refer to.

namespace Library
{
	public struct Point
	{
		public float x;
		public float y;
		public string name;
	}

	public struct Box
	{
		public Point origin;
		public ushort width;
	}

	public class Defaults
	{
		public static Point Offset;
		public static float Margin = 4;
	}
}

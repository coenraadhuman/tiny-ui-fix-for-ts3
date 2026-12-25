// SPDX-License-Identifier: BSL-1.0
// Compiled to Scaling.dll, whose methods are patched by the tests of the scaling engine.

using Library;

namespace Game
{
	public class Panel : Defaults
	{
		public static float kHeight = 10;
		public static Point kPosition;
		public static float[] kWidths = {1, 2};
		public static double kRate = 2;
		private Box box;
		private uint count = 3;
		private float[] sizes = {1, 2};

		public float Constants (float a) {return a * 5f + 7f * a - 5f;}
		public double Doubles (double a) {return a * 5d;}
		public int Integers (int a) {return a * 100 + 3;}
		public uint Unsigned (uint a) {return a / 100u;}
		public float Alternating (float a) {return a * 2f + 8f - a * 2f + a / 2f;}
		public float Height () {return kHeight;}
		public float Inherited () {return Margin;}
		public double Rate () {return kRate;}
		public Point WholePosition () {return kPosition;}
		public float PartOfPosition () {return kPosition.x + kPosition.y;}
		public float OtherAssembly () {return Defaults.Offset.x;}
		public Box WholeBox () {return box;}
		public float PartOfBox () {return box.origin.x;}
		public uint Count () {return count;}
		public float Width (int index) {return kWidths[index];}
		public float Size (int index) {return sizes[index];}
		public float ConditionalWidth (bool first) {return kWidths[first ? 0 : 1];}
	}
}

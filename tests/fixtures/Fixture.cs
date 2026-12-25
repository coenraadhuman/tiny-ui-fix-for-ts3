// SPDX-License-Identifier: BSL-1.0
// Compiled to Fixture.dll, which covers the parts of .NET metadata and IL that game assemblies use.

using System;
using System.Collections.Generic;

[assembly: System.Reflection.AssemblyVersion("1.2.3.4")]

namespace Fixture
{
	public delegate float Getter ();

	public interface IShape
	{
		float Area {get;}
	}

	[Serializable]
	public class Shape : IShape
	{
		public const int Sides = 4;
		public static readonly int[] Table = {1, 2, 3, 4, 5, 6, 7, 8, 9, 10};
		public static Getter getScale = () => 1.5f;

		public event EventHandler Changed;

		private float width;

		public Shape (float width)
		{
			this.width = width;
		}

		public virtual float Area
		{
			get {return width * width * getScale();}
			set {width = value; Changed?.Invoke(this, EventArgs.Empty);}
		}

		public struct Nested<T> where T : class
		{
			public T value;
			public Dictionary<string, List<T>> map;

			public U Convert<U> (Func<T, U> convert) {return convert(value);}
		}
	}

	public static class Flow
	{
		public static string Name (int value)
		{
			switch (value)
			{
				case 0: return "zero";
				case 1: return "one";
				case 2: return "two";
				case 3: return "thr\u00e9e";
				default: return value.ToString();
			}
		}

		public static int Guarded (int a, int b)
		{
			int result = 0;

			try
			{
				try {result = a / b;}
				catch (DivideByZeroException) {result = -1;}
				catch (Exception e) when (e.Message.Length > 3) {result = -2;}
			}
			finally
			{
				result += 100;
			}

			return result;
		}

		public static long Loop (int count)
		{
			long total = 0;

			for (int i = 0; i < count; ++i)
			{
				total += i * 3L;
				if (total > 1000000000000L) {break;}
			}

			return total;
		}

		public static unsafe double Mixed (ref int x, out double y, int[,] grid, params object[] rest)
		{
			y = 2.25;
			fixed (int* p = &x) {*p += grid[0, 1];}
			return x * y + rest.Length;
		}
	}
}

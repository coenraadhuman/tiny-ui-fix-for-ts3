// SPDX-License-Identifier: BSL-1.0
// Stands in for the game's UI.dll. Compiled with `mcs -optimize+ -target:library Interface.cs`.
using System;
using System.Collections.Generic;

namespace Sims3.UI
{
	public class UIEventArgs {}

	public delegate void UIEventHandler<ArgsType> (WindowBase sender, ArgsType eventArgs) where ArgsType : UIEventArgs;

	public class WindowBase
	{
		private uint handle;

		public WindowBase (uint handle) {this.handle = handle;}

		internal uint WinHandle {get {return this.handle;}}

		public event UIEventHandler<UIEventArgs> Detach;

		public void RaiseDetach () {this.Detach(this, null);}
	}

	public class NativeUIManager
	{
		public int calls;

		public void RegisterEvent (uint window, uint eventType) {++this.calls;}
		public void DeRegisterEvent (uint window, uint eventType) {++this.calls;}
		public void DeRegisterAllEvents (uint window) {++this.calls;}
	}

	public static class UIManager
	{
		public static NativeUIManager gUIMgr = new NativeUIManager();
		public static Dictionary<uint, Dictionary<uint, object>> mEventRegistry = new Dictionary<uint, Dictionary<uint, object>>();
		private static Dictionary<uint, WindowBase> mControlInstanceCache = new Dictionary<uint, WindowBase>();

		public static void RegisterEvent<ArgsType> (WindowBase window, uint eventType, UIEventHandler<ArgsType> callback) where ArgsType : UIEventArgs
		{
			Dictionary<uint, object> events;

			if (mEventRegistry.TryGetValue(window.WinHandle, out events))
			{
				events[eventType] = callback;
				gUIMgr.RegisterEvent(window.WinHandle, eventType);
				return;
			}

			events = new Dictionary<uint, object>();
			events[eventType] = callback;
			mEventRegistry.Add(window.WinHandle, events);
			gUIMgr.RegisterEvent(window.WinHandle, eventType);
		}

		public static void DeRegisterEvent<ArgsType> (WindowBase window, uint eventType, UIEventHandler<ArgsType> callback) where ArgsType : UIEventArgs
		{
			Dictionary<uint, object> events;

			if (!mEventRegistry.TryGetValue(window.WinHandle, out events)) {return;}

			events.Remove(eventType);
			gUIMgr.DeRegisterEvent(window.WinHandle, eventType);

			if (events.Count == 0) {mEventRegistry.Remove(window.WinHandle);}
		}

		public static void DeRegisterAllEvents (WindowBase window)
		{
			if (mEventRegistry.ContainsKey(window.WinHandle))
			{
				gUIMgr.DeRegisterAllEvents(window.WinHandle);
				mEventRegistry.Remove(window.WinHandle);
			}
		}

		private static void OnWinDetach (WindowBase sender, UIEventArgs eventArgs) {mControlInstanceCache.Remove(sender.WinHandle);}

		public static WindowBase RetrieveWindowInstance (uint winHandle, Type type)
		{
			WindowBase window = null;

			if (!mControlInstanceCache.TryGetValue(winHandle, out window) && type != null)
			{
				window = new WindowBase(winHandle);
				mControlInstanceCache.Add(winHandle, window);
				window.Detach += new UIEventHandler<UIEventArgs>(OnWinDetach);
			}

			return window;
		}
	}
}

namespace Sims3.UI.GameEntry
{
	public class MainMenu
	{
		public int steps;

		public virtual void Init ()
		{
			if (this.steps > 0) {return;}

			try {++this.steps;}
			finally {++this.steps;}
		}
	}
}

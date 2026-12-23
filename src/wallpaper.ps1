$ErrorActionPreference = 'Stop'
Add-Type -TypeDefinition @'
using System;
using System.Collections.Generic;
using System.Runtime.InteropServices;

public static class Desktop {
    [StructLayout(LayoutKind.Sequential)]
    struct Rect { public int Left, Top, Right, Bottom; }

    [ComImport, Guid("B92B56A9-8B55-4E14-9A89-0199BBB6F93B"), InterfaceType(ComInterfaceType.InterfaceIsIUnknown)]
    interface IDesktopWallpaper {
        void SetWallpaper([MarshalAs(UnmanagedType.LPWStr)] string monitor, [MarshalAs(UnmanagedType.LPWStr)] string path);
        [return: MarshalAs(UnmanagedType.LPWStr)] string GetWallpaper([MarshalAs(UnmanagedType.LPWStr)] string monitor);
        [return: MarshalAs(UnmanagedType.LPWStr)] string GetMonitorDevicePathAt(uint index);
        uint GetMonitorDevicePathCount();
        Rect GetMonitorRECT([MarshalAs(UnmanagedType.LPWStr)] string monitor);
        void SetBackgroundColor(uint color);
        uint GetBackgroundColor();
        void SetPosition(int position);
    }

    static IDesktopWallpaper Open() {
        return (IDesktopWallpaper)Activator.CreateInstance(
            Type.GetTypeFromCLSID(new Guid("C2CF3110-460E-4fc1-B9D0-8A1C0C9CC4BD")));
    }

    // Detached monitors stay listed but have no rectangle.
    static List<KeyValuePair<string, Rect>> Attached(IDesktopWallpaper desktop) {
        var list = new List<KeyValuePair<string, Rect>>();
        for (uint i = 0; i < desktop.GetMonitorDevicePathCount(); i++) {
            var id = desktop.GetMonitorDevicePathAt(i);
            try { list.Add(new KeyValuePair<string, Rect>(id, desktop.GetMonitorRECT(id))); }
            catch (COMException) { }
        }
        return list;
    }

    public static string[] Sizes() {
        return Attached(Open()).ConvertAll(
            m => (m.Value.Right - m.Value.Left) + "x" + (m.Value.Bottom - m.Value.Top)).ToArray();
    }

    public static void Set(string[] images) {
        var desktop = Open();
        desktop.SetPosition(4);
        var monitors = Attached(desktop);
        for (int i = 0; i < monitors.Count; i++) {
            desktop.SetWallpaper(monitors[i].Key, images[i % images.Length]);
        }
    }
}
'@
if ($env:OXYWALL_IMAGES) {
    [Desktop]::Set($env:OXYWALL_IMAGES.Split('|'))
} else {
    [Desktop]::Sizes()
}

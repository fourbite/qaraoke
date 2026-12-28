// The keys, the display and the pictures for try-setup.ps1.
using System;
using System.Collections.Generic;
using System.ComponentModel;
using System.Drawing;
using System.Linq;
using System.Runtime.InteropServices;
using System.Threading;

public static class Desktop
{
    [StructLayout(LayoutKind.Sequential)]
    struct Rect { public int Left, Top, Right, Bottom; }

    // As on a system with 64 bits, with room for the input of a mouse.
    [StructLayout(LayoutKind.Explicit, Size = 40)]
    struct KeyInput
    {
        [FieldOffset(0)] public int Type;
        [FieldOffset(10)] public ushort Scan;
        [FieldOffset(12)] public int Flags;
    }

    [StructLayout(LayoutKind.Sequential, CharSet = CharSet.Unicode)]
    struct Mode
    {
        [MarshalAs(UnmanagedType.ByValTStr, SizeConst = 32)] public string Device;
        public short Version, Driver, Size, Extra;
        public int Fields, X, Y, Orientation, FixedOutput;
        public short Color, Duplex, YResolution, TrueType, Collate;
        [MarshalAs(UnmanagedType.ByValTStr, SizeConst = 32)] public string Form;
        public short LogPixels;
        public int Bits, Width, Height, Flags, Frequency;
        [MarshalAs(UnmanagedType.ByValArray, SizeConst = 8)] public int[] Rest;
    }

    [DllImport("user32.dll")] static extern bool SetCursorPos(int x, int y);
    [DllImport("user32.dll")] static extern void mouse_event(int what, int x, int y, int data, IntPtr extra);
    [DllImport("user32.dll")] static extern IntPtr GetForegroundWindow();
    [DllImport("user32.dll")] static extern bool GetWindowRect(IntPtr window, out Rect rect);
    [DllImport("user32.dll")] static extern bool SetProcessDPIAware();
    [DllImport("user32.dll")] static extern int GetSystemMetrics(int which);
    [DllImport("user32.dll", SetLastError = true)] static extern int SendInput(int count, KeyInput[] inputs, int size);
    [DllImport("user32.dll")] static extern int MapVirtualKeyExW(int key, int how, IntPtr layout);
    [DllImport("user32.dll")] static extern short VkKeyScanExW(ushort letter, IntPtr layout);
    [DllImport("user32.dll", CharSet = CharSet.Unicode)] static extern IntPtr LoadKeyboardLayoutW(string name, int flags);
    [DllImport("user32.dll")] static extern IntPtr GetKeyboardLayout(int thread);
    [DllImport("user32.dll")] static extern bool PostMessageW(IntPtr window, int message, IntPtr w, IntPtr l);
    [DllImport("user32.dll", CharSet = CharSet.Unicode)] static extern bool EnumDisplaySettingsW(string device, int index, ref Mode mode);
    [DllImport("user32.dll", CharSet = CharSet.Unicode)] static extern int ChangeDisplaySettingsW(ref Mode mode, int flags);
    // What the sound settings of Windows use to turn a device off and on. It has no documentation.
    [ComImport, Guid("870af99c-171d-4f9e-af0d-e63df40c2bc9")]
    class PolicyConfig { }

    [ComImport, Guid("f8679f50-850a-41cf-9c72-430f290290c8"), InterfaceType(ComInterfaceType.InterfaceIsIUnknown)]
    interface IPolicyConfig
    {
        void A(); void B(); void C(); void D(); void E(); void F(); void G(); void H(); void I(); void J(); void K();
        [PreserveSig] int SetEndpointVisibility([MarshalAs(UnmanagedType.LPWStr)] string device, int isVisible);
    }

    [DllImport("ntdll.dll")] static extern int NtSuspendProcess(IntPtr process);
    [DllImport("ntdll.dll")] static extern int NtResumeProcess(IntPtr process);

    const int Up = 2, ByScanCode = 8, Extended = 1;
    static IntPtr layout = GetKeyboardLayout(0);

    static Desktop() { SetProcessDPIAware(); }

    public static bool IsInFront(IntPtr window) { return GetForegroundWindow() == window; }

    /// Windows does not let a program bring a window to the front, but a click on its title does.
    public static bool BringToFront(IntPtr window)
    {
        Rect rect;
        GetWindowRect(window, out rect);
        SetCursorPos((rect.Left + rect.Right) / 2, Math.Max(rect.Top, 0) + 12);
        mouse_event(2, 0, 0, 0, IntPtr.Zero);
        mouse_event(4, 0, 0, 0, IntPtr.Zero);
        Thread.Sleep(200);
        return IsInFront(window);
    }

    static void Send(int key, bool up)
    {
        // The keys from Page Up to Delete share their numbers with the ones of the number pad.
        int flags = ByScanCode | (up ? Up : 0) | (key >= 0x21 && key <= 0x2E ? Extended : 0);
        var input = new KeyInput { Type = 1, Scan = (ushort)MapVirtualKeyExW(key, 0, layout), Flags = flags };
        if (SendInput(1, new[] { input }, Marshal.SizeOf<KeyInput>()) != 1) throw new Win32Exception();
        Thread.Sleep(15);
    }

    public static void Press(ConsoleKey key, bool ctrl, bool shift)
    {
        if (ctrl) Send(0x11, false);
        if (shift) Send(0x10, false);
        Send((int)key, false);
        Send((int)key, true);
        if (shift) Send(0x10, true);
        if (ctrl) Send(0x11, true);
    }

    /// Presses the keys that these letters are on, in the layout that is in use.
    public static void Type(string text)
    {
        foreach (char letter in text)
        {
            int key = VkKeyScanExW(letter, layout);
            if (key == -1) throw new ArgumentException("no key for " + letter);
            Press((ConsoleKey)(key & 0xFF), false, (key & 0x100) != 0);
        }
    }

    public static void UseLayout(IntPtr window, string name)
    {
        layout = LoadKeyboardLayoutW(name, 1);
        PostMessageW(window, 0x50, IntPtr.Zero, layout);
    }

    public static Bitmap Picture(IntPtr window)
    {
        var rect = new Rect { Right = GetSystemMetrics(0), Bottom = GetSystemMetrics(1) };
        if (window != IntPtr.Zero) GetWindowRect(window, out rect);
        var picture = new Bitmap(rect.Right - rect.Left, rect.Bottom - rect.Top);
        using (var graphics = Graphics.FromImage(picture))
            graphics.CopyFromScreen(rect.Left, rect.Top, 0, 0, picture.Size);
        return picture;
    }

    /// The colours of points all over the picture.
    public static int[] Sample(Bitmap picture)
    {
        var colours = new List<int>();
        for (int y = 2; y < picture.Height; y += 5)
            for (int x = 2; x < picture.Width; x += 5)
                colours.Add(picture.GetPixel(x, y).ToArgb() & 0xFFFFFF);
        return colours.ToArray();
    }

    public static bool FillsDisplay(IntPtr window)
    {
        Rect rect;
        GetWindowRect(window, out rect);
        return rect.Left == 0 && rect.Top == 0 && rect.Right == GetSystemMetrics(0) && rect.Bottom == GetSystemMetrics(1);
    }

    static IEnumerable<Mode> Modes()
    {
        var mode = new Mode { Size = (short)Marshal.SizeOf<Mode>() };
        for (int i = 0; EnumDisplaySettingsW(null, i, ref mode); i++) yield return mode;
    }

    /// From the smallest to the largest.
    public static string[] Sizes()
    {
        return Modes().OrderBy(m => m.Width * m.Height).Select(m => m.Width + "x" + m.Height).Distinct().ToArray();
    }

    public static void SetSize(string size)
    {
        var mode = Modes().Last(m => m.Width + "x" + m.Height == size);
        int answer = ChangeDisplaySettingsW(ref mode, 0);
        if (answer != 0) throw new InvalidOperationException("the display does not take " + size + ": " + answer);
    }

    public static void TurnSpeaker(string device, bool on)
    {
        int answer = ((IPolicyConfig)new PolicyConfig()).SetEndpointVisibility(device, on ? 1 : 0);
        Marshal.ThrowExceptionForHR(answer);
    }

    public static void Suspend(IntPtr process, bool stop)
    {
        int answer = stop ? NtSuspendProcess(process) : NtResumeProcess(process);
        if (answer != 0) throw new InvalidOperationException("the app cannot be stopped: " + answer);
    }
}

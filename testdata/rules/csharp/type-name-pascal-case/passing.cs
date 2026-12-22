public class Widget : pb::IMessage
{
    pbr::MessageDescriptor pb::IMessage.Descriptor { get { return null; } }

    public void Run()
    {
    }
}

public class Helpers
{
    private static string _q(string v) => v;

    public async Task Can_do_ígnored()
    {
    }

    public void Éxito()
    {
    }
}

public static class Native
{
    [DllImport("libc")]
    private static extern uint getuid();

    [DllImport("libc", EntryPoint = "getpid")]
    internal static extern int getpid();

    public static extern void sync();
}

internal static partial class Imports
{
    [LibraryImport("libc")]
    internal static partial int getpid();

    [LibraryImportAttribute("libc")]
    internal static partial int getppid();

    [System.Runtime.InteropServices.LibraryImport("libc")]
    internal static partial int getuid();

    [SuppressGCTransition, LibraryImport("libc", EntryPoint = "getgid")]
    internal static partial int getgid();

    [global::System.Runtime.InteropServices.LibraryImportAttribute("libc")]
    [return: MarshalAs(UnmanagedType.I4)]
    internal static partial int geteuid();
}

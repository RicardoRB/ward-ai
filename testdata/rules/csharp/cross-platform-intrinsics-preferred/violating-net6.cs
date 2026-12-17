using System.Runtime.Intrinsics;
using System.Runtime.Intrinsics.X86;

// The vector operators exist from .NET 7, so a project that targets .NET 6 keeps the calls.
public static class Lanes
{
    public static Vector128<byte> Sum(Vector128<byte> x, Vector128<byte> y) => Sse2.Add(x, y);
}

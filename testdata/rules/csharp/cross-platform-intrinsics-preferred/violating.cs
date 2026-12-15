using System.Runtime.Intrinsics;
using System.Runtime.Intrinsics.Arm;
using System.Runtime.Intrinsics.X86;

public static class Lanes
{
    public static Vector128<byte> Sum(Vector128<byte> x, Vector128<byte> y) => Sse2.Add(x, y);

    public static Vector128<int> Difference(Vector128<int> x, Vector128<int> y) => Sse2.Subtract(x, y);

    public static Vector128<double> Quotient(Vector128<double> x, Vector128<double> y) => Sse2.Divide(x, y);

    public static Vector128<ulong> Mask(Vector128<ulong> x, Vector128<ulong> y) => Sse2.And(x, y);

    public static Vector128<float> Either(Vector128<float> x, Vector128<float> y) => Sse.Or(x, y);

    public static Vector128<short> Toggle(Vector128<short> x, Vector128<short> y) => AdvSimd.Xor(x, y);

    public static Vector128<byte> Neon(Vector128<byte> x, Vector128<byte> y) => AdvSimd.Add(x, y);
}

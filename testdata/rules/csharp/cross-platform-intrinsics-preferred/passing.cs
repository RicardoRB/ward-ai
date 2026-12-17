using System.Runtime.Intrinsics;
using System.Runtime.Intrinsics.X86;

public static class Lanes
{
    public static Vector128<byte> Operator(Vector128<byte> x, Vector128<byte> y) => x + y;

    public static Vector128<byte> Shared(Vector128<byte> x, Vector128<byte> y) => Vector128.Add(x, y);

    // The operation has no operator that means the same.
    public static Vector128<byte> Saturated(Vector128<byte> x, Vector128<byte> y) => Sse2.AddSaturate(x, y);

    public static Vector128<float> AddedLow(Vector128<float> x, Vector128<float> y) => Sse.AddScalar(x, y);

    public static Vector128<float> NotAndEither(Vector128<float> x, Vector128<float> y) => Sse.AndNot(x, y);

    public static Vector128<ulong> Product(Vector128<uint> x, Vector128<uint> y) => Sse2.Multiply(x, y);

    // Arguments that are not vectors.
    public static int Own(int x, int y) => Calculator.Add(x, y);
}

public static class Calculator
{
    public static int Add(int x, int y) => x + y;
}

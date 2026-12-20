using System;

[assembly: System.Reflection.AssemblyMetadata("build", "7")]
[assembly: Timeout(5000)]

[Obsolete("old", 5)]
class Passing
{
    const int Limit = 42;
    const double Pi = 3.14159;
    static readonly int[] Sizes = { 4, 5, 6 };
    readonly TimeSpan timeout = TimeSpan.FromSeconds(30);
    static readonly TimeSpan Window = TimeSpan.FromMinutes(5 * 60);

    enum Level
    {
        Low = 10,
        High = 20,
    }

    [Range(1, 100)]
    public int Percent { get; set; }

    int Next(int a, int step = 25)
    {
        const int Local = 77;
        var zero = 0;
        var one = 1L;
        var two = 2.0;
        var minusOne = -1;
        var floats = 0.0f + 1.0 + 2f + 1m;
        var hex = 0x0 + 0x1 + 0b10 + 0b1 + 1u + 2UL;
        var text = "42 and 1337 are not numbers here";
        // the limit is 1337
        return a + 1 - 0 * 2 + minusOne + Local + Limit;
    }

    public override int GetHashCode()
    {
        return 17 * 31 + 23;
    }
}

[TestClass]
class PassingTests
{
    void Helper()
    {
        var expected = 4096;
    }
}

class Facts
{
    [Fact]
    void Adds()
    {
        var total = 7 + 8;
    }

    [Theory]
    [InlineData(3, 4)]
    void Sums(int a, int b)
    {
        var answer = a + b + 99;
    }
}

class XunitStyleTests
{
    static int Helper() => 4096;

    public static System.Collections.Generic.IEnumerable<object[]> Data()
    {
        yield return new object[] { 99 };
    }

    [Fact]
    void Runs()
    {
        var ok = Helper() > 65;
    }
}

class AddColumn : Migration
{
    void Up(Builder builder)
    {
        builder.Column(maxLength: 256, incrementBy: 10);
    }
}

[DbContext(typeof(Context))]
partial class SnapshotHolder
{
    void Build(Builder builder)
    {
        builder.Property(maxLength: 128);
    }
}

class ShopModelSnapshot : ModelSnapshot
{
    void Build(Builder builder)
    {
        builder.HasAnnotation("ProductVersion", 8).HasMaxLength(512);
    }
}

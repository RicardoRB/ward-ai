public class Writer
{
    public void Write(int intValue)
    {
    }

    public string GetLong() => "";

    public int shortCount;

    public void Add(string stringKey)
    {
    }
}

public interface IWriter
{
    void Write(int intValue);
}

public class Conversions
{
    public long ToLong() => 0;

    public float AsFloat() => 0;

    public void Add(int GetInt64Value)
    {
    }

    public void Set(long longValue)
    {
    }

    public void Put(float @float)
    {
    }
}

public class Members
{
    public ushort UShort = ushort.MaxValue;

    public int FloatFormatHandling { get; set; }

    public float? NullableFloat { get; set; }
}

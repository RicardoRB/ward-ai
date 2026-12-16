using System.Runtime.Serialization.Formatters.Binary;

namespace Shop;

public class UnsafeLoader
{
    public object? Read(Stream input)
    {
        return new BinaryFormatter().Deserialize(input);
    }
}

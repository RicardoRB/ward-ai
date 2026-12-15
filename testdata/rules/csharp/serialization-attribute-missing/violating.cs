using System.Runtime.Serialization;

namespace Shop;

public class Token : ISerializable
{
    public void GetObjectData(SerializationInfo info, StreamingContext context)
    {
    }
}

public struct Point : System.Runtime.Serialization.ISerializable
{
    public void GetObjectData(SerializationInfo info, StreamingContext context)
    {
    }
}

[System.Obsolete]
public class Old : ISerializable
{
    public void GetObjectData(SerializationInfo info, StreamingContext context)
    {
    }
}

using System;
using System.Runtime.Serialization;

namespace Shop;

[Serializable]
public class Marked : ISerializable
{
    public void GetObjectData(SerializationInfo info, StreamingContext context)
    {
    }
}

[System.SerializableAttribute]
public class Spelled : ISerializable
{
    public void GetObjectData(SerializationInfo info, StreamingContext context)
    {
    }
}

internal class Hidden : ISerializable
{
    public void GetObjectData(SerializationInfo info, StreamingContext context)
    {
    }
}

public class Derived : Marked, ISerializable
{
}

public class Plain
{
}

public class Outer
{
    [Serializable]
    public class Nested : ISerializable
    {
        public void GetObjectData(SerializationInfo info, StreamingContext context)
        {
        }
    }
}

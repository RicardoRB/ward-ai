using System;
using System.Collections.Generic;

[Serializable]
public class Node
{
    [NonSerialized]
    public Node Parent;
    public static Node Root;
    public Leaf Leaf;
    public string Name;
    public Unknown.Thing Other;
}

[Serializable]
public class Leaf
{
    public int Value;
}

public class NotSerialized
{
    public NotSerialized Next;
}

[Serializable]
public class Computed
{
    public Computed Self => this;
}

[Serializable]
public class WritesItself : System.Runtime.Serialization.ISerializable
{
    public WritesItself Parent;

    public void GetObjectData(System.Runtime.Serialization.SerializationInfo info, System.Runtime.Serialization.StreamingContext context) { }
}

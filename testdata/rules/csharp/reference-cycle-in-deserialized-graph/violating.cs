using System;
using System.Collections.Generic;

[Serializable]
public class Node
{
    public Node Parent;
    public List<Node> Children { get; set; }
    public Node[] Siblings;
}

[Serializable]
public struct Holder
{
    public Dictionary<string, Holder[]> Index;
}

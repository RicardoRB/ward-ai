public class Node
{
    public Node Next;

    public void Link(Node a, Node b)
    {
        var old = a;
        a = b;
        old.Next = a;
    }

    public void Chain(Node a, Node b, Node c)
    {
        a.Next = b.Next = c;
    }

    public void Other(Node a, Node b)
    {
        a.Next = b;
        a = b;
    }
}

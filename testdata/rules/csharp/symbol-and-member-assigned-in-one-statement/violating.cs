public class Node
{
    public Node Next;

    public void Link(Node a, Node b)
    {
        a.Next = a = b;
    }

    public void LinkThis(Node cursor, Node other)
    {
        cursor.Next = cursor = other;
    }
}

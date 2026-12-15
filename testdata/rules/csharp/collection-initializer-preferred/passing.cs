using System.Collections.Generic;

class Plain
{
    public void Add(int value) { }
}

class Lists
{
    void Run(int other)
    {
        var plain = new Plain();
        plain.Add(1);

        var queue = new Queue<int>();
        queue.Enqueue(1);

        var initialized = new List<int> { 1 };
        initialized.Add(2);

        var apart = new List<int>();
        other++;
        apart.Add(1);

        var self = new List<int>();
        self.Add(self.Count);

        var first = new List<int>();
        var second = new List<int>();
        first.Add(1);
        second.Add(2);

        var empty = new List<int>();

        var wrong = new List<int>();
        wrong.AddRange(new[] { 1 });

        var linked = new LinkedList<int>();
        linked.AddLast(1);

        var unknown = new Missing<int>();
        unknown.Add(1);
    }
}

using System;
using System.Collections.Generic;

namespace Shop.Orders;

public class Processor
{
    // Four levels are within the limit.
    public void Four(bool a, bool b, IEnumerable<int> xs, IDisposable o)
    {
        if (a)
        {
            foreach (var x in xs)
            {
                while (b)
                {
                    try
                    {
                        Console.WriteLine(x);
                    }
                    finally
                    {
                        o.Dispose();
                    }
                }
            }
        }
    }

    // An else-if chain stays on the level of its first if, however long it is.
    public int Chain(int kind)
    {
        if (kind == 1)
        {
            return 1;
        }
        else if (kind == 2)
        {
            return 2;
        }
        else if (kind == 3)
        {
            return 3;
        }
        else if (kind == 4)
        {
            return 4;
        }
        else if (kind == 5)
        {
            return 5;
        }
        else if (kind == 6)
        {
            return 6;
        }
        else
        {
            return 0;
        }
    }

    // A chain on the fourth level adds no fifth.
    public int ChainOnFourth(int kind)
    {
        for (var i = 0; i < 3; i++)
        {
            while (kind > 0)
            {
                switch (kind)
                {
                    case 1:
                        if (kind == 1)
                        {
                            return 1;
                        }
                        else if (kind == 2)
                        {
                            return 2;
                        }
                        else if (kind == 3)
                        {
                            return 3;
                        }

                        break;
                }
            }
        }

        return 0;
    }

    // A lambda and a local function count their own levels from zero.
    public void Resets(bool a)
    {
        if (a)
        {
            while (a)
            {
                foreach (var x in new[] { 1 })
                {
                    Action act = () =>
                    {
                        if (a)
                        {
                            if (a)
                            {
                                if (a)
                                {
                                    Console.WriteLine(x);
                                }
                            }
                        }
                    };
                    act();
                }
            }
        }

        void Local()
        {
            if (a)
            {
                for (var i = 0; i < 2; i++)
                {
                    while (a)
                    {
                        try
                        {
                            Console.WriteLine(a);
                        }
                        finally
                        {
                        }
                    }
                }
            }
        }

        Local();
    }

    // A using declaration, a lock, a switch expression and a conditional open no level.
    public int Others(object o, int kind)
    {
        using var stream = new System.IO.MemoryStream();
        if (kind > 0)
        {
            lock (o)
            {
                var name = kind switch { 1 => "one", _ => "other" };
                return name == "one" ? 1 : kind > 2 ? 2 : 3;
            }
        }

        return 0;
    }

    // The words in a string and a comment are not statements.
    public string Words()
    {
        // if (a) { if (b) { if (c) { if (d) { if (e) { } } } } }
        return "if (a) { if (b) { if (c) { if (d) { if (e) { } } } } }";
    }
}

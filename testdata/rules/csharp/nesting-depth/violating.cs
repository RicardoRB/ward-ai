using System;
using System.Collections.Generic;

namespace Shop.Orders;

public class Processor
{
    public void Deep(bool a, bool b, IEnumerable<int> xs, IDisposable o)
    {
        if (a)
        {
            foreach (var x in xs)
            {
                while (b)
                {
                    try
                    {
                        using (o)
                        {
                            for (var i = 0; i < x; i++)
                            {
                                Console.WriteLine(i);
                            }
                        }
                    }
                    catch (Exception)
                    {
                        throw;
                    }
                }
            }
        }
    }

    public int Branches(int kind, bool a)
    {
        if (a)
        {
            if (kind == 1)
            {
                if (kind == 2)
                {
                    if (kind == 3)
                    {
                        if (kind == 4)
                        {
                            return 1;
                        }
                        else if (kind == 5)
                        {
                            return 2;
                        }
                        else
                        {
                            // Inside the else of the fifth level: past the first statement over the limit, so not reported again.
                            do
                            {
                                kind++;
                            }
                            while (kind < 10);
                        }
                    }
                }
            }
        }

        return 0;
    }

    public void InsideSwitch(int kind)
    {
        switch (kind)
        {
            case 1:
                if (kind > 0)
                {
                    foreach (var x in new[] { 1 })
                    {
                        if (x > 0)
                        {
                            switch (x)
                            {
                                case 2:
                                    break;
                            }
                        }
                    }
                }

                break;
        }
    }

    public void Lambda(bool a)
    {
        Action act = () =>
        {
            if (a)
            {
                if (a)
                {
                    if (a)
                    {
                        if (a)
                        {
                            if (a)
                            {
                                Console.WriteLine();
                            }
                        }
                    }
                }
            }
        };
        act();
    }
}

class Fine
{
    void Find(int[][] grid, bool flag)
    {
        for (int x = 0; x < 10; x++)
        {
            if (x > 3)
                goto single;
        }
        single:
        System.Console.WriteLine("one loop only");

        for (int x = 0; x < 10; x++)
        {
            for (int y = 0; y < 10; y++)
            {
                if (x * y > 20)
                    goto shared;
            }
        }
        shared:
        System.Console.WriteLine("also reached from outside");
        if (flag)
            goto shared;

        for (int x = 0; x < 10; x++)
        {
            for (int y = 0; y < 10; y++)
            {
                if (y == 3)
                    goto elsewhere;
            }
        }
        System.Console.WriteLine("label is not next");
        elsewhere:
        return;

        for (int x = 0; x < 10; x++)
        {
            for (int y = 0; y < 10; y++)
            {
                if (y == 3)
                    goto tail;
            }

            tail: System.Console.WriteLine("the label has a statement");
        }

        outer: for (int x = 0; x < 10; x++)
        {
            for (int y = 0; y < 10; y++)
            {
                if (y == 3)
                    continue outer;
            }
        }
    }
}

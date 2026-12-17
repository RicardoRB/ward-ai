class Search
{
    void Find(int[][] grid)
    {
        for (int x = 0; x < 10; x++)
        {
            for (int y = 0; y < 10; y++)
            {
                if (x * y > 20)
                    goto found;
            }
        }
        found:
        System.Console.WriteLine("done");

        foreach (var row in grid)
        {
            foreach (var cell in row)
            {
                if (cell == 5)
                    goto next;
            }

            next: ;
        }

        while (true)
        {
            do
            {
                goto out_of_loops;
            } while (true);
        }
        out_of_loops:
        return;
    }
}

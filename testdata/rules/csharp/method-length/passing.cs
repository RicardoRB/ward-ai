namespace Shop.Orders;

public abstract class Totals
{
    // Exactly 60 lines of code, with blank lines and comments between them.
    public int Sum()
    {
        var total = 0;

        // step 0
        total += 0;
        total += 1;
        total += 2;
        total += 3;
        total += 4;
        total += 5;
        total += 6;

        // step 7
        total += 7;
        total += 8;
        total += 9;
        total += 10;
        total += 11;
        total += 12;
        total += 13;

        // step 14
        total += 14;
        total += 15;
        total += 16;
        total += 17;
        total += 18;
        total += 19;
        total += 20;

        // step 21
        total += 21;
        total += 22;
        total += 23;
        total += 24;
        total += 25;
        total += 26;
        total += 27;

        // step 28
        total += 28;
        total += 29;
        total += 30;
        total += 31;
        total += 32;
        total += 33;
        total += 34;

        // step 35
        total += 35;
        total += 36;
        total += 37;
        total += 38;
        total += 39;
        total += 40;
        total += 41;

        // step 42
        total += 42;
        total += 43;
        total += 44;
        total += 45;
        total += 46;
        total += 47;
        total += 48;

        // step 49
        total += 49;
        total += 50;
        total += 51;
        total += 52;
        total += 53;
        total += 54;
        total += 55;

        // step 56
        total += 56;
        total += 57;
        return total;
    }

    public Totals()
    {
        var total = 0;

        // step 0
        total += 0;
        total += 1;
        total += 2;
        total += 3;
        total += 4;
        total += 5;
        total += 6;

        // step 7
        total += 7;
        total += 8;
        total += 9;
        total += 10;
        total += 11;
        total += 12;
        total += 13;

        // step 14
        total += 14;
        total += 15;
        total += 16;
        total += 17;
        total += 18;
        total += 19;
        total += 20;

        // step 21
        total += 21;
        total += 22;
        total += 23;
        total += 24;
        total += 25;
        total += 26;
        total += 27;

        // step 28
        total += 28;
        total += 29;
        total += 30;
        total += 31;
        total += 32;
        total += 33;
        total += 34;

        // step 35
        total += 35;
        total += 36;
        total += 37;
        total += 38;
        total += 39;
        total += 40;
        total += 41;

        // step 42
        total += 42;
        total += 43;
        total += 44;
        total += 45;
        total += 46;
        total += 47;
        total += 48;

        // step 49
        total += 49;
        total += 50;
        total += 51;
        total += 52;
        total += 53;
        total += 54;
        total += 55;

        // step 56
        total += 56;
        total += 57;
        total += 58;
    }

    public int Value
    {
        get
        {
            var total = 0;

            // step 0
            total += 0;
            total += 1;
            total += 2;
            total += 3;
            total += 4;
            total += 5;
            total += 6;

            // step 7
            total += 7;
            total += 8;
            total += 9;
            total += 10;
            total += 11;
            total += 12;
            total += 13;

            // step 14
            total += 14;
            total += 15;
            total += 16;
            total += 17;
            total += 18;
            total += 19;
            total += 20;

            // step 21
            total += 21;
            total += 22;
            total += 23;
            total += 24;
            total += 25;
            total += 26;
            total += 27;

            // step 28
            total += 28;
            total += 29;
            total += 30;
            total += 31;
            total += 32;
            total += 33;
            total += 34;

            // step 35
            total += 35;
            total += 36;
            total += 37;
            total += 38;
            total += 39;
            total += 40;
            total += 41;

            // step 42
            total += 42;
            total += 43;
            total += 44;
            total += 45;
            total += 46;
            total += 47;
            total += 48;

            // step 49
            total += 49;
            total += 50;
            total += 51;
            total += 52;
            total += 53;
            total += 54;
            total += 55;

            // step 56
            total += 56;
            total += 57;
            return total;
        }
    }

    public int Double(int value) => value * 2;

    public abstract int Missing();

    public int Lambda()
    {
        var text = "if (a) { return; } // not code";
        Func<int, int> twice = x => x * 2;
        return twice(text.Length);
    }
}

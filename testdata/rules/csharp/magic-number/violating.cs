using System;

class Violating
{
    int retries = 3;
    double ratio = 3.14;
    static int[] sizes = { 4, 5 };
    long big = 86400L;

    bool Expired(int age, int[] table)
    {
        if (age > 1337)
        {
            return true;
        }
        var scaled = age * 0x1F + 1_000;
        var weight = 2.5f + table[7];
        var half = -4;
        return scaled > half ? weight > 10.0 : false;
    }

    void Wait(int attempt)
    {
        System.Threading.Thread.Sleep(250);
        var buffer = new byte[256];
        switch (attempt)
        {
            case 9:
                break;
        }
    }

    public override int Length => 12;
}

class LooksLikeATest
{
    void Adds()
    {
        var total = 7 + 8;
    }
}

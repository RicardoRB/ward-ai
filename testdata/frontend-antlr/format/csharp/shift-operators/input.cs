class Shifts
{
    void M(int x, uint y)
    {
        x >>= 1;
        x  >>=  2;
        y >>>= 3;
        x = x >> 4;
        y = y >>> 5;
        x <<= 6;
    }
}

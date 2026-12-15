using System;

delegate int Mapper(int value);

class Handlers
{
    void Run(Func<int, int> accept)
    {
        Func<int, int, int> add = (a, b) => a + b;
        Func<int, int> single = x => x;
        var natural = (int x) => x + 1;
        Func<int> none = () => 1;
        Mapper mapper = (int value) => value;
        Func<int, int> anonymous = delegate (int x) { return x; };
        Action<int> modified = (in int v) => { };
        accept((int x) => x);
        Func<int, int> returning = int (int x) => x;
    }
}

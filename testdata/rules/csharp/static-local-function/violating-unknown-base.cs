class Derived : MissingBase
{
    int Run()
    {
        return Twice(2);

        int Twice(int v) { return v * 2; }
    }
}

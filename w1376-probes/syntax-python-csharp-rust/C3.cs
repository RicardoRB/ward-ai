class C3
{
    static object Read(object value) => value is (string, string)[] pairs ? pairs : value;
}

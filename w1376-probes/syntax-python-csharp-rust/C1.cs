class C1
{
    static int Read(object value)
    {
        if (value is not (string?, string?)[] pairs)
        {
            return 0;
        }
        return pairs.Length;
    }
}

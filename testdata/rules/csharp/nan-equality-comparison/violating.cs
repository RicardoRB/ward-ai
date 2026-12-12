public class Numbers
{
    public bool Check(double value, float other)
    {
        if (value == double.NaN)
        {
            return true;
        }

        if (double.NaN != value)
        {
            return false;
        }

        return other == float.NaN;
    }
}

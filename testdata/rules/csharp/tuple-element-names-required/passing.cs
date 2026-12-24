public class A
{
    public (int First, int Second) M() { return (1, 2); }
    public void N((string Left, string Right) pair) { }
    public void O()
    {
        (int, int) local = (1, 2);
        // (int, int) other;
        var text = "(int, int)";
    }
    public bool P(object value) => value is (string, string)[];
    public object Q(object value) => value is (int, int)[] pairs ? pairs : ((int, int)[])value;
}

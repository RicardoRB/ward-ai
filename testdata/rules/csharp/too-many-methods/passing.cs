namespace Shop.Catalog;

public class Ten
{
    public int M0() => 0;
    public int M1() => 1;
    public int M2() => 2;
    public int M3() => 3;
    public int M4() => 4;
    public int M5() => 5;
    public int M6() => 6;
    public int M7() => 7;
    public int M8() => 8;
    public int M9() => 9;
}

// Fields, properties, events, constructors, operators and an indexer are not methods.
public class Data
{
    public int Field0;
    public int Prop0 { get; set; }
    public int Field1;
    public int Prop1 { get; set; }
    public int Field2;
    public int Prop2 { get; set; }
    public int Field3;
    public int Prop3 { get; set; }
    public int Field4;
    public int Prop4 { get; set; }
    public int Field5;
    public int Prop5 { get; set; }
    public int Field6;
    public int Prop6 { get; set; }
    public int Field7;
    public int Prop7 { get; set; }

    public event System.EventHandler Changed;

    public Data() { }

    public Data(int a) { }

    public static Data operator +(Data a, Data b) => a;

    public int this[int i] => i;

    public int One() => 1;
}

// A nested type counts its own methods, and a local function is not a method.
public class Nest
{
    public int M0() => 0;
    public int M1() => 1;
    public int M2() => 2;
    public int M3() => 3;
    public int M4() => 4;

    public class Inner
    {
        public int N0() => 0;
        public int N1() => 1;
        public int N2() => 2;
        public int N3() => 3;
        public int N4() => 4;
        public int N5() => 5;
        public int N6() => 6;
        public int N7() => 7;
    }

    public int Local()
    {
        int L0() => 0;
        int L1() => 1;
        int L2() => 2;
        int L3() => 3;
        int L4() => 4;
        int L5() => 5;
        int L6() => 6;
        int L7() => 7;
        int L8() => 8;
        int L9() => 9;
        int L10() => 10;
        int L11() => 11;
        System.Func<int> f = () => 1;
        return L0() + f();
    }
}

public interface ISmall
{
    int M0();
    int M1();
    int M2();
    int M3();
    int M4();
    int M5();
    int M6();
    int M7();
    int M8();
    int M9();
}

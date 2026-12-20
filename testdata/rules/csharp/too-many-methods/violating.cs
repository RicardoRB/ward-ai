namespace Shop.Catalog;

public class Wide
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
    public int M10() => 10;
}

public struct Packed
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
    public int M10() => 10;
}

public interface IWide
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
    int M10();
}

public record Entry(int Id)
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
    public int M10() => 10;
}

public class Outer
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
    public int M10() => 10;

    public class Inner
    {
    public int M0() => 0;
    public int M1() => 1;
    public int M2() => 2;
    }
}

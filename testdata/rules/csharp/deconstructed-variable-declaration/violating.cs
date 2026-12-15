class Tuples
{
    void Run()
    {
        (string name, int age) person = ("a", 1);
        System.Console.WriteLine(person.name + person.age);

        var point = (x: 1, y: 2);
        System.Console.WriteLine(point.x);
        System.Console.WriteLine(point.y);
    }
}

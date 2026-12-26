// <copyright file="PriceTests.cs" company="Shop">
//   Copyright Shop.
// </copyright>
// <summary>
//   Tests of the shop prices.
// </summary>

using Xunit;

namespace Shop.Tests;

/// <summary>Tests of the shop prices.</summary>
public class PriceTests
{
    /// <summary>Two items at three each cost six.</summary>
    [Fact]
    public void TotalMultipliesUnitByQuantity()
    {
        Assert.Equal(6m, Price.Total(2m, 3));
    }

    /// <summary>No items cost nothing.</summary>
    [Fact]
    public void TotalOfNoItemsIsZero()
    {
        Assert.Equal(0m, Price.Total(2m, 0));
    }

    /// <summary>A negative quantity is refused.</summary>
    [Fact]
    public void TotalRejectsANegativeQuantity()
    {
        Assert.Throws<ArgumentOutOfRangeException>(static () => Price.Total(2m, -1));
    }
}

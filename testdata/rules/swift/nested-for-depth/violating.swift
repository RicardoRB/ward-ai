func walk(grid: [[[Int]]]) {
    for plane in grid {
        for row in plane {
            for cell in row {
                print(cell)
            }
        }
    }
}

declare const flag: boolean;
declare const maybe: boolean | undefined;
declare const count: number;
// lines 5 and later are checked; lines 1 to 4 share their numbers with the violating file
if (flag) {}
if (!flag) {}
if (maybe === true) {}
if (count === 0) {}

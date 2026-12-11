// list.filter(f).length > 0 in a comment
const text = "list.filter(f).length > 0";
const any = list.some((item) => item.ok);
const many = list.filter((item) => item.ok).length > 1;
const total = list.filter((item) => item.ok).length;
const size = list.length > 0;

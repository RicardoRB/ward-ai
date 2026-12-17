const any = list.filter((item) => item.ok).length > 0;
const some = list.filter((item) => item.ok).length !== 0;
const atLeast = list.filter((item) => item.ok).length >= 1;
const none = list.filter((item) => item.ok).length === 0;

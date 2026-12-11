export function name(user: { profile?: { name: string } }): unknown {
  return user?.profile;
}
// return user && user.profile;
const quoted1032 = "return user && user.profile;";
const templated1032 = `return user && user.profile;`; // ward #1032

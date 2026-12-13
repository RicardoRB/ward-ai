let value: {} = 1;
type Either = string | {};
type Wrapped = Array<{}>;
type Mixed = (string & number) | {};
declare module "./other" {
  type Alias = {};
}
namespace Plain {
  interface Local extends Base {}
}

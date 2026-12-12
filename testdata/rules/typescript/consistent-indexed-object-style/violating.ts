
type Names = { [key: string]: number };
let lookup: { [id: number]: string };
type Cache = {
  [key: string]: unknown;
};
type Other = { [key: string]: number };
type Self = { [key: string]: number } | Self[];

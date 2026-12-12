const config = { a: 1 };
const other = 2;

export { config as renamed };
export { other };
export default config;
// export { config }; export default config;
const text = "export { config }; export default config;";

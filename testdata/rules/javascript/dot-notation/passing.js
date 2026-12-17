const config = {};
config.timeout = 1;
const key = 'a b';
const value = config[key];
const other = config['a-b'];
// config['timeout'] = 1;
const quoted1032 = "config['timeout'] = 1;";
const templated1032 = `config['timeout'] = 1;`; // ward #1032

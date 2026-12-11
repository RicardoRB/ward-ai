import express from 'express';
import helmet from 'helmet';

const app = express();
app.use(helmet());
app.get('/', (req: any, res: any) => res.send('ok'));
// import express from 'express';
const quoted1032 = "import express from 'express';";
const templated1032 = `import express from 'express';`; // ward #1032

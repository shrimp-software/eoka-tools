import fs from 'node:fs';
import { syncBuiltinESMExports } from 'node:module';
import path from 'node:path';

const realNow = Date.now;
Date.now = () => realNow() + Number(process.env.EOKA_INSTALL_CLOCK_AHEAD_MS);

const createReadStream = fs.createReadStream;
fs.createReadStream = (file, ...rest) => {
  fs.appendFileSync(process.env.EOKA_INSTALL_READ_LOG, `${JSON.stringify({ name: path.basename(file), bytes: fs.statSync(file).size })}\n`);
  if (path.basename(file) === process.env.EOKA_INSTALL_TOUCH_ON_READ) fs.utimesSync(file, 1, 1);
  return createReadStream(file, ...rest);
};
syncBuiltinESMExports();

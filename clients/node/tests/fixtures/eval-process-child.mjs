import { once } from 'node:events';
import { launchBrowser } from './eval-support.mjs';

const [mode, url] = process.argv.slice(2);
const browser = await launchBrowser();
const page = await browser.newPage(url);
process.stdin.once('end', () => process.exit(0));
process.stdout.write(`ready ${await page.title()}\n`);
await once(process.stdin, 'data');
if (mode === 'throw') throw new Error('uncaught fixture failure');
await new Promise(() => {});

import type { Page } from "@cbxss/eoka";

declare const page: Page;
const when: Date = await page.evaluate(() => new Date());
export { when };

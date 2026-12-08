import type { Page } from "@cbxss/eoka";

declare const page: Page;
const sum = await page.evaluate((a: number, b: number) => a + b, [2, "3"]);
export { sum };

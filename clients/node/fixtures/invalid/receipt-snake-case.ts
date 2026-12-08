import type { Page } from "@cbxss/eoka";

declare const page: Page;
const receipt = await page.goto("https://example.com/");
const satisfied: boolean = receipt.already_satisfied;
export { satisfied };

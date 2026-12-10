import type { Page } from "@cbxss/eoka";

export async function unverified(page: Page): Promise<void> {
  await page.pressKey("Enter", { timeoutMs: 1000 });
}

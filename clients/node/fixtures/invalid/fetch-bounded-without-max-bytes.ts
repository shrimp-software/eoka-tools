import type { Page } from "@cbxss/eoka";

export async function unbounded(page: Page): Promise<void> {
  await page.fetchBounded("/large", {});
}

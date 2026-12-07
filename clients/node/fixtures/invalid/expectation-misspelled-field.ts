import type { Page } from "@cbxss/eoka";

export async function misspelled(page: Page): Promise<void> {
  await page.click("#submit", { actionOptions: { expect: { kind: "url", valu: "/home" } } });
}

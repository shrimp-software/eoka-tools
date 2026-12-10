import type { Page } from "@cbxss/eoka";

export async function unverified(page: Page): Promise<void> {
  await page.perform({ kind: "type", target: "#q", text: "eoka" }, { timeoutMs: 5000 });
}

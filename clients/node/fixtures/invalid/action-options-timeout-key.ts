import type { Page } from "@cbxss/eoka";

declare const page: Page;
await page.fill("#name", "Ada", { timeout_ms: 2000 });

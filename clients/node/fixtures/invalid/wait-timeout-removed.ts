import type { Page } from "@cbxss/eoka";

declare const page: Page;
await page.waitFor("#ready", { waitTimeoutMs: 1000 });

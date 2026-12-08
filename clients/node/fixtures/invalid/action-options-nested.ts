import type { Page } from "@cbxss/eoka";

declare const page: Page;
await page.click("#name", { actionOptions: { expect: { kind: "document_ready" } } });

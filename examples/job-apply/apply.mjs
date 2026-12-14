import { existsSync, readFileSync, writeFileSync } from "node:fs";
import { resolve } from "node:path";
import { parseArgs } from "node:util";
import { Browser, EokaError, expectChecked, expectHidden } from "@cbxss/eoka";

const { values: flags, positionals } = parseArgs({
  allowPositionals: true,
  options: {
    applicant: { type: "string", default: "applicant.json" },
    submit: { type: "boolean", default: false },
    headed: { type: "boolean", default: false },
  },
});
const [url] = positionals;
if (!url) {
  console.error("usage: node apply.mjs URL [--applicant applicant.json] [--submit] [--headed]");
  process.exit(2);
}

const answers = Object.entries(JSON.parse(readFileSync(flags.applicant, "utf8")));
const answerFor = (control) => {
  const name = control.name.toLowerCase();
  return answers.find(([label]) => name.includes(label.toLowerCase()))?.[1];
};
const isFile = (value) => typeof value === "string" && /\.(pdf|docx?|txt|rtf)$/i.test(value) && existsSync(value);

async function controlsOf(page) {
  const controls = [];
  let cursor;
  do {
    const seen = await page.observe({ maxControls: 100, ...(cursor ? { cursor } : {}) });
    controls.push(...seen.controls);
    cursor = seen.nextCursor;
  } while (cursor);
  return controls;
}

async function answer(page, control, value) {
  if (control.role === "checkbox" && value === true && !control.checked) {
    await page.click(control.target, { expect: expectChecked(control.target) });
  } else if (control.role === "combobox" && control.options) {
    await page.select(control.target, String(value));
  } else if (control.role === "button" && isFile(value)) {
    await page.upload(control.target, resolve(value));
  } else if (control.editable && typeof value === "string") {
    await page.fill(control.target, value);
  } else {
    return false;
  }
  return true;
}

const browser = await Browser.launch({ headless: !flags.headed });
let missing = [];
try {
  const page = await browser.newPage(url);
  const controls = await controlsOf(page);
  for (const control of controls) {
    const value = answerFor(control);
    if (value === undefined) {
      if (control.required) missing.push(control.name);
      continue;
    }
    try {
      if (await answer(page, control, value)) console.log(`  ✓ ${control.name}`);
    } catch (error) {
      if (!(error instanceof EokaError)) throw error;
      console.log(`  ✗ ${control.name}: ${error.message}`);
      if (control.required) missing.push(control.name);
    }
  }
  writeFileSync("application.png", await page.screenshot({ fullPage: true }));
  console.log("Saved application.png");

  if (missing.length) {
    console.log("\nAdd answers for these required fields to", flags.applicant);
    for (const name of missing) console.log(`  - ${name}`);
  } else if (flags.submit) {
    const submit = controls.find((control) => control.role === "button" && /submit|apply/i.test(control.name));
    await page.click(submit.target, { expect: expectHidden(submit.target) });
    console.log("\nSubmitted:", (await page.read({ maxChars: 300 })).text);
  } else {
    console.log("\nEvery required field is filled. Run again with --submit to send it.");
  }
} finally {
  await browser.close();
}
process.exit(missing.length ? 1 : 0);

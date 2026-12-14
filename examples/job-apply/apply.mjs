import { existsSync, readFileSync, writeFileSync } from "node:fs";
import { basename, resolve } from "node:path";
import { parseArgs } from "node:util";
import { Browser, EokaError, expectChecked, expectFocused, expectHidden, expectVisible, text } from "@cbxss/eoka";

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
const words = (text) => ` ${text.toLowerCase().replace(/[^\p{L}\p{N}]+/gu, " ").trim()} `;
const answerFor = (control) => answers.find(([label]) => words(control.name).includes(words(label)))?.[1];
const isFile = (value) => typeof value === "string" && /\.(pdf|docx?|txt|rtf)$/i.test(value) && existsSync(value);

const typed = (control, value) => control.editable && control.role !== "combobox" && typeof value === "string";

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
  } else if (control.role === "combobox") {
    await page.click(control.target, { expect: expectFocused(control.target) });
    const { controls } = await page.observe({ role: "option", name: String(value) });
    const option = controls.find((candidate) => candidate.name.trim() === String(value));
    if (!option) throw new Error(`no "${value}" option`);
    await page.click(option.target, { expect: expectHidden(option.target) });
  } else if (control.editable && typeof value === "string") {
    await page.fill(control.target, value);
  } else {
    return false;
  }
  return true;
}

function markFileInput(key) {
  const fields = "input:not([type=hidden]), textarea, select";
  for (const input of document.querySelectorAll("input[type=file]")) {
    input.removeAttribute("data-upload");
    for (let group = input.parentElement; group && group.querySelectorAll(fields).length === 1; group = group.parentElement) {
      if (group.textContent.toLowerCase().includes(key.toLowerCase())) {
        input.setAttribute("data-upload", "");
        return true;
      }
    }
  }
  return false;
}

async function attach(page, key, path) {
  const shown = expectVisible(text(basename(path)));
  for (let attempt = 0; attempt < 2; attempt += 1) {
    if (!(await page.evaluate(markFileInput, [key]))) {
      if (attempt === 0) return false;
      break;
    }
    try {
      await page.upload("input[data-upload]", path);
    } catch (error) {
      if (!(error instanceof EokaError) || error.code !== "target_stale") throw error;
    }
    try {
      await page.waitUntil(shown, { timeoutMs: 8000 });
      return true;
    } catch (error) {
      if (!(error instanceof EokaError)) throw error;
    }
  }
  try {
    await page.waitUntil(shown, { timeoutMs: 8000 });
    return true;
  } catch (error) {
    if (!(error instanceof EokaError)) throw error;
  }
  throw new Error(`uploaded, but ${basename(path)} never showed on the page`);
}

const browser = await Browser.launch({ headless: !flags.headed });
let missing = [];
try {
  const page = await browser.newPage(url);
  const controls = await controlsOf(page);
  let unticked = 0;
  const filledText = [];
  for (const control of controls) {
    const value = answerFor(control);
    if (isFile(value)) continue;
    if (value === undefined) {
      if (!control.required || control.role === "button") continue;
      if (control.role === "checkbox" || control.role === "radio" || !control.name.trim()) unticked += 1;
      else missing.push(control.name);
      continue;
    }
    try {
      if (!(await answer(page, control, value))) continue;
      if (typed(control, value)) filledText.push(control);
      else console.log(`  ✓ ${control.name}`);
    } catch (error) {
      console.log(`  ✗ ${control.name}: ${error.message}`);
      if (control.required) missing.push(control.name);
    }
  }
  for (const [key, value] of answers.filter(([, value]) => isFile(value))) {
    try {
      if (await attach(page, key, resolve(value))) console.log(`  ✓ ${key}: ${value}`);
      else console.log(`  - no "${key}" upload on this form`);
    } catch (error) {
      console.log(`  ✗ ${key}: ${error.message}`);
      missing.push(key);
    }
  }
  const now = new Map((await controlsOf(page)).map((control) => [control.name, control.value]));
  for (const control of filledText) {
    if (now.get(control.name) === answerFor(control)) {
      console.log(`  ✓ ${control.name}`);
    } else {
      console.log(`  ✗ ${control.name}: the page cleared it after filling; pick one of its suggestions by hand`);
      if (control.required) missing.push(control.name);
    }
  }
  if (unticked) missing.push(`${unticked} required checkboxes, radio buttons or unlabelled fields`);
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

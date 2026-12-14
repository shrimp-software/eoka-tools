# Job application filler (Node)

Opens an application form, matches each field's label to your answers in
`applicant.json`, fills text fields, picks options, ticks boxes and uploads
your resume. It saves a screenshot and stops, so you can check it first;
`--submit` sends it.

```sh
npm install
cp ~/resume.pdf .
node apply.mjs https://job-boards.greenhouse.io/COMPANY/jobs/ID
node apply.mjs https://job-boards.greenhouse.io/COMPANY/jobs/ID --submit
```

```
  ✓ First Name
  ✓ Email
  ✓ Do you require visa sponsorship?
  ...
Saved application.png

Add answers for these required fields to applicant.json
  - Country
  - Why Anthropic?
  ...
```

Each key in `applicant.json` is a word or phrase of a field's label, matched
without case. A value is text to type, an option's visible text, `true` to tick
a box, or the path of a file to upload (found by the label of its field group
and confirmed when the page shows the file name). Required fields without an
answer are listed, and so is a field the page cleared after filling ("✗ ... cleared it"), such as a
location box that only takes one of its suggestions. Nothing is submitted
without `--submit`. `--headed` shows the browser.

The agent reads the form with `observe` and passes each control's `target` to
`fill`, `select` and `click`; every action checks its result before it returns.
Custom dropdowns are opened and their option clicked, never confirmed with
Enter, which can submit a form.

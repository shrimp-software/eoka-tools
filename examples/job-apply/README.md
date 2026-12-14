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
  ✓ First Name *
  ✓ Resume/CV *
  ✓ Are you legally authorized to work in the United States? *
Saved application.png

Add answers for these required fields to applicant.json
  - Will you now or in the future require sponsorship for employment visa status? *
```

Each key in `applicant.json` is part of a field's label, matched without case.
A value is text to type, an option's visible text, `true` to tick a box, or the
path of a file to upload. Required fields without an answer are listed and
nothing is submitted. `--headed` shows the browser.

The agent reads the form with `observe` and passes each control's `target` to
`fill`, `select`, `upload` and `click`; every action checks its result before
it returns.

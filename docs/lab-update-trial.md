# Lessons from a three-slide lab update

The trial used the Sculta-Doc 0.1.0 release build and `@sculta/doc:0.1.0` to make
a 16:9 visual neuroscience deck. The slides covered the train–test split,
illustrative held-out results, and next experiments. The chart and its labels
were authored directly in Typst, and all scores were synthetic.

| Draft | Strict lint | What happened |
| --- | --- | --- |
| First layout | Passed with zero errors and warnings | The setup slide's final note flowed onto a page of its own. The compiler reported four pages for the intended three-slide deck. |
| Three-slide baseline | Passed with zero errors and warnings | Shorter setup copy and tighter spacing brought the note back onto slide 1. |
| Late copy edit | Failed with exit code 3 | After expanding the chart caption and adding a sentence to the interpretation, `OVERFLOW` identified the `interpretation` card on page 2, pointed to the source line, and measured 52.7 pt of overflow. |
| Revised layout | Passed with zero errors and warnings | The interpretation column got wider and both cards grew from 261 pt to 324 pt. The expanded copy fit at the original type size. The PDF contained three pages and the contact sheet was visually checked. |

## What to carry forward

- **Give fixed-height cards descriptive IDs.** The diagnostic went straight to
  the edited card and source line. Widening the text column and increasing the
  card height preserved both the copy and the type size.
- **Check the intended page count.** Compare `metrics.pages` from
  `sculta-doc eval deck.typ --json` against the expected count, even after a
  clean lint result. A paragraph that flows to a new page can be valid Typst
  layout while still breaking the deck. For a deck with a known slide count,
  an optional expected-page assertion would catch this case automatically.
- **Review the rendered deck.** Export a PDF and a PNG contact sheet with
  `--pages grid` for a quick review. In the trial, `pdfinfo` independently
  confirmed three PDF pages, and the contact sheet confirmed that the setup
  note and revised interpretation appeared on their intended slides.

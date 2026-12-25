# Identity

This brief says what the app is, so that every design decision can be checked against it. It
sits above [CONCEPT.md](CONCEPT.md) (motion and effects) and wins where the two disagree.

The app is named **Typhra** (it was runetype until 2026-11-30). The GitHub repository keeps the
old name for now.

> Status: all four screens are agreed and built. Items under "Open decisions" are not settled.
> Mockups: [design/default-theme.html](design/default-theme.html) (Practice, Results) and
> [design/stats-and-settings.html](design/stats-and-settings.html). Everything that was explored
> and set aside is in `design/set-aside/`.

**Scope.** This brief defines the default theme: what someone sees the first time they open the
app. The other themes and the GPU effects stay available. They may be reworked later to sit
better with this look, but they are not part of this redesign. The app keeps its three screens:
Practice, Stats and Settings.

---

## 1. What it is

A typing-practice app that is **minimalist, modern and highly customisable**.

In one line: **an empty page while you type, and a clear picture of your run when you stop.**

## 2. What makes it recognisable

Users can change colours and fonts, so the identity can't depend on them. It comes from three
things that stay the same in every theme:

1. **The clean typing screen.** While you type there are three things on screen: the passage, a
   countdown number, and a thin line along the top edge that grows with elapsed time. Nothing
   else, unless you press Tab to bring up the restart button.
2. **The word chart.** Results show the run as one block for each word: wide is slow, tall is
   fast, and colour marks a mistake. It tells you which words to practise, and "Practise the slow
   words" turns it into the next test.
3. **Big numerals on a ruled grid.** Numbers are set large and heavy in a row divided by thin
   rules. The countdown is the only number on the typing screen.

**Results layout:** the word chart fills the top half, with a dashed line at your average. Under
it, one ruled row holds words a minute (largest), accuracy, consistency and mistakes. The actions
are a row of icons centred below, with the line naming the test under them.

## 3. Visual principles

- **Type and grid do the work.** A strict left-aligned grid, heavy numerals, thin ruled lines. No
  cards or shadows. Every screen sits in one column, at most 1040 points wide and centred in a
  wider window: the passage, the word chart, the countdown, the menu and the shortcut line
  share their left and right edges. The only rounded containers are the mode bar and the choice bands in
  Settings, which share one style.
- **One accent colour, used for meaning.** It marks the caret, the time line, mistakes and the
  headline message. It is never used for decoration. The one other use is the
  current choice in the mode bar and in a Settings band, where it is set on the page colour
  (cut out of the band), never on a tint of the accent.
- **The mode bar is kept from the original app.** One centred row above the passage: the punctuation,
  capitals and numbers toggles, the five modes, then the lengths (with "custom" for a time or
  word count of your own), in a rounded band with the current choices tinted. The band is only as
  wide as what it holds, so a mode with few lengths, or none (zen), leaves no empty end. It stays
  centred, and when the mode changes its width eases to the new one rather than jumping. Actions elsewhere are icons (§3c).
- **One typeface.** The passage, the numerals and every control are in the same font: choosing
  a theme sets it to the one the theme names (Sometype Mono on Navy, open-licensed). The font
  belongs to the theme: picking another edits it, so on a built-in theme it goes into your own
  copy, as any other change to the look does. Choosing a font in Settings changes all of
  it at once, on every screen. (The mockups still show Archivo for the interface and
  numerals; it stays on offer as a font you can choose.)
- **Chrome disappears.** The mode bar, the menu and the shortcut line are visible before a
  test and vanish on the first keystroke.

**Default colours** (the Navy theme, set E): background `#0F1B3D` navy, text `#F4EFD8` cream, muted `#6878AD`,
accent `#FFD23F` yellow. The theme does not follow the system's light or dark setting; you pick
a theme in Settings.

**Stats and Settings.** Both keep their current content. Stats: ruled rows of big numerals for
the overview and personal bests, speed and accuracy as one bar per test (dashed line at the
average, the best test in the accent colour), the key map with weak keys in the accent colour,
and the history as a ruled table. Settings: section names in a left column, one ruled row per
setting, choices in the same band as the mode bar.

**Loading.** The web page shows the typing screen's own two parts while the app downloads: the
line along the top edge grows with the download, and the big numeral counts the percentage,
labelled "percent loaded". It uses the saved theme's colours. Mockup:
[design/loading.html](design/loading.html), option 3; built in `web/index.html`.

## 3a. Keyboard first

Everything can be done without the mouse.

- **Restart button.** One small icon button sits centred under the passage: restart, which
  starts a new test with new words. The first Tab focuses it and Enter presses it, so the next
  test is always *Tab, Enter*. While typing the button is hidden; pressing Tab shows it already
  focused, and any other key carries on typing. (Starting over with the same words is "repeat
  test" in the commands, and "Repeat this test" on the results.)
- **Results.** The first Tab focuses "Next test", so *Tab, Enter* starts the next test here
  too. "Repeat this test", beside it, loads the test you just took again: the same words.
- **Tab moves, Enter chooses.** After that first Tab, Tab and ⇧ Tab move a focus outline through
  everything else you can choose: the mode bar, the menu and the results actions.
- **Shortcut line.** Whenever you are not typing, a line along the bottom names the keys (*Tab
  Enter next test, ⌘ ⇧ P commands, ⌘ , settings*). It hides on the first
  keystroke.
- **Changing the test**, two ways: click a choice in the mode bar, or press ⌘ ⇧ P and type, for
  example "words 50". Every choice and setting is a command.

## 3b. Icon and logo

- **Icon: T and caret.** A cream T with the yellow caret waiting after it, on a navy rounded
  square: the first letter, just typed. Source: `assets/icon/icon.svg`. The desktop app embeds
  PNGs drawn from it by `scripts/icons.sh`; the web page's icon is the same drawing on a
  32-unit grid, inline in `web/index.html`.
- **Logo: the yellow key.** A single key in the accent colour with a T as its legend, beside
  the name in Sometype Mono Bold, cream, sentence case. Source: `assets/logo/logo.svg`, made
  to sit on navy; `logo-on-navy.svg` carries its own navy page.
- The icon keeps the Navy colours whatever theme is chosen. The app shows the logo at the top left
  of every screen: the key keeps its own colours, the name takes the theme's text colour. While a
  test runs, the countdown takes its place.
- The options that were explored are in `design/set-aside/icon-options.html` and
  `design/set-aside/icon-agents/`.

## 3c. Icons

- **Seventeen icons, two sets.** Each icon is drawn on a 24-unit square in one colour, taken from
  the text around it, so it follows every theme. **Cut** is the default: square-ended lines two
  units thick, sharp corners, no curves (the weight of the ruled lines). **Round** has the same
  icons with rounded lines and curves. "Icons" in Settings chooses between them.
- The icons: next test, restart, repeat, slow words, replay, export, back, close, commands, practice,
  stats, settings, and the five modes. Source: `crates/app/src/icons.rs`; the drawings, and what
  each one shows, are in [design/app-icons.html](design/app-icons.html).
- **Icons replace words where an action repeats.** The menu (practice, stats, settings; the
  screen you are on in the text colour), the restart button under the passage, the results
  actions (next test, repeat this test, slow words, replay, export), "back to the result" in the replay bar, and
  close in the dialogs.
- **Words stay where the word is the content:** the mode bar (half of it is numbers), the
  commands list, the shortcut line and Settings. "Practise these keys" on Stats stays
  underlined text.
- **Every icon is named when you point at it or Tab to it:** a faint plate fades in behind it,
  the icon springs a little larger (with a slight overshoot) in the text colour, and a small
  label in the text colour drops in just under it with its name. A press sinks the button a
  little. With motion off nothing moves, but the plate and the label still show.
  Nothing is named at rest. Screen readers read the same names.

## 4. Voice

- Sentence case, plain words, second person. The mode bar keeps its lowercase labels.
- Labels say what a number means: "words a minute", "98% accurate", "seconds left".
- Results speak to you: *"72 words a minute. Your best for this test."*

## 5. Customisation

Customising means choosing, not arranging:

- the test, through the mode bar
- the theme (a background, a text colour, a muted colour and one accent) and the font
- optional extras that are off by default: live speed, on-screen keyboard, pace ghost, sound

The layout itself is fixed. There are no movable blocks.

## 6. Modes

Every mode keeps the same typing screen. Only the number and the top line change meaning.

| Mode | The number | The top line |
| --- | --- | --- |
| Time | seconds left | time used |
| Words | words left | text done |
| Quote | words left | text done |
| Zen | words typed, counting up | none |
| Custom | words left | text done |

In quote mode the source is shown under the quote.

## 7. Keep vs drop

**Keep** what every typing app shares: WPM and accuracy; time, words, quote, zen and custom
modes; `Tab`, `Enter` for the next test; local stats. The mode bar is also kept, by choice.

**Drop** what belongs to Monkeytype's look: the yellow-on-charcoal palette, the two-tone
lowercase wordmark, the results grid with a line chart and ✕ markers, and lowercase-everything
wording.

## 8. The test

Before shipping a screen, check:

1. With the logo cropped out, could it be mistaken for Monkeytype? If yes, it isn't done.
2. Does it still look like this app in a different colour theme?
3. Is there one accent colour, and is it used only for meaning?
4. Outside the mode bar, does every label read as plain, sentence-case English?
5. On the typing screen: is anything visible besides the passage, the countdown and the time
   line? If so, it must be an extra the user switched on, or the warning that Caps Lock is on.

## 9. Open decisions

- **Registering the name.** `typhra.com`, `typhra.app`, `typhra.dev` and the `typhra` crate were
  free on 2026-11-30 and still need registering. Trademark and app-store checks are not done.
  The GitHub repository and its Pages address still say runetype.
- **The old layout.** The new layout applies to every theme. Slate keeps the old charcoal and
  yellow colours, but no theme brings back the old layout.

Settled while building: the default theme is called **Navy**; mistakes in the passage are in
the accent colour and underlined; "Practise these keys" on the Stats screen turns on weak-keys
practice and starts a test.

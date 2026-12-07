# Art History Study Buddy

Art history study and review app for macOS (Tauri: TypeScript page, Rust backend). Build exams from readings, artworks and terms, then drill them with flashcards or multiple-choice quizzes. Scores are saved per exam.

## Requirements

- macOS
- [Node.js](https://nodejs.org) 22.13 or newer (includes `npm`)
- [Git](https://git-scm.com)
- [Rust](https://www.rust-lang.org/tools/install) (stable) and the Xcode command line tools (`xcode-select --install`), to build the app
- Internet connection (artwork images, definitions and nationalities are fetched live)

## Installation

```bash
git clone https://github.com/tinabel/ArtHistoryStudyBuddy.git
cd ArtHistoryStudyBuddy
npm install
```

## Run

```bash
npm start
```

This compiles the TypeScript to `build/`, compiles the Rust backend and launches the app. The first run takes a few minutes.

## Build the installer

```bash
npm run dist
```

This builds the app and its installer under `src-tauri/target/release/bundle/`: the `.app` in `macos/` and the `.dmg` in `dmg/`, for your Mac's architecture (Apple Silicon or Intel). Open the `.dmg` and drag **Art History Study Buddy** onto **Applications**.

The app icon lives in `assets/` (`icon.png` is the 1024 px master, `icon.icns` is generated from it).

**First launch on another Mac:** the app is only ad-hoc signed (no paid Apple Developer ID), so macOS will say it can't verify the developer. Right-click the app → **Open** → **Open**. If macOS says the app is "damaged", run `xattr -cr "/Applications/Art History Study Buddy.app"` once.

An installer built on Apple Silicon only runs on Apple Silicon; build on an Intel Mac for an Intel installer.

Exams, classes and scores are saved in a SQLite database, `~/Library/Application Support/art-history-study/study.sqlite`. The installed app and `npm start` share that file, so they see the same exams. To back up or move your exams, copy that file while the app is closed.

**Coming from the Electron version:** the database is the same file, so exams carry over. Quit the old app before opening this one. Very old versions (before the database) kept exams in the app's browser storage, which this version can't read: open them once in the last Electron version first.

## Usage

1. **+ Add Exam**, then name it.
2. Add content:
   - **Readings:** search Project Gutenberg, the Internet Archive and Wikipedia and click Add, **paste a link** (`https://…`) into the same box to add that page, or list them in a markdown file. Each reading keeps the opening of its text as an excerpt, plus a link to read the rest.
   - **Artworks:** search and click Add, or import a markdown file. Tick the places to search: the Met, the Art Institute of Chicago, the Cleveland Museum of Art and Wikipedia (which covers works kept elsewhere, and architecture). Results from all ticked places are mixed together, whole works before details and sketches, and show where each came from. A place that can't be reached is named under the box.
   - **Terms:** one per line as `term: definition`, or import a markdown file.
   - **Random art pool (optional):** pull random Met art by department and year range.
3. **Save Exam**, then **Study**. Choose Flashcard or Quiz, and Readings, Artworks, Terms or all mixed. **Readings** on the exam list opens a plain list of the exam's readings to read through.
   - Flashcards: reveal the answer, then mark **Got it** or **Missed**.
   - Quizzes: pick from four choices.
     - **Works** are asked about at random: the **artist**, the **title**, the **year** and the **art movement** (Impressionism, Realism, …). A question is only asked when the app knows the answer, so a work with no movement never gets a movement question.
     - **Terms** show the definition with the term blanked out of it.
     - **Readings** show an excerpt with the title blanked out, and you pick the title. (Flashcard: the title and author, then the excerpt.) Readings with no saved text are skipped in quizzes.
   - After you answer (or reveal), **Edit details** lets you correct that work's artist, nationality, title, date and movement, or a term's name and definition. Edits are saved to the exam. A corrected nationality also applies to that artist's other works.
     - A work with no picture (or the wrong one) can be given one there: paste an `https://` image link, **Choose a file…** from your Mac (it is scaled down to 640 px and saved inside the exam, about 35 KB each), or **Find automatically** to search Wikimedia Commons and the Met again with the title and artist as you've corrected them. **Remove** clears it.
     - Pictures you choose from your Mac are saved in the database with the exam. If saving ever fails, the edit is undone and you're told.

Use ↺ on the home screen to reset an exam's scores.

### Classes

Group exams by class (for example *Art History 101* or *Art History 200: Western Romanticism*):

- Type a name under the exam list and click **+ Add Class**. Classes are listed in order, so 101 comes before 200.
- **+ Add Exam** beside a class name creates an exam in that class. The editor also has a class dropdown.
- The dropdown on each exam moves it to another class, or to **No class**.
- ✕ beside a class name removes the class only. Its exams are kept and move to **No class**.

Classes are optional: with none, the home screen is a plain list of exams.

### Export

**Export** beside an exam saves it as a markdown file, wherever you choose. Import that file (below) to get the exam back, on this Mac or another. It holds the readings, artworks (with their pictures) and terms. It does not hold scores, the class, the random art pool, reading excerpts, nationalities or source links for works and terms: importing looks excerpts and nationalities up again, and fills any term left without a definition.

### Markdown import

Type a file path (or use **Browse…**) in the exam editor. See [`sample-exam.md`](sample-exam.md).

```md
# Exam Name

## Readings
- Title by Author
- Title, Author (pp. 3-20)
- [Title](https://example.org/essay)
- https://example.org/another-essay

## Artworks
- Artist, Title, Date (p. 123)

## Terms
- Term
- Term: definition
```

(Older files with `## Must Know Works` and `## Must Know Terms` still import.)

- **Readings:** a line with a link downloads that page and keeps its opening paragraphs (and its title and author, unless the line gives them). A line with only a title (and author) is searched for in Project Gutenberg, the Internet Archive and Wikipedia, and the best match is used. If nothing is found, or a page can't be downloaded, the reading is kept with just what the file said, and the import message lists it.

- A date the importer doesn't recognise can be written `(date: late 1400s)`, and a reading's author `(author: Name)` when the title has commas. Exported files use these.
- Works get images from Wikimedia Commons, then the Met. Some may have no image.
- **Or give the picture yourself** with markdown image syntax on the work's line: a link, or a file path relative to the markdown file (the picture must be in the same folder or below it; `.jpg`, `.png`, `.gif`, `.webp`). A path with spaces goes in angle brackets. Pictures from files are scaled down and saved inside the exam. If one can't be used, the app searches as usual and tells you.

  ```md
  - Claude Monet, Water Lilies, 1906 ![](https://example.org/lilies.jpg)
  - Edgar Degas, The Dance Class, 1874 ![](pictures/dance-class.png)
  - Giotto, Lamentation, 1305 ![](<my pictures/lamentation.jpg>)
  ```
- In the exam editor, each added work has an **Image link** box: paste an `https://` link to set or replace its picture (empty = no image).
- Terms without a definition are auto-filled from Wikipedia. Review them, since they can be generic or wrong.
- Every work and term links to its source.
- Each artist's nationality (e.g. "French") and each work's art movement come from Wikidata (the Met record, for nationality, when searching the Met). The movement is taken from the artwork's own Wikidata entry when it has one, otherwise from the artist's. Exams saved before these existed are filled in as you study.
- **Check them.** They are best guesses and sometimes differ from your course (Wikidata may say "Prussian" where your course says "German", or file a Manet under "Impressionism" when you need "Realism"). Fix any of them with **Edit details**, or state the movement in your markdown so it's right from the start:

  ```md
  - Édouard Manet, Olympia, 1863 (p. 1016) (movement: Realism)
  ```

## Development

| Command | What it does |
|---|---|
| `npm start` | Build, then launch the app |
| `npm run build` | Compile TypeScript to `build/` and copy HTML/CSS |
| `npm run typecheck` | Type-check source and tests (no output files) |
| `npm run lint` | ESLint with `typescript-eslint` (strict, type-checked) |
| `npm test` | Run the Jest tests |
| `npm run test:coverage` | Tests with a coverage report |
| `npm run test:rust` | Run the Rust backend tests |
| `npm run check:apis` | Live check that the museum, Wikimedia and Wikidata services still answer as the app expects (the tests stub the network, so they can't notice a service changing) |
| `npm run dist` | Build the `.app` and the `.dmg` installer |

Tests never touch the network: `fetch` is stubbed. UI tests run the real UI modules in jsdom.

Pull requests run typecheck, lint, tests and build, plus the Rust tests, in GitHub Actions (`.github/workflows/ci.yml`).

### Adding a place to search

Write a client in `src/renderer/js/api/` with `searchWorks(query, limit)`, add one line to `WORK_SOURCES` in `services/workSearch.ts`, and allow its address under `connect-src` in the Content-Security-Policy in `src/renderer/index.html`. Add a line to `scripts/check-apis.mjs` too.

### Adding a place to search for readings

Same steps with `searchReadings(query, limit)` in `api/` and `READING_SOURCES` in `services/readingSearch.ts`. A source that gives only an address for the text (like Project Gutenberg) sets `textUrl`, and the text is downloaded when the reading is added. A site that doesn't allow the page to ask it directly can be asked through `window.api.fetchText`, as `api/gutenberg.ts` does.

### Security

The app is built on the assumption that the page (and anything it loads from the internet) could misbehave, so the page is given as little power as possible. When changing the app, keep these true:

| Rule | Where |
|---|---|
| The page can't navigate away or open windows, and is granted no Tauri plugin permissions: it can call only the app's own commands and `study:` data address | `src-tauri/src/main.rs`, `src-tauri/capabilities/default.json` |
| The page may only load scripts and styles from the app itself, images over `https:`/`data:`, and data from the few services it uses (listed there) | the Content-Security-Policy in `src/renderer/index.html` |
| Importing reads only `.md`, `.markdown` and `.txt` files up to 5 MB, checked on the real file behind any link | `read_markdown` in `src-tauri/src/files.rs` |
| An exam is exported only to the place you choose in the save window (the page never says where to write), and only as a `.md`, `.markdown` or `.txt` file | `save_md` in `main.rs`, `write_markdown` in `files.rs` |
| Downloading a page for a reading: public `https:` addresses only, on the standard port; a host name is looked up at the moment of connecting and refused if any address is loopback, private, link-local or otherwise not public (this also covers redirects, of which there are at most 3); no proxy; text only, 1 MB at most, 15 seconds at most | `src-tauri/src/fetch_text.rs` |
| Pictures named in a markdown file are read only from that file's folder or below, and only `.jpg`, `.png`, `.gif`, `.webp` up to 15 MB | `read_picture` in `src-tauri/src/files.rs` |
| SQL is run only with `?` parameters, never built from text; everything the page sends is parsed into fixed types before it is stored | `src-tauri/src/database.rs` |
| Text from files, the internet or the user is escaped before it becomes HTML | `escapeHtml` in `src/renderer/js/ui/dom.ts`; use it for every `${...}` put into `innerHTML` |
| Links open in the browser only if they are `https:` | `open_link` in `main.rs`, `sourceLink` in `dom.ts` |
| Only one copy of the app runs at a time, so two can't overwrite each other's saves | the single-instance plugin in `main.rs` |
| Nothing shipped in the page has a known vulnerability | `npm audit --omit=dev`, run in CI |

Known limits:

- The database is not encrypted. It holds study material, no passwords or personal data, and only your macOS user can read the file.
- The app is ad-hoc signed, not signed with an Apple Developer ID, so macOS can't vouch for a copy you downloaded. Build it yourself or get it from someone you trust.
- An image link you paste is fetched from that site, which then sees your IP address, as with any web page. So is a reading link: the app downloads it from your computer.
- Text taken from a downloaded page is shown as plain text (never as HTML), but it is still only as accurate as the page.

### Dependency notes

- `package.json` has `overrides` that force patched versions of `glob` and `minimatch`, which Jest would otherwise pull in at vulnerable versions. Both are development tools, not part of the app. Remove the overrides once Jest asks for patched versions itself.

### Project structure

```
src-tauri/         the Rust backend (Tauri)
  src/
    main.rs          creates the window; the commands and the data address the page calls
    database.rs      the SQLite database: tables, load, save, and the types every value must fit
    files.rs         reads the files an import names, writes exported exams
    fetch_text.rs    downloads a page for a reading, refusing anything not on the public internet
  tauri.conf.json    app name, window-less config and installer settings
  capabilities/      what the page is permitted (nothing beyond the app's own commands)
src/
  shared/          contracts between the page and the backend
    api.d.ts         window.api
    data.d.ts        the shapes that get saved (exam, work, term…)
  renderer/        the page (ES modules, runs in the browser)
    index.html       markup only
    styles.css       styles only
    js/
      app.ts           entry point: event dispatch, view registration
      bridge.ts        connects window.api to the Rust backend
      ui/              DOM rendering and event handlers (home, editor, readingsEditor, readingList, study, editDetails, router, actions, image resizing, dom helpers)
      quiz.ts          study logic: sources, cards, multiple-choice answers
      store.ts         exams, classes and scores; loads and saves them through window.api
      markdown.ts      pure parsing of markdown and term text
      exportMarkdown.ts  pure: writes an exam as markdown that markdown.ts can read back
      textExtract.ts   pure: cuts web pages and book files down to a reading's excerpt
      imageUrl.ts      pure: checks a pasted image link
      textMask.ts      pure: hides a term inside its definition
      years.ts         pure: find the year in a date, make plausible wrong dates
      services/        multi-step workflows: import, image lookup, work and reading search across sources, reading excerpts, work info (nationality, movement), random art
      api/             one client per data source: Met, Art Institute of Chicago, Cleveland, Archive, Gutenberg, Wikimedia Commons, Wikipedia, Wikidata
      data/            fallback quiz answers (famous artists, titles, movements)
      types.ts, util.ts, global.d.ts
scripts/           copies HTML/CSS into build/; the live service check
assets/            app icon
test/              Jest tests (unit, plus jsdom UI tests)
build/             compiled output (git-ignored)
```

Dependencies point one way: `ui` → `quiz` / `store` / `services` → `api`. Only `ui` touches the DOM, only `store` loads and saves data, and only `src-tauri/src/database.rs` touches SQLite.

Lookup failures follow one rule: the Wikidata client (`api/wikidata.ts`) returns `''` for "not on Wikidata" and throws when it can't be reached; `services/workInfo.ts` turns a throw into `null`. Nothing saves a `null` result, so the next study session asks again.

### Naming

Names say what they hold: `work`, `metObject`, `colonIndex`, not `w`, `o`, `i`. ESLint enforces a three-letter minimum (`id-length` in `eslint.config.mjs`), with a short list of whole-word exceptions such as `id` and `to`.

### Saved data (SQLite)

The backend uses `rusqlite`, with SQLite built into the app. You can inspect it with any SQLite tool, for example `sqlite3 ~/Library/Application\ Support/art-history-study/study.sqlite .schema`.

| Table | Holds |
|---|---|
| `courses` | Class names, in display order |
| `exams` | One row per exam: name, class, random-art filter and scores (the last two as JSON) |
| `readings` | Each exam's readings (title, author, excerpt, link), one row each |
| `works` | Each exam's works, one row each |
| `terms` | Each exam's terms, one row each |

- The page keeps the whole list in memory (`store.ts`) and every change saves all of it again in one transaction, so a failed save leaves the previous data intact.
- To save a new field: add it to `src/shared/data.d.ts`, then to the type, the table, the `INSERT` and the row-reading function in `src-tauri/src/database.rs`. An existing database also needs an `ALTER TABLE … ADD COLUMN` there.
- SQL is only ever run with bound `?` parameters, and everything from the page is parsed into fixed types before it is stored.

### Styling

All styles are in `src/renderer/styles.css`; the code contains no inline styles. Run `npm start` to see a change.

- **Colours, corners, font:** edit the variables in section 1 ("Theme") at the top of the file. Every colour in the app comes from one of them, so changing `--color-button` restyles every main button.
- **Overall size:** the `font-size` line at the end of the Theme block scales the whole interface.
- **One part of the app:** the file is in numbered sections (page, helpers, controls, lists, study, edit details), listed at its top.

| Class | Use |
|---|---|
| `button` (no class) | Main action |
| `button.secondary` | Cancel, Next, Browse… |
| `button.danger` | Delete, Missed |
| `.small` | Hints, counts, status messages |
| `.panel` | The rounded box each view sits in |
| `.course`, `.course-head` | One class on the home screen, and its name-and-buttons line |
| `.choice.right`, `.choice.wrong`, `.correct`, `.incorrect` | Added by the app when you answer (`ui/study.ts`) |

Images may only load from `https:` and `data:` addresses, and fonts and stylesheets only from the app itself (the Content-Security-Policy in `index.html`). A web font needs to be added to `src/renderer/` and allowed there with `font-src 'self'`.

## Data sources

[Project Gutenberg](https://www.gutenberg.org) (through [Gutendex](https://gutendex.com)), [Internet Archive](https://archive.org), [Met Museum Open Access API](https://metmuseum.github.io/), [Art Institute of Chicago API](https://api.artic.edu/docs), [Cleveland Museum of Art Open Access API](https://openaccess-api.clevelandart.org), [Wikimedia Commons](https://commons.wikimedia.org), [Wikipedia](https://en.wikipedia.org), [Wikidata](https://www.wikidata.org).

## License

See [LICENSE](LICENSE).

// Editor view: build a new exam by hand or from a markdown file.
import * as met from '../api/met.js';
import { formatTermLines, parseTermLines } from '../markdown.js';
import { validateImageUrl } from '../imageUrl.js';
import { importExam } from '../services/importer.js';
import type { Found } from '../services/multiSearch.js';
import { searchWorks, WORK_SOURCES } from '../services/workSearch.js';
import { addExam, getCourses, makeExam } from '../store.js';
import type { Filter, Work } from '../types.js';
import { indexOf, type ActionMap } from './actions.js';
import { byId, chosenSourceIds, escapeHtml, field, renderSourceChoices, resultRow } from './dom.js';
import { fileToDataUrl } from './image.js';
import * as readingsEditor from './readingsEditor.js';
import { go } from './router.js';

// Draft state for the exam being built
let works: Work[] = [];
// term -> source URL (for auto-filled definitions). A Map, not a plain object: a term can be called anything,
// and looking up "constructor" in a plain object finds a built-in function instead of nothing.
const termSources = new Map<string, string>();
let searchResults: Found<Work>[] = [];
let departmentsLoaded = false;

const input = (id: string): HTMLInputElement => field(id, HTMLInputElement);
const termsBox = (): HTMLTextAreaElement => field('exTerms', HTMLTextAreaElement);
const deptSelect = (): HTMLSelectElement => field('exDept', HTMLSelectElement);
const courseSelect = (): HTMLSelectElement => field('exCourse', HTMLSelectElement);
const say = (message: string): void => { byId('editorMsg').textContent = message; };

function addWork(work: Work): void {
  if (!works.some((added) => added.id === work.id)) works.push(work);
  renderWorks();
}

function renderWorks(): void {
  byId('addedCount').textContent = String(works.length);
  byId('addedList').innerHTML = works.map((work, index) => resultRow({
    image: work.image,
    title: work.title,
    extra: `<input type="text" class="image-link" data-i="${index}" data-change="editor.setWorkImage" aria-label="Image link for ${escapeHtml(work.title)}"
      placeholder="${work.image.startsWith('data:') ? 'Using a chosen picture; paste a link to replace it' : 'Paste an image link (https://…)'}"
      value="${work.image.startsWith('https://') ? escapeHtml(work.image) : ''}">`,
    button: `<button type="button" class="danger" data-action="editor.removeWork" data-i="${index}">✕</button>`,
  })).join('');
}

/** Shows the search results, with an optional line above them (progress, "nothing found", a place that failed). */
function renderSearchResults(message: string): void {
  const note = message ? `<div class="small">${escapeHtml(message)}</div>` : '';
  byId('searchResults').innerHTML = note + searchResults.map(({ item: work, sourceLabel }, index) => resultRow({
    image: work.image,
    title: work.title,
    subtitle: [`${work.artist || 'Unknown'}${work.nationality ? ` (${work.nationality})` : ''}`, work.date, sourceLabel].filter(Boolean).join(' · '),
    button: `<button type="button" data-action="editor.addResult" data-i="${index}">Add</button>`,
  })).join('');
}

async function loadDepartments(): Promise<void> {
  if (departmentsLoaded) return;
  try {
    for (const department of await met.listDepartments()) deptSelect().add(new Option(department.displayName, String(department.departmentId)));
    departmentsLoaded = true;
  } catch {
    say('Could not load departments (offline?).');
  }
}

/** Opens an empty form. `course` preselects the class the exam will go in ('' = none). */
export function open(course = ''): void {
  const courses = getCourses();
  courseSelect().replaceChildren(new Option('No class', ''), ...courses.map((name) => new Option(name, name)));
  courseSelect().value = course;
  courseSelect().hidden = !courses.length;
  works = [];
  termSources.clear();
  searchResults = [];
  for (const id of ['exName', 'exFrom', 'exTo', 'exQ', 'searchQ', 'mdPath']) input(id).value = '';
  termsBox().value = '';
  input('useFilter').checked = false;
  byId('filterFields').hidden = true;
  renderSourceChoices('searchSources', WORK_SOURCES);
  renderSearchResults('');
  readingsEditor.reset();
  renderWorks();
  say('');
  go('editor');
  void loadDepartments();
}

let importing = false;

/** Greys out the import buttons while an import runs, so a second click can't append everything twice. */
function setImporting(busy: boolean): void {
  importing = busy;
  for (const action of ['editor.importPath', 'editor.browse']) {
    for (const button of document.querySelectorAll<HTMLButtonElement>(`button[data-action="${action}"]`)) button.disabled = busy;
  }
}

async function runImport(path: string): Promise<void> {
  if (importing) return;
  setImporting(true);
  try {
    await importFile(path);
  } finally {
    setImporting(false);
  }
}

/** A picture held in the line itself, as an exported exam has it. Pictures the app saves are far smaller than this. */
const INLINE_PICTURE = /^data:image\/(jpeg|png|gif|webp);base64,[A-Za-z0-9+/]+=*$/;
const MAX_INLINE_PICTURE = 2_000_000;

/** A picture named in the markdown file: an https:// link or inline picture is kept as it is; a file beside the markdown is read and shrunk. */
async function pictureFor(markdownPath: string, target: string): Promise<string> {
  if (/^https:/i.test(target)) {
    const problem = validateImageUrl(target);
    if (problem) throw new Error(problem);
    return target;
  }
  if (INLINE_PICTURE.test(target) && target.length <= MAX_INLINE_PICTURE) return target;
  if (/^[a-z][a-z0-9+.-]*:/i.test(target)) throw new Error('Only https:// links and files can be used.');
  const { bytes, mimeType } = await window.api.readImage(markdownPath, target);
  return fileToDataUrl(new File([bytes], target, { type: mimeType }));
}

async function importFile(path: string): Promise<void> {
  let text: string;
  try {
    text = await window.api.readMd(path);
  } catch {
    say(`Cannot read file: ${path}`);
    return;
  }

  const imported = await importExam(text, say, (target) => pictureFor(path, target));
  if (!input('exName').value) input('exName').value = imported.title;

  for (const term of imported.terms) if (term.source) termSources.set(term.term, term.source);
  const terms = termsBox();
  const existing = terms.value.trim();
  const lines = formatTermLines(imported.terms);
  terms.value = existing ? `${existing}\n${lines}` : lines;

  imported.works.forEach(addWork);
  imported.readings.forEach(readingsEditor.add);

  say(`Imported ${imported.readings.length} readings, ${imported.works.length} artworks and ${imported.terms.length} terms (definitions auto-filled from Wikipedia — review!).` +
    (imported.noText.length ? ` Nothing found to read for: ${imported.noText.join('; ')}.` : '') +
    (imported.badImage.length ? ` Could not use the picture given for: ${imported.badImage.join('; ')} (searched instead).` : '') +
    (imported.noImage.length ? ` No image: ${imported.noImage.join('; ')}` : ''));
}

/** Reads the filter form; filter is null when the checkbox is off. */
function readFilter(): { filter: Filter | null } | { error: string } {
  if (!input('useFilter').checked) return { filter: null };
  const from = input('exFrom').value;
  const to = input('exTo').value;
  if ((from === '') !== (to === '')) return { error: 'Set both years or neither.' };
  const dept = deptSelect();
  return {
    filter: { deptId: dept.value, deptName: dept.selectedOptions[0]?.text, from, to, q: input('exQ').value.trim() },
  };
}

function save(): void {
  const name = input('exName').value.trim();
  if (!name) { say('Name required.'); return; }

  const terms = parseTermLines(termsBox().value).map((term) => ({ ...term, source: termSources.get(term.term) ?? '' }));
  const result = readFilter();
  if ('error' in result) { say(result.error); return; }
  const readings = readingsEditor.current();
  if (!works.length && !terms.length && !readings.length && !result.filter) { say('Add readings, artworks, terms, or a random pool.'); return; }

  try {
    addExam(makeExam({ name, course: courseSelect().value, works, terms, readings, filter: result.filter }));
  } catch {
    say('Could not save the exam. Nothing was changed.');
    return;
  }
  go('home');
}

export const actions: ActionMap = {
  'editor.cancel': () => { go('home'); },
  'editor.save': save,
  'editor.toggleFilter': (element) => { byId('filterFields').hidden = !(element as HTMLInputElement).checked; },
  ...readingsEditor.actions,
  'editor.removeWork': (element) => { works.splice(indexOf(element), 1); renderWorks(); },
  'editor.setWorkImage': (element) => {
    const work = works[indexOf(element)];
    const link = (element as HTMLInputElement).value.trim();
    const problem = validateImageUrl(link);
    if (!work) return;
    if (problem) { say(problem); renderWorks(); return; }
    say('');
    work.image = link; // an empty link means "no image"
    renderWorks();
  },
  'editor.addResult': (element) => {
    const result = searchResults[indexOf(element)];
    if (result) addWork(result.item);
  },
  'editor.importPath': () => {
    const path = input('mdPath').value.trim();
    return path ? runImport(path) : undefined;
  },
  'editor.browse': async () => {
    const path = await window.api.pickMd();
    if (path) {
      input('mdPath').value = path;
      await runImport(path);
    }
  },
  'editor.search': async () => {
    const query = input('searchQ').value.trim();
    if (!query) return;
    const sourceIds = chosenSourceIds('searchSources');
    searchResults = [];
    if (!sourceIds.length) { renderSearchResults('Tick at least one place to search.'); return; }
    renderSearchResults('Searching...');
    const { found, failed } = await searchWorks(query, sourceIds);
    searchResults = found;
    const notes = [
      found.length ? '' : 'No results with images.',
      failed.length ? `Could not reach: ${failed.join(', ')}.` : '',
    ];
    renderSearchResults(notes.filter(Boolean).join(' '));
  },
};

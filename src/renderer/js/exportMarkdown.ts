// An exam as a markdown file the importer (markdown.ts) can read back. Pure: no DOM, no network.
//
// Lines are written the way a person would write them. When such a line would be read back differently (a date the
// importer doesn't recognise, a title with a comma and no author), a "(date: ...)" or "(author: ...)" tag is added.
import { parseReading, parseWork } from './markdown.js';
import type { Exam, Reading, Term, Work } from './types.js';

const oneLine = (text: string): string => text.replace(/\s+/g, ' ').trim();
/** For text inside a tag, which can't hold brackets. */
const noBrackets = (text: string): string => oneLine(text.replace(/[()]/g, ' '));
/** A bracket would end a markdown link early. */
const linkAddress = (address: string): string => address.replace(/\(/g, '%28').replace(/\)/g, '%29').replace(/\s/g, '%20');

function workLine(work: Work): string {
  const artist = oneLine(work.artist.replace(/,/g, ' ')); // the first comma ends the artist
  const title = oneLine(work.title);
  const date = oneLine(work.date);
  const movement = noBrackets(work.movement ?? '');
  const head = artist ? `${artist}, ${title}` : `${title.includes(',') ? ', ' : ''}${title}`;
  const movementTag = movement ? ` (movement: ${movement})` : '';
  let line = `${head}${date ? `, ${date}` : ''}${movementTag}`;
  const back = parseWork(line);
  if (back.artist !== artist || back.title !== title || back.date !== date) line = `${head} (date: ${noBrackets(date)})${movementTag}`;
  const picture = /^(https:|data:image\/)/i.test(work.image) ? ` ![](${work.image.startsWith('data:') ? work.image : linkAddress(work.image)})` : '';
  return `- ${line}${picture}`;
}

function termLine({ term, definition }: Term): string {
  // A colon or a spaced dash ends the term.
  const name = oneLine(term).replace(/\s*:/g, ',').replace(/\s[—–-]\s/g, '-');
  const meaning = oneLine(definition);
  return `- ${name}${meaning ? `: ${meaning}` : ''}`;
}

function readingLine(reading: Reading): string {
  const title = oneLine(reading.title.replace(/\[/g, '(').replace(/\]/g, ')'));
  const author = oneLine(reading.author);
  const named = reading.source.startsWith('https://') ? `[${title}](${linkAddress(reading.source)})` : title;
  const line = author ? `${named} by ${author}` : named;
  const back = parseReading(line);
  return `- ${back.title === title && back.author === author ? line : `${named} (author: ${noBrackets(author)})`}`;
}

/** Scores, the class and the random art filter are not part of the file. */
export function examToMarkdown(exam: Exam): string {
  const section = (heading: string, lines: string[]): string => (lines.length ? `\n## ${heading}\n\n${lines.join('\n')}\n` : '');
  return `# ${oneLine(exam.name)}\n`
    + section('Readings', exam.readings.map(readingLine))
    + section('Artworks', exam.works.map(workLine))
    + section('Terms', exam.terms.map(termLine));
}

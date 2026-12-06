// An exported exam must read back through the importer's parser as the same content.
import { examToMarkdown } from '../src/renderer/js/exportMarkdown.js';
import { parseExamMarkdown } from '../src/renderer/js/markdown.js';
import type { Exam, Work } from '../src/renderer/js/types.js';

const work = (over: Partial<Work>): Work => ({ id: 1, title: 'Olympia', artist: 'Edouard Manet', date: '1863', image: '', ...over });
const exam = (over: Partial<Exam>): Exam => ({ name: 'Final', works: [], terms: [], readings: [], filter: null, stats: {}, ...over });
const roundTrip = (over: Partial<Exam>) => parseExamMarkdown(examToMarkdown(exam(over)));

describe('examToMarkdown', () => {
  it('writes ordinary lines the way a person would', () => {
    const text = examToMarkdown(exam({
      works: [work({ movement: 'Realism' })],
      terms: [{ term: 'Sublime', definition: 'awe' }, { term: 'Impasto', definition: '' }],
      readings: [{ id: 'a', title: 'Ways of Seeing', author: 'John Berger', excerpt: 'x', source: '' }],
    }));
    expect(text).toBe('# Final\n\n## Readings\n\n- Ways of Seeing by John Berger\n\n## Artworks\n\n- Edouard Manet, Olympia, 1863 (movement: Realism)\n\n## Terms\n\n- Sublime: awe\n- Impasto\n');
  });

  it.each<[string, Partial<Work>]>([
    ['a date the importer does not know', { date: 'ca. late 1400s' }],
    ['no date, and a title ending like one', { date: '', title: 'Treaty, 1648' }],
    ['no artist, and a title with commas', { artist: '', title: 'Vase, with lid', date: '' }],
    ['a title with brackets', { title: 'Las Meninas (The Maids of Honor)' }],
  ])('keeps a work with %s', (_case, over) => {
    const original = work(over);
    expect(roundTrip({ works: [original] }).works).toEqual([{ artist: original.artist, title: original.title, date: original.date }]);
  });

  it('keeps pictures: links with brackets still point at the same file, and pictures from the Mac are included', () => {
    const inline = 'data:image/jpeg;base64,AAAA/9j+Zg==';
    const { works } = roundTrip({ works: [work({ image: 'https://upload.example/a_(b).jpg' }), work({ title: 'Other', image: inline }), work({ title: 'None', image: 'x.png' })] });
    expect(works.map((parsed) => parsed.image)).toEqual(['https://upload.example/a_%28b%29.jpg', inline, undefined]);
  });

  it('keeps a blank written with underscores in a definition', () => {
    expect(roundTrip({ terms: [{ term: 'Salon', definition: 'The _____ of rejects' }] }).terms[0]?.definition).toBe('The _____ of rejects');
  });

  it('keeps readings with links, and titles holding commas or "by" without an author', () => {
    const readings = [
      { id: 'a', title: 'The Life of St. Teresa, Chapter XXIX', author: 'Teresa of Avila', excerpt: '', source: 'https://example.org/a_(1)' },
      { id: 'b', title: 'Art History, Volume 2', author: '', excerpt: '', source: '' },
      { id: 'c', title: 'Death by Water', author: 'T. S. Eliot', excerpt: '', source: '' },
    ];
    expect(roundTrip({ readings }).readings).toEqual([
      { title: readings[0]!.title, author: 'Teresa of Avila', link: 'https://example.org/a_%281%29' },
      { title: 'Art History, Volume 2', author: '', link: '' },
      { title: 'Death by Water', author: 'T. S. Eliot', link: '' },
    ]);
  });
});
